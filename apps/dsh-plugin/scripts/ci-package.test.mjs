import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { setPackageVersion } from "./ci-package.mjs";
import * as ciPackage from "./ci-package.mjs";
import {
  checkHosts,
  marketRows,
  followUp,
  recentRelease,
} from "./check-compatibility.mjs";

const name = "dsh-convenient-window";
const range = "0.2.2-rc.5 || 0.3.0-rc.1";
const tags = {
  latest: "0.2.2-rc.5",
  next: "0.3.0-rc.1",
  alpha: "0.3.0-alpha.1",
};

test("the Windows feed and npm latest/next are independent release targets", () => {
  const feed = 'version: "0.3.0-rc.1"\r\nfiles:\r\n  - url: example';
  assert.equal(checkHosts(range, feed, tags).windows, tags.next);
  assert.throws(() => checkHosts(tags.latest, feed, tags), /0\.3\.0-rc\.1/);
  assert.throws(() => checkHosts(tags.next, feed, tags), /0\.2\.2-rc\.5/);
  assert.throws(
    () => checkHosts(range, feed, { ...tags, next: "0.3.0-rc.2" }),
    /0\.3\.0-rc\.2/,
  );
  assert.throws(
    () => checkHosts(range, "version: 0.3.0-rc.10", tags),
    /0\.3\.0-rc\.10/,
  );
  assert.doesNotThrow(() => checkHosts(range, feed, { latest: tags.latest }));
});

test("empty feeds, missing tags and unbounded host declarations never pass", () => {
  const feed = "version: 0.3.0-rc.1";
  for (const text of [
    "",
    "<html>oops</html>",
    "version: latest",
    "  version: 0.3.0-rc.1",
  ])
    assert.throws(() => checkHosts(range, text, tags));
  assert.throws(() => checkHosts(range, feed, {}));
  assert.throws(() => checkHosts(`${range} || *`, feed, tags));
});

test("the installed-card catalog and both indexes must advertise the right release and range", () => {
  const version = "0.3.1";
  const current = { version, engines: { dsh: range } };
  const old = { version: "0.2.1", engines: { dsh: tags.latest } };
  const index = (...versions) => ({ plugins: [{ name, versions }] });
  const url =
    "https://github.com/ximizhou/convenient_window_free/tree/main/apps/dsh-plugin";
  const catalog = (version) => ({ plugins: [{ npm: name, version, url }] });
  const published = { name, ...current };
  const results = (list, a, b) =>
    marketRows(published, list, a, b).map((row) => row.ok);
  assert.deepEqual(
    results(catalog(version), index(old, current), index(current)),
    [true, true, true],
  );
  assert.deepEqual(
    results(catalog(old.version), index(old), index({ ...old, version })),
    [false, false, false],
  );
  assert.deepEqual(results({ plugins: [] }, index(), index({ version })), [
    false,
    false,
    false,
  ]);
  const rootOnly = catalog(version);
  rootOnly.plugins[0].url =
    "https://github.com/ximizhou/convenient_window_free";
  assert.equal(results(rootOnly, index(current), index(current))[0], false);
});

test("market follow-up distinguishes upstream refresh from CDN propagation and UI testing", () => {
  const published = "2026-12-13T10:58:17Z";
  const run = {
    created_at: "2026-12-14T02:34:55Z",
    status: "completed",
    conclusion: "success",
  };
  const pending = Array.from({ length: 5 }, () => ({
    version: "0.2.1",
    ok: false,
  }));
  assert.equal(
    followUp(pending, published, {
      ...run,
      created_at: "2026-12-13T02:33:00Z",
    }),
    "await-next-build",
  );
  assert.equal(
    followUp(pending, published, { ...run, status: "in_progress" }),
    "await-build",
  );
  assert.equal(
    followUp(pending, published, { ...run, conclusion: "failure" }),
    "check-build",
  );
  assert.equal(followUp(pending, published, null), "check-build");
  assert.equal(
    followUp(pending, published, { ...run, status: undefined }),
    "check-build",
  );
  assert.equal(followUp(pending, undefined, run), "check-build");
  assert.equal(followUp(pending, published, run), "request-targeted-refresh");
  pending[0].ok = true;
  assert.equal(followUp(pending, published, run), "check-distribution");
  assert.equal(
    followUp(
      pending.map(() => ({ version: "0.3.1", ok: true })),
      published,
      null,
    ),
    "verify-ui",
  );
});

