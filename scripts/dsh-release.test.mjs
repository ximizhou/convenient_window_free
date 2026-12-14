import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { allowed, checkUpstream, main, registryState, repo, validate, verifyArchive } from './dsh-release.mjs';

const name = 'dsh-convenient-window';
const version = '0.3.1';
const archive = Buffer.from('accepted fixture');
const digest = createHash('sha256').update(archive).digest('hex');
const commit = '4'.repeat(40);
const pkg = { name, version, productVersion: '0.6.13', os:['win32'], cpu:['x64'], engines:{dsh:'0.3.0-rc.1'}, repository: {
  url: `git+https://github.com/${repo}.git`, directory: 'apps/dsh-plugin',
} };
const manifest = { name, version, sourceCommit: commit, sourceRepository: repo,
  platform:'win32-x64', schemaVersion:1, engines:pkg.engines, helper:{version:pkg.productVersion},
  nativeIdentity:{name:'cw-dsh-native.exe',sha256:digest},
  productVersion: pkg.productVersion, nativeSmoke: {outcome:'status-smoke', exitCode:0},
  files: [{name:`${name}-${version}.tgz`, bytes:archive.length, sha256:digest}] };

test('only stable, canonical versions and an exact digest may be used', () => {
  validate(version, digest);
  for (const v of ['v0.3.1','0.3.1-beta.1','../0.3.1','01.0.0','0.3.1\n','1; echo'])
    assert.throws(() => validate(v,digest));
  assert.throws(() => validate(version,'a'.repeat(63)));
});

test('a newly published GitHub RC blocks a stale archive even before feeds refresh', () => {
  const releases = [
    {tag_name:'dsh-v0.3.0-rc.1', published_at:'2026-12-12T12:06:13Z'},
    {tag_name:'dsh-v0.3.0-rc.2', published_at:'2026-12-14T08:36:36Z'},
    {tag_name:'dsh-v0.3.0', draft:true, published_at:'2026-12-15T12:00:00Z'},
  ];
  assert.throws(() => checkUpstream('0.3.0-rc.1', releases), /GitHub 0\.3\.0-rc\.2/);
  assert.throws(() => checkUpstream('0.3.0-rc.20', releases));
  assert.throws(() => checkUpstream('0.3.0-rc.2', []));
  assert.equal(checkUpstream('0.3.0-rc.1 || 0.3.0-rc.2', releases), '0.3.0-rc.2');
});

test('promotion checks bytes, source, metadata, smoke and hooks', () => {
  const check = (p = pkg, m = manifest, bytes = archive) => verifyArchive(p,m,commit,bytes,version,digest);
  check();
  assert.throws(() => check(pkg,manifest,Buffer.from('other')));
  assert.throws(() => check({...pkg,engines:{dsh:'0.2.2-rc.1'}}));
  assert.throws(() => check({...pkg,os:['linux']}));
  assert.throws(() => check({...pkg,cpu:['arm64']}));
  assert.throws(() => check({...pkg,engines:{}},{...manifest,engines:{}}));
  for (const override of [{version:'1.0.0'},{name:'other'},{repository:{}},{publishConfig:{}},{scripts:{install:'x'}}])
    assert.throws(() => check({...pkg,...override}));
  for (const override of [{sourceCommit:'0'.repeat(40)},{sourceRepository:'other'},{files:[]},{nativeSmoke:{exitCode:1}},
    {helper:{version:'0.6.0'}},{nativeIdentity:{name:'magic-corners-helper.exe'}},{platform:'linux'}])
    assert.throws(() => check(pkg,{...manifest,...override}));
});

test('reruns verify identical published versions, never overwrite or roll back', () => {
  const state = (latest,versions = {},v = version) => registryState({name,'dist-tags':{latest},versions},v,digest);
  const record = {[version]:{dist:{tarball:`https://registry.npmjs.org/${name}/-/${name}-${version}.tgz`}}};
  assert.equal(state('0.3.0'),'publish');
  assert.equal(state('0.3.9',{},'0.3.10'),'publish');
  assert.equal(state(version,record),'verify');
  assert.throws(() => state('0.3.2'));
  assert.throws(() => state('0.3.0',record));
  assert.throws(() => state(version,{[version]:{dist:{tarball:'https://example.org'}}}));
});

test('a local command, different actor, branch, workflow or token cannot publish', async () => {
  const env = { GITHUB_ACTIONS:'true', GITHUB_REPOSITORY:repo, GITHUB_EVENT_NAME:'workflow_dispatch',
    GITHUB_REF:'refs/heads/main', GITHUB_ACTOR:'ximizhou', GITHUB_TRIGGERING_ACTOR:'ximizhou',
    GITHUB_WORKFLOW_REF:`${repo}/.github/workflows/publish-dsh.yml@refs/heads/main`,
    ACTIONS_ID_TOKEN_REQUEST_URL:'fixture', ACTIONS_ID_TOKEN_REQUEST_TOKEN:'fixture' };
  assert.ok(allowed(env));
  for (const key of Object.keys(env)) assert.ok(!allowed({...env,[key]:''}));
  assert.ok(!allowed({...env,NODE_AUTH_TOKEN:'unexpected'}));
  await assert.rejects(main('publish',{}),/Only the designated/);
});

test('manual dispatch only, verify by default, publish is isolated', () => {
  const workflow = readFileSync(new URL('../.github/workflows/publish-dsh.yml',import.meta.url),'utf8');
  const [preflight,publish] = workflow.split(/\n  publish:\s*\r?\n/);
  assert.match(preflight,/workflow_dispatch:/);
  assert.doesNotMatch(preflight,/\b(?:push|pull_request|schedule|id-token):/);
  assert.match(preflight,/default: verify/);
  assert.match(publish,/environment: production/);
  assert.match(publish,/id-token: write/);
  assert.match(publish,/inputs.mode == 'publish' && needs.verify.outputs.needs_publish == 'true'/);
  assert.doesNotMatch(workflow,/\b(?:npm ci|npm pack|npm install|secrets\.)/);
});
