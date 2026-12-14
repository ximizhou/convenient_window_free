import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { access, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath, pathToFileURL } from "node:url";
import { Script } from "node:vm";
import { setTimeout as delay } from "node:timers/promises";

const root = fileURLToPath(new URL("../", import.meta.url));
const json = async (path) => JSON.parse(await readFile(path, "utf8"));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const numeric = "(?:0|[1-9][0-9]*)";
const prerelease = "(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)";
const semver = new RegExp(
  String.raw`^${numeric}\.${numeric}\.${numeric}(?:-${prerelease}(?:\.${prerelease})*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$`,
);

export function isExactVersion(version) {
  return (
    typeof version === "string" &&
    version.trim() === version &&
    semver.test(version)
  );
}

// This command is used only in the disposable Actions checkout, never at install.
export async function setPackageVersion(dir, version = "") {
  if (version && !isExactVersion(version))
    throw Error(`Invalid package_version: ${JSON.stringify(version)}`);
  const manifestPath = join(dir, "package.json");
  const manifest = await json(manifestPath);
  if (!version) return manifest.version;
  const lockPath = join(dir, "package-lock.json");
  const lock = await json(lockPath);
  assert(
    lock.packages?.[""],
    "The package lock must contain its root package.",
  );
  manifest.version = version;
  lock.version = version;
  lock.packages[""].version = version;
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2) + "\n");
  await writeFile(lockPath, JSON.stringify(lock, null, 2) + "\n");
  return version;
}

export async function verifyInstalledPackage(dir) {
  dir = resolve(dir);
  const expected = await json(join(root, "package.json"));
  const metadata = await json(join(dir, "package.json"));
  assert.equal(metadata.name, expected.name);
  assert.equal(metadata.version, expected.version);
  assert.equal(metadata.productVersion, expected.productVersion);
  assert.equal(
    metadata.engines?.dsh,
    expected.engines.dsh,
    "Installed engines.dsh differs from source",
  );
  assert.equal(metadata.dependencies, undefined);
  assert.equal(metadata.optionalDependencies, undefined);
  for (const hook of ["install", "preinstall", "postinstall", "prepare"])
    assert(
      !(hook in (metadata.scripts || {})),
      `Unexpected install hook: ${hook}`,
    );
  assert.deepEqual(
    await readFile(join(dir, "runtime-assets.json")),
    await readFile(join(root, "runtime-assets.json")),
    "The installed helper manifest must match the pinned source manifest.",
  );
  const assets = await import(pathToFileURL(join(dir, "host/assets.js")));
  const native = await import(
    pathToFileURL(join(dir, "host/native-service.js"))
  );
  await assets.verifyPayload();
  const identity = await native.verifyNative();
  const { nativeInputs } = await import("./native-inputs.mjs");
  assert.equal(
    identity.inputs,
    await nativeInputs(),
    "Native source input hash mismatch.",
  );
  const notices = await readFile(join(dir, "lib/NATIVE-NOTICES.txt"));
  assert(notices.length >= 100000, "Native dependency notices are incomplete.");
  assert.equal(identity.notices, sha256(notices));
  for (const name of [
    "LICENSE",
    "README.md",
    "cordis.patch.yml",
    "host/assets.js",
    "host/errors.js",
    "host/helper.js",
    "host/index.js",
    "host/native-service.js",
    "host/panel-controller.js",
    "host/settings.js",
    "lib/THIRD-PARTY.txt",
    "lib/app-icon.png",
    "lib/client.js",
    "lib/defaults.json",
    "lib/model.mjs",
    "lib/panel.css",
    "lib/panel.html",
    "lib/panel.js",
  ])
    await access(join(dir, name));
  for (const name of ["panel.js", "client.js"])
    new Script(await readFile(join(dir, "lib", name), "utf8"));
  assert(
    String(await readFile(join(dir, "lib/client.js"))).includes(
      "sidebar.panellist",
    ),
  );
  const patch = await readFile(join(dir, "cordis.patch.yml"), "utf8");
  const names = [...patch.matchAll(/^\s+name: (.+?)\s*$/gm)].map(
    (match) => match[1],
  );
  assert.deepEqual(names, [metadata.name]);
  assert(/^\s*- insert:\s*$/m.test(patch));
  assert(/^\s*- id: ([a-z0-9-]+)\s*$/m.test(patch));
  return { metadata, identity, helper: assets.assets };
}

export function nativeSmokeResult({
  status,
  error,
  exitCode,
  killed,
  session,
}) {
  if (
    error !== undefined &&
    (error?.message !== "ordinary-host-required" || exitCode !== 78)
  )
    throw error;
  assert.equal(killed, false, "Native smoke must not need forced termination.");
  assert.equal(session, null, "Native smoke must clear its session.");
  if (error !== undefined) {
    return {
      outcome: "elevated-token-guard",
      operation: "status",
      close: "graceful",
      exitCode: 78,
    };
  }
  assert.equal(exitCode, 0, "Native status smoke must shut down cleanly.");
  assert.equal(status.running, false);
  assert.equal(typeof status.loginTargetValid, "boolean");
  assert.equal(typeof status.installedProfile, "boolean");
  return {
    outcome: "status-smoke",
    operation: "status",
    close: "graceful",
    exitCode: 0,
    status,
  };
}

