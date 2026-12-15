// Native integration against a held local HTTP response. No engine is started.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdtemp, mkdir, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { pathToFileURL } from "node:url";
import { performance } from "node:perf_hooks";
import { execFileSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { NativeService } from "../host/native-service.js";
import { metadata } from "../host/assets.js";

if (process.platform !== "win32")
  throw Error("Windows native integration only");
const directory = await mkdtemp(
  join(process.env.CW_TEST_TMP || tmpdir(), "cw-sync-"),
);
const priorHttp = process.env.CW_CONFIG_SYNC_TEST_HTTP;
process.env.CW_CONFIG_SYNC_TEST_HTTP = "1";
const connection = (port) => ({
  provider: "custom",
  url: `http://127.0.0.1:${port}/`,
  username: "fixture",
  directory: "",
  name: "settings",
  automatic: false,
});
const deadline = async (promise, ms, label) => {
  let timer;
  try {
    return await Promise.race([
      promise,
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(Error(label)), ms);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
};
async function heldServer() {
  let entered;
  const server = createServer((_, response) => {
    response.on("error", () => {});
    entered?.(response);
  });
  await new Promise((ok, fail) =>
    server.once("error", fail).listen(0, "127.0.0.1", ok),
  );
  return {
    server,
    port: server.address().port,
    next: () =>
      new Promise((resolve) => {
        entered = resolve;
      }),
    close: async () => {
      server.closeAllConnections();
      await new Promise((resolve) => server.close(resolve));
    },
  };
}
function children(pid) {
  const source = `@(Get-CimInstance Win32_Process -Filter 'ParentProcessId=${pid}' | Where-Object { $_.Name -eq 'magic-corners-helper.exe' } | ForEach-Object { $_.ProcessId }) | ConvertTo-Json -Compress`;
  const text = execFileSync(
    "powershell.exe",
    ["-NoProfile", "-NonInteractive", "-Command", source],
    { encoding: "utf8", windowsHide: true, timeout: 15000 },
  ).trim();
  const values = text ? JSON.parse(text) : [];
  return Array.isArray(values) ? values : [values];
}
async function reaped(pids) {
  const until = Date.now() + 5000;
  for (const pid of pids) {
    while (true) {
      try {
        process.kill(pid, 0);
      } catch (error) {
        if (error.code === "ESRCH") break;
        throw error;
      }
      if (Date.now() > until)
        throw Error(`Short-process ${pid} was not reaped`);
      await sleep(25);
    }
  }
}
async function measure(Service, label) {
  const remote = await heldServer();
  const service = new Service(join(directory, label));
  let release;
  try {
    await service.call("status");
    const entered = remote.next();
    const sync = service.call(
      "config-sync",
      {
        action: "test",
        connection: connection(remote.port),
        password: "fixture",
      },
      60000,
    );
    const response = await deadline(
      entered,
      15000,
      "The real helper did not reach the fixture server",
    );
    release = setTimeout(() => {
      response.writeHead(401);
      response.end();
    }, 2000);
    const start = performance.now();
    const status = await service.call("status");
    const elapsed = performance.now() - start;
    assert.equal(status.running, false);
    const result = await sync;
    assert.equal(result.ok, false);
    return {
      label,
      heldNetworkMs: 2000,
      statusMs: elapsed,
      syncError: result.error?.code,
    };
  } finally {
    clearTimeout(release);
    await service.close();
    await remote.close();
  }
}
const results = [];
try {
  if (process.argv[2]) {
    const old = resolve(process.argv[2]);
    const oldMetadata = JSON.parse(
      await readFile(join(old, "package.json"), "utf8"),
    );
    const { NativeService: OldService } = await import(
      pathToFileURL(join(old, "host/native-service.js"))
    );
    results.push({
      ...(await measure(OldService, "before")),
      version: oldMetadata.version,
    });
  }
  results.push({
    ...(await measure(NativeService, "after")),
    version: metadata.version,
  });
  assert(
    results.at(-1).statusMs < 1500,
    "Control waited behind the held network request",
  );
  const remote = await heldServer();
  const service = new NativeService(join(directory, "cancellation"));
  const checks = {};
  try {
    const entered = remote.next();
    const active = service.call(
      "config-sync",
      {
        action: "test",
        connection: connection(remote.port),
        password: "fixture",
      },
      60000,
    );
    await deadline(entered, 15000, "The cancellation fixture was not reached");
    const session = service.session;
    const nativePid = service.child.pid;
    const activeId = [...session.pending.keys()][0];
    const shortPids = children(nativePid);
    assert.equal(
      shortPids.length,
      1,
      "Only one sync process executes at a time",
    );
    const queued = Array.from({ length: 3 }, () =>
      service.send(session, "config-sync", { action: "status" }),
    );
    await assert.rejects(
      service.send(session, "config-sync", { action: "status" }),
      /native-busy/,
    );
    const start = performance.now();
    assert.equal((await service.call("status")).running, false);
    checks.saturatedStatusMs = performance.now() - start;
    service.child.stdin.write(
      JSON.stringify({
        id: "cancel-fixture",
        op: "cancel-config-sync",
        data: { id: activeId },
      }) + "\n",
    );
    const cancelled = await deadline(active, 5000, "Cancel did not finish");
    assert.equal(
      cancelled.error?.code,
      "writeUncertain",
      "A started operation may have changed the remote state",
    );
    assert(
      (await Promise.all(queued)).every(
        (result) => result.ok && result.state === "unconfigured",
      ),
    );
    await reaped(shortPids);
    assert.equal(
      service.child.pid,
      nativePid,
      "Cancelling sync preserves the ordinary native session",
    );
    checks.targetedCancel = true;
    checks.shortProcessReaped = true;
    const timeoutEntered = remote.next();
    const timedOut = service.send(
      session,
      "config-sync",
      {
        action: "test",
        connection: connection(remote.port),
        password: "fixture",
      },
      3000,
    );
    await deadline(
      timeoutEntered,
      2500,
      "The deadline fixture was not reached",
    );
    const timedPids = children(nativePid);
    assert.equal(timedPids.length, 1);
    assert.equal((await timedOut).error?.code, "writeUncertain");
    await reaped(timedPids);
    assert.equal(service.child.pid, nativePid);
    assert.equal((await service.call("status")).running, false);
    checks.deadlineCancelsAndReapsWithoutClosingSession = true;
    const closingEntered = remote.next();
    const pending = service
      .call(
        "config-sync",
        {
          action: "test",
          connection: connection(remote.port),
          password: "fixture",
        },
        60000,
      )
      .catch((error) => error.message);
    await deadline(closingEntered, 15000, "The close fixture was not reached");
    const closingPids = children(nativePid);
    const queuedOnClose = service
      .send(session, "config-sync", { action: "status" })
      .catch((error) => error.message);
    assert.equal(
      session.pending.size,
      2,
      "Both requests must be admitted before EOF",
    );
    const closeStart = performance.now();
    await service.close();
    checks.closeMs = performance.now() - closeStart;
    assert.equal(await pending, "unloaded");
    assert.equal(await queuedOnClose, "unloaded");
    assert.equal(
      session.child.killed,
      false,
      "EOF must exit cleanly before the force-close deadline",
    );
    await reaped(closingPids);
    checks.eofCancelsAndReaps = true;
    const abrupt = new NativeService(join(directory, "owner-exit"));
    try {
      const ownerEntered = remote.next();
      const lost = abrupt
        .call(
          "config-sync",
          {
            action: "test",
            connection: connection(remote.port),
            password: "fixture",
          },
          60000,
        )
        .catch((error) => error.message);
      await deadline(
        ownerEntered,
        15000,
        "The owner-exit fixture was not reached",
      );
      const ownedPids = children(abrupt.child.pid);
      assert.equal(ownedPids.length, 1);
      abrupt.child.kill();
      assert.equal(await lost, "native-disconnected");
      await reaped(ownedPids);
      checks.forcedOwnerExitReaps = true;
    } finally {
      await abrupt.close();
    }
  } finally {
    await service.close();
    await remote.close();
  }
  const evidence = {
    passed: true,
    createdAt: new Date().toISOString(),
    pluginVersion: metadata.version,
    productVersion: metadata.productVersion,
    results,
    checks,
    directory,
    scope:
      "Real DSH native service and verified short helper process against isolated loopback HTTP; no persistent window engine, credentials, user settings or port 56873",
  };
  const output = process.env.CW_TEST_OUTPUT
    ? resolve(process.env.CW_TEST_OUTPUT)
    : directory;
  await mkdir(output, { recursive: true });
  await writeFile(
    join(output, "sync-responsiveness.json"),
    JSON.stringify(evidence, null, 2) + "\n",
  );
  console.log(JSON.stringify(evidence, null, 2));
} finally {
  if (priorHttp === undefined) delete process.env.CW_CONFIG_SYNC_TEST_HTTP;
  else process.env.CW_CONFIG_SYNC_TEST_HTTP = priorHttp;
}