test("incomplete catalogs never count as synchronized or justify a targeted refresh", () => {
  const published = "2026-12-13T10:58:17Z";
  const run = {
    created_at: "2026-12-14T02:34:55Z",
    status: "completed",
    conclusion: "success",
  };
  assert.equal(followUp([], published, run), "check-listing");
  const rows = Array.from({ length: 5 }, () => ({
    version: "0.2.1",
    ok: false,
  }));
  rows[0].entry = "https://github.com/ximizhou/convenient_window_free";
  assert.equal(followUp(rows, published, run), "check-listing");
  rows[0].entry = null;
  assert.equal(followUp(rows, published, run), "check-listing");
});

test("scheduled checks use the registry latest and include a recent dist-tag promotion", () => {
  const version = "0.3.1";
  const old = "2026-12-01T01:00:00Z";
  const now = Date.parse("2026-12-14T10:00:00Z");
  const metadata = {
    "dist-tags": { latest: version },
    time: { [version]: old, modified: old },
  };
  assert.equal(recentRelease(metadata, now), null);
  metadata.time.modified = "2026-12-14T09:30:00Z";
  assert.equal(recentRelease(metadata, now), version);
  delete metadata.time[version];
  assert.throws(() => recentRelease(metadata, now));
  assert.throws(() => recentRelease({ "dist-tags": {} }, now));
});

test("an installed old engine declaration fails before native validation", async (t) => {
  const dir = await fixture(t);
  const pkg = JSON.parse(
    await readFile(new URL("../package.json", import.meta.url)),
  );
  pkg.engines.dsh = tags.latest;
  await writeFile(join(dir, "package.json"), JSON.stringify(pkg));
  await assert.rejects(ciPackage.verifyInstalledPackage(dir), /engines\.dsh/);
});