const cleanupRetryDelays = [100, 200, 300, 400, 500];
const cleanupRetryWindowMs = 2000;
const cleanupLockCodes = new Set(["EBUSY", "EPERM", "ENOTEMPTY"]);

export async function withSmokeProfileCleanup(
  operation,
  dir,
  { remove = rm, wait = delay, now = () => performance.now() } = {},
) {
  let result;
  let failure;
  try {
    result = await operation();
  } catch (error) {
    failure = { error };
  }
  try {
    const deadline = now() + cleanupRetryWindowMs;
    // At most six removes and 1500ms backoff. Never start another retry after
    // the 2000ms window; an individual filesystem call must still settle.
    for (let attempt = 0; ; attempt += 1) {
      try {
        await remove(dir, { recursive: true, force: true });
        break;
      } catch (error) {
        if (
          !cleanupLockCodes.has(error?.code) ||
          attempt === cleanupRetryDelays.length
        )
          throw error;
        const waitMs = Math.min(cleanupRetryDelays[attempt], deadline - now());
        if (waitMs <= 0) throw error;
        await wait(waitMs);
        if (now() >= deadline) throw error;
      }
    }
  } catch (cleanupError) {
    if (failure)
      throw new AggregateError(
        [failure.error, cleanupError],
        `Native smoke failed; profile cleanup failed: ${dir}`,
        { cause: failure.error },
      );
    const outcome = result?.outcome ? ` after ${result.outcome}` : "";
    throw new Error(`Native smoke profile cleanup failed${outcome}: ${dir}`, {
      cause: cleanupError,
    });
  }
  if (failure) throw failure.error;
  return result;
}

export async function smokeNative(dir) {
  assert.equal(process.platform, "win32", "Native smoke requires Windows.");
  assert.equal(process.arch, "x64", "Native smoke requires x64.");
  const { NativeService } = await import(
    pathToFileURL(join(resolve(dir), "host/native-service.js"))
  );
  const data = await mkdtemp(join(tmpdir(), "cw-ci-status-"));
  return withSmokeProfileCleanup(async () => {
    const service = new NativeService(data);
    let child;
    let status;
    let error;
    try {
      const session = await service.open();
      child = session.child;
      assert(
        Number.isInteger(child.pid),
        "A real native child must have a PID.",
      );
      try {
        status = await service.call("status", null, 30000);
      } catch (cause) {
        error = cause;
      }
    } finally {
      await service.close();
    }
    return nativeSmokeResult({
      status,
      error,
      exitCode: child.exitCode,
      killed: child.killed,
      session: service.session,
    });
  }, data);
}

export async function writePackageEvidence(tarball, installed, output) {
  output = resolve(output);
  tarball = resolve(tarball);
  assert.equal(
    dirname(tarball),
    output,
    "The tarball must be in the artifact directory.",
  );
  const packed = execFileSync(
    "tar",
    ["-xOf", tarball, "package/package.json"],
    {
      windowsHide: true,
    },
  );
  assert(
    packed.equals(await readFile(join(installed, "package.json"))),
    "The archive and installed package.json must be identical.",
  );
  const { metadata, identity, helper } =
    await verifyInstalledPackage(installed);
  const smoke = await smokeNative(installed);
  const bytes = await readFile(tarball);
  const manifest = {
    schemaVersion: 1,
    name: metadata.name,
    version: metadata.version,
    productVersion: metadata.productVersion,
    engines: metadata.engines,
    platform: "win32-x64",
    sourceCommit: process.env.GITHUB_SHA || null,
    sourceRepository: process.env.GITHUB_REPOSITORY || null,
    workflowRun: process.env.GITHUB_RUN_ID || null,
    nativeIdentity: identity,
    helper,
    nativeSmoke: smoke,
    files: [
      { name: basename(tarball), bytes: bytes.length, sha256: sha256(bytes) },
    ],
  };
  const text = JSON.stringify(manifest, null, 2) + "\n";
  await writeFile(join(output, "release-manifest.json"), text);
  await writeFile(
    join(output, "SHA256SUMS"),
    `${sha256(bytes)}  ${basename(tarball)}\n${sha256(text)}  release-manifest.json\n`,
  );
  console.log(
    JSON.stringify({
      package: basename(tarball),
      version: metadata.version,
      smoke,
    }),
  );
  return manifest;
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href
) {
  const [command, ...args] = process.argv.slice(2);
  if (command === "version")
    console.log(
      await setPackageVersion(root, process.env.PACKAGE_VERSION || ""),
    );
  else if (command === "verify" && args.length === 3)
    await writePackageEvidence(...args);
  else
    throw Error(
      "Usage: ci-package.mjs version | verify TARBALL INSTALLED_PACKAGE OUTPUT_DIR",
    );
}
