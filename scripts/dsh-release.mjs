// Never check out or execute code from the release being promoted.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';
import { checkReleaseHosts } from '../apps/dsh-plugin/scripts/check-compatibility.mjs';

export const repo = 'ximizhou/convenient_window_free';
const name = 'dsh-convenient-window';
const registry = 'https://registry.npmjs.org';
const stable = /^(?:0|[1-9]\d{0,8})\.(?:0|[1-9]\d{0,8})\.(?:0|[1-9]\d{0,8})$/;
const sha = bytes => createHash('sha256').update(bytes).digest('hex');

export function validate(version, digest) {
  assert.match(version, stable);
  assert.match(digest, /^[a-f0-9]{64}$/);
}

export function allowed(env) {
  return env.GITHUB_ACTIONS === 'true' && env.GITHUB_REPOSITORY === repo &&
    env.GITHUB_WORKFLOW_REF === `${repo}/.github/workflows/publish-dsh.yml@refs/heads/main` &&
    env.GITHUB_EVENT_NAME === 'workflow_dispatch' && env.GITHUB_REF === 'refs/heads/main' &&
    env.GITHUB_ACTOR === 'ximizhou' && env.GITHUB_TRIGGERING_ACTOR === 'ximizhou' &&
    !!env.ACTIONS_ID_TOKEN_REQUEST_URL && !!env.ACTIONS_ID_TOKEN_REQUEST_TOKEN &&
    !env.NPM_TOKEN && !env.NODE_AUTH_TOKEN;
}

function download(url, json = false) {
  const data = execFileSync(process.platform === 'win32' ? 'curl.exe' : 'curl', [
    '--disable', '--proto', '=https', '--proto-redir', '=https', '-sSL',
    '--max-time', '60', '--retry', '2', '--retry-max-time', '75', '--write-out', '%{http_code}', url,
  ], {maxBuffer: 32 * 1024 * 1024, timeout: 140000});
  const status = data.subarray(-3).toString();
  if (status !== '200') throw new Error(`HTTP ${status}: ${url}`);
  const bytes = data.subarray(0, -3);
  return json ? JSON.parse(bytes) : bytes;
}

export function verifyArchive(pkg, manifest, commit, archive, version, digest) {
  validate(version, digest);
  assert.match(commit, /^[0-9a-f]{40}$/);
  assert.equal(manifest.sourceCommit, commit);
  assert.equal(manifest.sourceRepository, repo);
  assert.equal(manifest.name, name);
  assert.equal(manifest.version, version);
  assert.equal(manifest.schemaVersion, 1);
  assert.equal(manifest.platform, 'win32-x64');
  assert.match(manifest.productVersion, stable);
  assert.equal(manifest.helper?.version, manifest.productVersion);
  assert.equal(manifest.nativeIdentity?.name, 'cw-dsh-native.exe');
  assert.match(manifest.nativeIdentity.sha256, /^[a-f0-9]{64}$/);
  assert.equal(manifest.nativeSmoke?.outcome, 'status-smoke');
  assert.equal(manifest.nativeSmoke.exitCode, 0);
  assert.equal(sha(archive), digest);
  assert.deepEqual(manifest.files, [{name: `${name}-${version}.tgz`, bytes: archive.length, sha256: digest}]);
  assert.equal(pkg.name, name);
  assert.equal(pkg.version, version);
  assert.equal(pkg.productVersion, manifest.productVersion);
  assert.ok(pkg.engines?.dsh?.trim(), 'Missing DSH compatibility range');
  assert.equal(pkg.engines.dsh, manifest.engines?.dsh);
  assert.deepEqual(pkg.os, ['win32']);
  assert.deepEqual(pkg.cpu, ['x64']);
  assert.equal(pkg.repository?.url, `git+https://github.com/${repo}.git`);
  assert.equal(pkg.repository.directory, 'apps/dsh-plugin');
  assert.equal(pkg.publishConfig, undefined);
  for (const hook of ['preinstall','install','postinstall','prepare','prepublishOnly','publish','postpublish'])
    assert.equal(pkg.scripts?.[hook], undefined, `Unexpected hook: ${hook}`);
}