async function fixture(t) {
  const dir = await mkdtemp(join(tmpdir(), "cw-ci-version-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  await writeFile(
    join(dir, "package.json"),
    JSON.stringify({
      name: "dsh-convenient-window",
      version: "0.2.1",
      productVersion: "0.6.12",
    }),
  );
  await writeFile(
    join(dir, "package-lock.json"),
    JSON.stringify({
      name: "dsh-convenient-window",
      version: "0.2.1",
      lockfileVersion: 3,
      packages: {
        "": { version: "0.2.1" },
        "node_modules/example": { version: "1.0.0" },
      },
    }),
  );
  return dir;
}

test("empty CI package version preserves the original manifest bytes", async (t) => {
  const dir = await fixture(t);
  const before = await Promise.all(
    ["package.json", "package-lock.json"].map((name) =>
      readFile(join(dir, name), "utf8"),
    ),
  );
  assert.equal(await setPackageVersion(dir, ""), "0.2.1");
  const after = await Promise.all(
    ["package.json", "package-lock.json"].map((name) =>
      readFile(join(dir, name), "utf8"),
    ),
  );
  assert.deepEqual(after, before);
});

test("CI prerelease version changes only package and root lock versions", async (t) => {
  const dir = await fixture(t);
  assert.equal(await setPackageVersion(dir, "0.2.1-adapt.1"), "0.2.1-adapt.1");
  const manifest = JSON.parse(
    await readFile(join(dir, "package.json"), "utf8"),
  );
  const lock = JSON.parse(
    await readFile(join(dir, "package-lock.json"), "utf8"),
  );
  assert.equal(manifest.version, "0.2.1-adapt.1");
  assert.equal(manifest.productVersion, "0.6.12");
  assert.equal(lock.version, manifest.version);
  assert.equal(lock.packages[""].version, manifest.version);
  assert.equal(lock.packages["node_modules/example"].version, "1.0.0");
});

test("CI package version accepts valid semantic versions", async (t) => {
  const dir = await fixture(t);
  for (const version of [
    "0.0.0",
    "1.2.3",
    "1.2.3-0",
    "1.2.3-alpha.1+build.007",
    "1.2.3-01a",
  ])
    assert.equal(await setPackageVersion(dir, version), version);
});

test("invalid CI package versions fail before either file changes", async (t) => {
  const dir = await fixture(t);
  const before = await readFile(join(dir, "package.json"), "utf8");
  const lockBefore = await readFile(join(dir, "package-lock.json"), "utf8");
  for (const version of [
    "patch",
    "v0.2.1",
    "01.2.3",
    "1.2",
    "1.2.3-01",
    "1.2.3-",
    "1.2.3+foo..bar",
    " 0.2.1",
    "0.2.1\n",
    "0.2.1;echo nope",
  ])
    await assert.rejects(
      setPackageVersion(dir, version),
      /Invalid package_version/,
    );
  assert.equal(await readFile(join(dir, "package.json"), "utf8"), before);
  assert.equal(
    await readFile(join(dir, "package-lock.json"), "utf8"),
    lockBefore,
  );
});

function smokeInput(overrides = {}) {
  return {
    status: {
      running: false,
      loginTargetValid: false,
      installedProfile: false,
    },
    error: undefined,
    exitCode: 0,
    killed: false,
    session: null,
    ...overrides,
  };
}

test("ordinary-token status smoke stays distinct from the elevated guard", () => {
  const input = smokeInput();
  assert.deepEqual(ciPackage.nativeSmokeResult(input), {
    outcome: "status-smoke",
    operation: "status",
    close: "graceful",
    exitCode: 0,
    status: input.status,
  });
});

test("only the exact ordinary-host-required exit 78 records the elevated-token guard", () => {
  const result = ciPackage.nativeSmokeResult(
    smokeInput({
      status: undefined,
      error: Error("ordinary-host-required"),
      exitCode: 78,
    }),
  );
  assert.deepEqual(result, {
    outcome: "elevated-token-guard",
    operation: "status",
    close: "graceful",
    exitCode: 78,
  });
  assert.equal("status" in result, false);
});

test("other errors and mismatched guard exit codes remain failures", () => {
  for (const [message, exitCode] of [
    ["native-disconnected", 78],
    ["native-busy", 78],
    ["ordinary-host-required", 0],
    ["ordinary-host-required", 1],
    ["ordinary-host-required", null],
  ]) {
    const error = Error(message);
    assert.throws(
      () => ciPackage.nativeSmokeResult(smokeInput({ error, exitCode })),
      (caught) => caught === error,
    );
  }
  assert.throws(() =>
    ciPackage.nativeSmokeResult(smokeInput({ exitCode: 78 })),
  );
});

test("both native outcomes require observed unforced shutdown and a cleared session", () => {
  for (const overrides of [
    { killed: true },
    { killed: undefined },
    { session: {} },
    { session: undefined },
  ]) {
    assert.throws(() => ciPackage.nativeSmokeResult(smokeInput(overrides)));
    assert.throws(() =>
      ciPackage.nativeSmokeResult(
        smokeInput({
          error: Error("ordinary-host-required"),
          exitCode: 78,
          ...overrides,
        }),
      ),
    );
  }
  for (const status of [
    undefined,
    {},
    { running: true },
    { running: false, loginTargetValid: "false", installedProfile: false },
    { running: false, loginTargetValid: false, installedProfile: null },
  ])
    assert.throws(() => ciPackage.nativeSmokeResult(smokeInput({ status })));
});

function cleanupBoundary(remove) {
  let elapsed = 0;
  const waits = [];
  return {
    waits,
    advance: (ms) => {
      elapsed += ms;
    },
    options: {
      remove,
      now: () => elapsed,
      wait: async (ms) => {
        waits.push(ms);
        elapsed += ms;
      },
    },
  };
}

const lockedProfile = () =>
  Object.assign(Error("WebView2 profile is locked"), { code: "EBUSY" });

test("profile cleanup retries only transient locks without rerunning the smoke", async () => {
  const path = "temporary-WebView2-profile";
  const calls = [];
  let runs = 0;
  const expected = { outcome: "status-smoke" };
  const boundary = cleanupBoundary(async (dir, options) => {
    calls.push([dir, options]);
    const code = ["EBUSY", "EPERM", "ENOTEMPTY"][calls.length - 1];
    if (code) throw Object.assign(Error(code), { code });
  });
  const result = await ciPackage.withSmokeProfileCleanup(
    async () => {
      runs += 1;
      return expected;
    },
    path,
    boundary.options,
  );
  assert.equal(result, expected);
  assert.equal(runs, 1);
  assert.deepEqual(boundary.waits, [100, 200, 300]);
  assert.deepEqual(
    calls,
    Array.from({ length: 4 }, () => [path, { recursive: true, force: true }]),
  );
});

test("persistent profile locks fail visibly after six attempts and 1500ms backoff", async () => {
  const cleanupError = lockedProfile();
  let attempts = 0;
  const boundary = cleanupBoundary(async () => {
    attempts += 1;
    throw cleanupError;
  });
  await assert.rejects(
    ciPackage.withSmokeProfileCleanup(
      async () => ({ outcome: "elevated-token-guard" }),
      "profile",
      boundary.options,
    ),
    (error) => {
      assert.match(
        error.message,
        /profile cleanup failed after elevated-token-guard/,
      );
      assert.equal(error.cause, cleanupError);
      return true;
    },
  );
  assert.equal(attempts, 6);
  assert.deepEqual(boundary.waits, [100, 200, 300, 400, 500]);
  assert.equal(
    boundary.waits.reduce((a, b) => a + b, 0),
    1500,
  );
});

test("exhausted cleanup preserves both the original smoke error and the lock error", async () => {
  const primary = Error("native-disconnected");
  const cleanupError = lockedProfile();
  const boundary = cleanupBoundary(async () => {
    throw cleanupError;
  });
  await assert.rejects(
    ciPackage.withSmokeProfileCleanup(
      async () => {
        throw primary;
      },
      "profile",
      boundary.options,
    ),
    (error) => {
      assert(error instanceof AggregateError);
      assert.equal(error.cause, primary);
      assert.deepEqual(error.errors, [primary, cleanupError]);
      assert.match(error.message, /profile cleanup failed/);
      return true;
    },
  );
});

test("recovered cleanup still propagates the exact original smoke error", async () => {
  const primary = Error("ordinary-host-required");
  let attempts = 0;
  const boundary = cleanupBoundary(async () => {
    if (++attempts === 1) throw lockedProfile();
  });
  await assert.rejects(
    ciPackage.withSmokeProfileCleanup(
      async () => {
        throw primary;
      },
      "profile",
      boundary.options,
    ),
    (error) => error === primary,
  );
  assert.equal(attempts, 2);
});

test("non-lock cleanup errors fail immediately without retry", async () => {
  for (const code of ["EIO", "EACCES"]) {
    const cleanupError = Object.assign(Error(code), { code });
    let attempts = 0;
    const boundary = cleanupBoundary(async () => {
      attempts += 1;
      throw cleanupError;
    });
    await assert.rejects(
      ciPackage.withSmokeProfileCleanup(
        async () => null,
        "profile",
        boundary.options,
      ),
      (error) => error.cause === cleanupError,
    );
    assert.equal(attempts, 1);
    assert.deepEqual(boundary.waits, []);
  }
});

test("profile cleanup starts no retry after its 2000ms window", async () => {
  const cleanupError = lockedProfile();
  let attempts = 0;
  const boundary = cleanupBoundary(async () => {
    attempts += 1;
    boundary.advance(1900);
    throw cleanupError;
  });
  await assert.rejects(
    ciPackage.withSmokeProfileCleanup(
      async () => null,
      "profile",
      boundary.options,
    ),
    (error) => error.cause === cleanupError,
  );
  assert.equal(attempts, 1);
  assert.deepEqual(boundary.waits, [100]);
});

test("profile cleanup removes only its disposable real filesystem fixture", async (t) => {
  const dir = await fixture(t);
  const expected = { outcome: "status-smoke" };
  assert.equal(
    await ciPackage.withSmokeProfileCleanup(async () => expected, dir),
    expected,
  );
  await assert.rejects(readFile(join(dir, "package.json")), { code: "ENOENT" });
});
