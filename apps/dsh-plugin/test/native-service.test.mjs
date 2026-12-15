import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs/promises";
import { createHash } from "node:crypto";
import { join } from "node:path";
import * as native from "../host/native-service.js";
import { root } from "../host/assets.js";
import childProcess from "node:child_process";
import { syncBuiltinESMExports } from "node:module";
import { EventEmitter } from "node:events";
import { PassThrough } from "node:stream";

// These are JavaScript lifecycle tests with a simulated child process, not native E2E.

async function fixture(t) {
  // Only the external file/process boundaries are simulated. NativeService still
  // hashes these bytes and runs its real request, timeout, and cleanup code.
  const executable = join(root, "lib", "cw-dsh-native.exe");
  const identityFile = join(root, "lib", "native-identity.json");
  const bytes = Buffer.from(
    "JavaScript lifecycle fixture; not a PE executable.",
  );
  const identity = JSON.stringify({
    name: "cw-dsh-native.exe",
    bytes: bytes.length,
    sha256: createHash("sha256").update(bytes).digest("hex"),
  });
  const unexpected = (path) => {
    throw Object.assign(Error(`Unexpected lifecycle fixture path: ${path}`), {
      code: "ENOENT",
    });
  };
  const stat = t.mock.method(fs, "lstat", async (path) => {
    if (path !== executable) return unexpected(path);
    return { isFile: () => true, size: bytes.length, mtimeMs: 0 };
  });
  const read = t.mock.method(fs, "readFile", async (path) => {
    if (path === executable) return Buffer.from(bytes);
    if (path === identityFile) return identity;
    return unexpected(path);
  });
  const children = [];
  const spawn = t.mock.method(
    childProcess,
    "spawn",
    (_file, _args, options) => {
      const child = new EventEmitter();
      child.stdin = new PassThrough();
      child.stdout = new PassThrough();
      child.exitCode = null;
      child.signalCode = null;
      child.killed = false;
      child.frames = [];
      child.options = options;
      child.stdin.on("data", (line) => child.frames.push(JSON.parse(line)));
      child.finish = (code = 0) => {
        child.exitCode = code;
        child.emit("close", code);
      };
      child.kill = () => {
        child.killed = true;
        child.signalCode = "SIGTERM";
        child.emit("close", null, "SIGTERM");
        return true;
      };
      children.push(child);
      return child;
    },
  );
  syncBuiltinESMExports();
  const service = new native.NativeService("C:/fixture-profile");
  t.after(() => {
    for (const child of children) {
      child.finish();
      child.stdin.destroy();
      child.stdout.destroy();
    }
    spawn.mock.restore();
    stat.mock.restore();
    read.mock.restore();
    syncBuiltinESMExports();
  });
  return { service, session: await service.open(), children };
}

test("native deadlines bound ordinary operations and allow time for interactive prompts", () => {
  assert.equal(typeof native.nativeDeadline, "function");
  for (const op of ["status", "language", "login", "stop", "start"])
    assert.equal(native.nativeDeadline(op), 10_000, op);
  for (const op of [
    "pick",
    "confirm-commands",
    "set-login",
    "set-login-admin",
    "startup",
    "elevation",
  ])
    assert.equal(native.nativeDeadline(op), 120_000, op);
  assert.equal(native.nativeDeadline("pick", 5), 5);
  assert.equal(native.nativeDeadline("status", 0), 10_000);
  assert.equal(native.nativeDeadline("config-sync"), 60_000);
});

test("slow sync requests retain control capacity and correlate out-of-order replies", async (t) => {
  const { service, session } = await fixture(t);
  const sync = Array.from({ length: 4 }, (_, index) =>
    service.send(session, "config-sync", { action: "status", index }),
  );
  await assert.rejects(
    service.send(session, "config-sync", { action: "status" }),
    /native-busy/,
  );
  const status = service.send(session, "status");
  assert.equal(
    session.child.frames.length,
    5,
    "overflow never reaches the native queue",
  );
  const frames = [...session.child.frames];
  session.child.stdout.write(
    JSON.stringify({ id: frames[4].id, ok: true, data: { running: true } }) +
      "\n",
  );
  assert.deepEqual(await status, { running: true });
  for (let i = 3; i >= 0; i--)
    session.child.stdout.write(
      JSON.stringify({ id: frames[i].id, ok: true, data: { index: i } }) + "\n",
    );
  assert.deepEqual(
    await Promise.all(sync),
    [0, 1, 2, 3].map((index) => ({ index })),
  );
  assert.equal(session.pending.size, 0);
});