// Shared runner IPs can exhaust GitHub's anonymous API quota. Keep the job
// identity out of asset downloads, archive inspection and the npm process.
export function githubReader(env, run = execFileSync) {
  const token = env.DSH_GITHUB_READ_TOKEN;
  delete env.DSH_GITHUB_READ_TOKEN;
  if (env.GITHUB_ACTIONS === 'true') assert.ok(token, 'Missing GitHub read identity');
  return path => {
    assert.ok(path.startsWith('/repos/'), 'Expected a GitHub repository API path');
    if (!token) return download(`https://api.github.com${path}`, true);
    return JSON.parse(run('gh', ['api', '--hostname', 'github.com', path], {
      env: { PATH: env.PATH, HOME: env.HOME, GH_TOKEN: token },
      maxBuffer: 32 * 1024 * 1024, timeout: 60000,
    }));
  };
}

export function githubPackage(version, digest, allowCandidate = false, read = githubReader(process.env)) {
  validate(version, digest);
  const tag = `dsh-v${version}`;
  const api = `/repos/${repo}`;
  const release = read(`${api}/releases/tags/${tag}`);
  const ref = read(`${api}/git/ref/tags/${tag}`);
  assert.equal(release.tag_name, tag);
  assert.equal(release.draft, false);
  if (!allowCandidate) assert.equal(release.prerelease, false);
  assert.equal(ref.object.type, 'commit');
  const file = `${name}-${version}.tgz`;
  const names = [file, 'release-manifest.json', 'SHA256SUMS'];
  assert.deepEqual(release.assets.map(a => a.name).sort(), [...names].sort());
  const [archive, meta, sums] = names.map(asset => {
    const row = release.assets.find(a => a.name === asset);
    const bytes = download(`https://github.com/${repo}/releases/download/${tag}/${asset}`);
    assert.equal(row.size, bytes.length);
    assert.equal(row.digest, `sha256:${sha(bytes)}`);
    return bytes;
  });
  assert.equal(sha(archive), digest);
  assert.deepEqual(sums.toString().trim().split(/\r?\n/).sort(), [
    `${digest}  ${file}`, `${sha(meta)}  release-manifest.json`,
  ].sort());
  const member = (path, maxBuffer = 128 * 1024) => execFileSync('tar', ['-xzOf', '-', `package/${path}`], {
    input: archive, timeout: 10000, maxBuffer,
  });
  const pkg = JSON.parse(member('package.json'));
  const manifest = JSON.parse(meta);
  verifyArchive(pkg, manifest, ref.object.sha, archive, version, digest);
  assert.deepEqual(JSON.parse(member('runtime-assets.json')), manifest.helper);
  assert.deepEqual(JSON.parse(member('lib/native-identity.json')), manifest.nativeIdentity);
  const native = member('lib/cw-dsh-native.exe', 32 * 1024 * 1024);
  assert.equal(native.length, manifest.nativeIdentity.bytes);
  assert.equal(sha(native), manifest.nativeIdentity.sha256);
  return { archive, file, release, manifest };
}

export function registryState(packument, version, digest) {
  validate(version, digest);
  assert.equal(packument.name, name);
  const latest = packument['dist-tags'].latest;
  assert.match(latest, stable);
  const current = packument.versions[version];
  if (current) {
    assert.equal(latest, version, 'Version exists but is not latest; never retag automatically');
    assert.equal(current.dist.tarball, `${registry}/${name}/-/${name}-${version}.tgz`);
    return 'verify';
  }
  const parts = latest.split('.').map(Number);
  const diff = version.split('.').map((n,i) => Number(n) - parts[i]).find(n => n !== 0);
  assert.ok(diff > 0, `Refusing to move latest backwards from ${latest}`);
  return 'publish';
}

function inspectRegistry(version, digest) {
  const packument = download(`${registry}/${name}`, true);
  const state = registryState(packument, version, digest);
  if (state === 'verify') {
    // A premature tarball request can cache a 404 before registry replication finishes.
    const record = download(`${registry}/${name}/${version}`, true);
    assert.equal(record.version, version);
    assert.equal(record.dist.tarball, packument.versions[version].dist.tarball);
    const bytes = download(record.dist.tarball);
    assert.equal(sha(bytes), digest, 'npm archive differs from acceptance');
    assert.equal(record.dist.integrity, `sha512-${createHash('sha512').update(bytes).digest('base64')}`);
  }
  return state;
}

export function checkUpstream(range, releases) {
  const release = releases.filter(r => !r.draft && /^dsh-v\d+\.\d+\.\d+(?:-rc\.\d+)?$/.test(r.tag_name))
    .sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))[0];
  assert.ok(release && Number.isFinite(Date.parse(release.published_at)), 'Cannot identify the latest DSH release');
  const version = release.tag_name.slice('dsh-v'.length);
  assert.ok(range.split('||').some(pin => pin.trim() === version),
    `DSH GitHub ${version} missing from engines.dsh. Test the host before publishing.`);
  return version;
}

export async function main(mode, env = process.env) {
  assert.ok(['candidate', 'verify', 'publish'].includes(mode));
  if (mode === 'publish') assert.ok(allowed(env), 'Only the designated OIDC workflow may publish');
  const { DSH_VERSION: version, DSH_SHA256: digest } = env;
  const read = githubReader(env);
  const { archive, file, release, manifest } = githubPackage(version, digest, mode === 'candidate', read);
  const state = inspectRegistry(version, digest);
  // Recheck the accepted archive on both jobs. A newer host must not block readback of an existing version.
  if (state === 'publish') {
    const range = manifest.engines.dsh;
    const github = checkUpstream(range, read('/repos/deepseek-ai/deepseek-harness/releases'));
    const hosts = await checkReleaseHosts(range);
    console.error('Verified DSH hosts:', { github, ...hosts });
  }
  if (mode === 'candidate') {
    assert.ok(!release.prerelease || state === 'publish', 'npm is already live but GitHub is a pre-release');
    console.log(JSON.stringify({ state, release, manifest }));
    return;
  }
  console.log(`Verified GitHub ${file} ${digest}; build ${manifest.sourceCommit}; DSH ${manifest.engines.dsh}; registry action: ${state}`);
  if (mode === 'verify') {
    if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `needs_publish=${state === 'publish'}\n`);
    return;
  }
  if (state === 'verify') return;
  const dir = mkdtempSync(join(tmpdir(), 'dsh-publish-'));
  writeFileSync(join(dir, file), archive, { flag: 'wx' });
  execFileSync('npm', ['publish', `./${file}`, '--ignore-scripts', '--access=public', '--tag=latest', '--provenance',
    `--registry=${registry}/`, '--fetch-retries=0'], {cwd:dir, stdio:'inherit', timeout:120000});
  // Registry replication and a cached 404 can each take several minutes.
  // Keep 40 read-only checks, backing off after the first minute.
  console.log(`npm accepted ${file}; waiting for registry metadata and the public archive`);
  for (let i = 0; i < 40; i++) {
    await delay(i < 6 ? 10000 : 20000);
    try {
      if (inspectRegistry(version, digest) === 'verify') {
        console.log(`Verified npm latest and anonymous download of ${file}`);
        return;
      }
    } catch (err) {
      if (!/^HTTP (404|429|5\d\d):/.test(err.message)) throw err;
    }
  }
  throw new Error('Publication submitted but not yet verified. Run verify before any further action.');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  await main(process.argv[2]);