test("sync timeout cancels only its own request and preserves the helper host session", async (t) => {
  const { service, session } = await fixture(t);
  const sync = service.send(session, "config-sync", { action: "exchange" }, 5);
  const status = service.send(session, "status");
  const [syncFrame, statusFrame] = session.child.frames;
  assert.deepEqual(await sync, {
    version: 1,
    ok: false,
    error: { code: "writeUncertain" },
  });
  assert.equal(session.child.killed, false);
  assert.equal(service.session, session);
  assert.equal(session.pending.size, 1);
  assert.deepEqual(session.child.frames.at(-1).data, { id: syncFrame.id });
  assert.equal(session.child.frames.at(-1).op, "cancel-config-sync");
  session.child.stdout.write(
    JSON.stringify({ id: syncFrame.id, ok: true, data: "late" }) + "\n",
  );
  session.child.stdout.write(
    JSON.stringify({ id: statusFrame.id, ok: true, data: { running: true } }) +
      "\n",
  );
  assert.deepEqual(await status, { running: true });
  assert.equal(session.pending.size, 0);
});

test("call and send apply default deadlines to pending requests", async (t) => {
  const { service, session } = await fixture(t);
  const scheduled = [];
  const set = globalThis.setTimeout;
  t.mock.method(globalThis, "setTimeout", (fn, delay, ...args) => {
    scheduled.push(delay);
    return set(fn, delay, ...args);
  });
  const reply = () => {
    const frame = session.child.frames.at(-1);
    session.child.stdout.write(
      JSON.stringify({ id: frame.id, ok: true, data: true }) + "\n",
    );
  };
  const status = service.call("status");
  await Promise.resolve();
  reply();
  assert.equal(await status, true);
  const pick = service.send(session, "pick");
  reply();
  assert.equal(await pick, true);
  assert.deepEqual(scheduled, [10_000, 120_000]);
  assert.equal(session.pending.size, 0);
});

test("a timed out request terminates its native session and rejects every pending operation", async (t) => {
  const { service, session } = await fixture(t);
  const cleared = t.mock.method(globalThis, "clearTimeout");
  let readerClosed = false;
  session.reader.once("close", () => {
    readerClosed = true;
  });
  const timeout = assert.rejects(
    service.send(session, "pick", null, 5),
    /native-busy/,
  );
  const other = service.send(session, "status", null, 80);
  const otherResult = other.then(
    () => "resolved",
    (error) => error.message,
  );
  const entries = [...session.pending.values()];
  await timeout;
  assert.equal(session.child.killed, true);
  assert.equal(session.pending.size, 0);
  assert.equal(readerClosed, true);
  assert.equal(service.session, null);
  assert.equal(await otherResult, "native-disconnected");
  assert(
    entries.every((entry) =>
      cleared.mock.calls.some(({ arguments: args }) => args[0] === entry.timer),
    ),
  );
  session.child.stdout.write(
    JSON.stringify({
      id: session.child.frames[0].id,
      ok: true,
      data: "late",
    }) + "\n",
  );
  await assert.rejects(service.send(session, "status"), /native-disconnected/);
});

test("native exit clears pending timers and its reader exactly once", async (t) => {
  const { service, session } = await fixture(t);
  const cleared = t.mock.method(globalThis, "clearTimeout");
  let readerCloses = 0;
  let exits = 0;
  session.reader.on("close", () => {
    readerCloses++;
  });
  service.onExit = () => {
    exits++;
  };
  const request = assert.rejects(
    service.send(session, "status"),
    /native-disconnected/,
  );
  const [entry] = session.pending.values();
  session.child.finish();
  session.child.emit("close", 0);
  await request;
  await session.done;
  assert.equal(session.pending.size, 0);
  assert.equal(readerCloses, 1);
  assert.equal(exits, 1);
  assert.equal(service.session, null);
  assert(
    cleared.mock.calls.some(({ arguments: args }) => args[0] === entry.timer),
  );
});

test("a timeout avoids killing a process that has already exited", async (t) => {
  const { service, session } = await fixture(t);
  session.child.exitCode = 0;
  await assert.rejects(service.send(session, "status", null, 5), /native-busy/);
  assert.equal(session.child.killed, false);
  assert.equal(session.pending.size, 0);
  assert.equal(service.session, null);
});

test("graceful close does not kill an already exited child while its streams close", async (t) => {
  const { service, session } = await fixture(t);
  const original = globalThis.setTimeout;
  let forceClose;
  t.mock.method(globalThis, "setTimeout", (callback, delay, ...args) => {
    if (delay === 6000) forceClose = callback;
    return original(callback, delay, ...args);
  });
  const closing = service.close();
  session.child.exitCode = 0;
  forceClose();
  assert.equal(session.child.killed, false);
  session.child.finish();
  await closing;
});
