import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { once } from 'node:events';
import { runInNewContext } from 'node:vm';
import {
  apply,
  dataDir,
  handler,
  name as hostName,
  permitted,
} from '../host/index.js';
import { initial, runtimeConfig, validate } from '../host/settings.js';
import { listenerPids, matchesReady } from '../host/helper.js';
import { assets, metadata } from '../host/assets.js';
import {
  PanelController,
  readPanel,
  configuredCommands,
  validNativePayload,
  resolvePanelLanguage,
} from '../host/panel-controller.js';
import { defaultSettings } from '../lib/model.mjs';

async function fixture(t) {
  const dir = await mkdtemp(
    join(process.env.CW_TEST_TMP || tmpdir(), 'cw-unit-'),
  );
  t.after(() => rm(dir, { recursive: true, force: true }));
  const calls = [];
  const helper = {
    running: false,
    stops: 0,
    start() {
      this.running = true;
      this.onFrame({ type: 'helper.ready', data: {} });
    },
    stop() {
      this.stops++;
      this.running = false;
    },
    apply(c, r, l) {
      calls.push([c, r, l]);
    },
    ws: {
      send(raw) {
        calls.push(JSON.parse(raw));
      },
    },
  };
  const c = new PanelController(dir, helper);
  return {
    dir,
    c,
    calls,
    helper,
    cmd: async (action, args = {}) => {
      const v = await c.request(null);
      return c.request({ session: v.session, rev: v.rev, action, ...args });
    },
  };
}
test('maps choices to the existing schema, enables only the chosen hover action', async () => {
  const p = initial(),
    empty = await runtimeConfig(p);
  assert.equal(empty.schemaVersion, 9);
  assert.equal(empty.hotzonesEnabled, false);
  p.edgeHide = true;
  p.edges = ['left', 'top'];
  p.corners['top-left'] = 'show-desktop';
  p.hoverDelayMs = 850;
  const cfg = await runtimeConfig(p);
  assert.deepEqual(cfg.edgeHide.edges, p.edges);
  assert(cfg.edgeHide.enabled);
  assert(cfg.hotzonesEnabled);
  for (const key of [
    'topmostPin',
    'mouseGestures',
    'windowDrag',
    'taskbarAppearance',
  ])
    assert.equal(cfg[key].enabled, false);
  const active = cfg.hotzones.filter((z) => z.enabled);
  assert.deepEqual(
    active.map((z) => z.id),
    ['top-left'],
  );
  const slots = cfg.hotzones
    .flatMap((z) => z.actions)
    .filter((a) => a.action.kind !== 'none');
  assert.equal(slots.length, 1);
  assert.deepEqual(
    [slots[0].trigger, slots[0].action.kind, slots[0].hoverDelayMs],
    ['hover', 'show-desktop', 850],
  );
});
test('rejects invalid or unknown settings instead of passing arbitrary actions to the helper', () => {
  for (const edit of [
    { edges: [] },
    { edges: ['left', 'left'] },
    { edgeHide: 1 },
    { hoverDelayMs: 99 },
    { hoverDelayMs: 2500 },
    { extra: true },
    { corners: { ...initial().corners, 'top-left': 'unknown' } },
  ])
    assert.throws(
      () => validate({ ...initial(), ...edit }),
      /invalid-settings/,
    );
  assert.throws(() => dataDir({ dir: 'relative' }));
  assert.equal(
    dataDir({ dir: resolve('profile') }),
    resolve('profile', 'convenient-window'),
  );
});
test('reads legacy choices without modifying them, saves a new desktop schema and rejects stale or corrupt writes', async (t) => {
  const { dir, c, cmd } = await fixture(t);
  const p = initial();
  p.edgeHide = true;
  p.edges = ['left'];
  p.corners['top-right'] = 'show-desktop';
  const old = JSON.stringify({ format: 1, rev: 13, prefs: p });
  await writeFile(join(dir, 'settings.json'), old);
  const s = await c.request(null);
  assert.equal(s.settings.enabled, false);
  assert(s.settings.edgeHide.enabled);
  assert.deepEqual(s.settings.edgeHide.edges, ['left']);
  assert(s.settings.hotzones.find((z) => z.id === 'top-right').enabled);
  assert.deepEqual(await readdir(dir), ['settings.json']);
  const next = await cmd('save', {
    settings: {
      ...s.settings,
      windowDrag: { ...s.settings.windowDrag, enabled: true },
    },
  });
  assert.equal(next.rev, 1);
  assert.equal((await readPanel(dir)).settings.windowDrag.enabled, true);
  assert.equal(await readFile(join(dir, 'settings.json'), 'utf8'), old);
  await assert.rejects(
    c.request({
      session: s.session,
      rev: 0,
      action: 'save',
      settings: s.settings,
    }),
    /stale/,
  );
  await writeFile(join(dir, 'panel-settings.json'), 'bad');
  await assert.rejects(readPanel(dir), /unreadable/);
});
test('uses only saved desktop settings for IPC, explicit feature allowlist; never returns a token', async (t) => {
  const { c, cmd, calls } = await fixture(t);
  const base = await c.request(null);
  const s = {
    ...base.settings,
    enabled: true,
    windowDrag: { ...base.settings.windowDrag, enabled: true },
    topmostPin: { ...base.settings.topmostPin, enabled: true },
  };
  await cmd('save', { settings: s });
  await cmd('start');
  const first = await cmd('observe', { cursor: null });
  assert.equal(first.frames[0].type, 'helper.ready');
  await cmd('engine', {
    id: 'id',
    type: 'config.update',
    epoch: first.epoch,
    data: { revision: 4, config: { enabled: false } },
  });
  assert(calls.at(-1)[0].enabled);
  assert(calls.at(-1)[0].windowDrag.enabled);
  assert.equal(calls.at(-1)[1], 4);
  await assert.rejects(
    cmd('engine', { id: 'cmd', epoch: first.epoch, type: 'unknown', data: {} }),
    /invalid-command/,
  );
  await assert.rejects(
    cmd('engine', {
      id: 'cmd',
      epoch: 'previous',
      type: 'helper.ping',
      data: {},
    }),
  );
  assert(!Object.hasOwn(await c.request(null), 'token'));
  await cmd('stop');
  assert.equal((await c.request(null)).running, false);
});
test('day and night palettes persist separately across panel restarts and stay local', async (t) => {
  const { c, cmd, dir, calls } = await fixture(t);
  const day = 'convenient-window-light-palette';
  const night = 'convenient-window-dark-palette';
  const before = await cmd('sync-read');
  await cmd('view', { key: day, previous: null, value: 'mist' });
  await cmd('view', { key: night, previous: null, value: 'warm' });
  await cmd('view', { key: day, previous: 'mist', value: 'silver' });
  await assert.rejects(cmd('view', { key: day, previous: 'mist', value: 'classic' }), /stale/);
  await assert.rejects(cmd('view', { key: night, previous: 'warm', value: 'other' }), /invalid-settings/);
  const reopened = await new PanelController(dir).request(null);
  assert.equal(reopened.view[day], 'silver');
  assert.equal(reopened.view[night], 'warm');
  await cmd('view', { key: night, previous: 'warm', value: 'classic' });
  assert.equal((await c.request(null)).view[night], 'classic');
  assert.deepEqual(await cmd('sync-read'), before);
  assert.deepEqual(calls, []);
});
test('view data persists within its profile, concurrent edits conflict; command actions are not silently accepted', async (t) => {
  const { c, cmd, dir } = await fixture(t);
  await cmd('view', {
    key: 'convenient-window-language',
    value: 'en-US',
    previous: null,
  });
  await assert.rejects(
    cmd('view', {
      key: 'convenient-window-language',
      value: 'zh-CN',
      previous: null,
    }),
    /stale/,
  );
  await assert.rejects(
    cmd('view', { key: 'unknown', value: 'x', previous: null }),
  );
  assert.equal(
    (await new PanelController(dir).request(null)).view[
      'convenient-window-language'
    ],
    'en-US',
  );
  const cfg = structuredClone(defaultSettings);
  cfg.mouseGestures.gestures[0].action = {
    kind: 'open-command',
    value: 'not run',
  };
  assert.deepEqual(configuredCommands(cfg), ['not run']);
  let allow = false;
  const prompts = [];
  c.helper.native = {
    call: async (op, data) => {
      assert.equal(op, 'confirm-commands');
      prompts.push(data);
      return allow;
    },
  };
  const before = await c.request(null);
  await assert.rejects(cmd('save', { settings: cfg }), /cancelled/);
  assert.deepEqual(await c.request(null), before);
  allow = true;
  await cmd('save', { settings: cfg });
  await cmd('save', { settings: cfg });
  assert.deepEqual(prompts, [['not run'], ['not run']]);
  await assert.rejects(
    cmd('native', { op: 'confirm-commands', data: [] }),
    /invalid-command/,
  );
});
test('filters duplicate layout listeners even with no panel and keeps the stash language on the wire only', async (t) => {
  const { c, cmd, calls } = await fixture(t);
  await cmd('view', { key: 'convenient-window-layouts', previous: null, value: JSON.stringify([
    { id: 'a', shortcut: 'Ctrl+1' }, { id: 'b', shortcut: 'Ctrl+1' }, { id: 'c', shortcut: 'Ctrl+2' },
  ]) });
  await cmd('view', { key: 'convenient-window-language', previous: null, value: 'en-US' });
  await cmd('save', { settings: { ...(await c.request(null)).settings, enabled: true } });
  await cmd('start');
  assert.deepEqual(calls.at(-1).data.hotkeys, [{ id: 'c', accelerator: 'Ctrl+2' }]);
  c.record({ type: 'helper.ready', data: { platform: { capabilities: { floatingStash: true } } } });
  const { epoch } = await cmd('observe', { cursor: null });
  await cmd('engine', { id: 'cfg', type: 'config.update', epoch, data: { revision: 2 } });
  assert.equal(calls.at(-1)[0].floatingStash.english, true);
  assert.equal(c.helperSettings('zh-CN').floatingStash.english, false);
  assert.equal((await c.request(null)).settings.floatingStash.english, undefined);
});
test('usage history is read-only and returns lifetime and daily counts to the panel', async (t) => {
  const { c, cmd, calls } = await fixture(t);
  await cmd('save', { settings: { ...(await c.request(null)).settings, enabled: true } });
  await cmd('start');
  c.record({ type: 'helper.ready', data: { usageHistory: true } });
  const { epoch, cursor } = await cmd('observe', { cursor: null });
  await cmd('engine', { type: 'usage.history.get', id: 'stats-1', epoch, data: { totalActions: 0 } });
  assert.equal(calls.at(-1).type, 'usage.history.get');
  assert.deepEqual(calls.at(-1).data, {});
  const reply = { type: 'usage.history', data: {
    requestId: 'stats-1',
    today: '2026-12-19', totalActions: 121, byAction: { shortcut: 121 },
    days: [{ date: '2026-12-19', actions: 3, byAction: { shortcut: 3 } }],
  } };
  c.record(reply);
  assert.deepEqual((await cmd('observe', { epoch, cursor })).frames, [reply]);
});
test('floating restore keeps the panel request id and reports the engine result', async (t) => {
  const { c, cmd, calls } = await fixture(t);
  await cmd('save', { settings: { ...(await c.request(null)).settings, enabled: true } });
  await cmd('start');
  c.record({ type: 'helper.ready', data: { platform: { capabilities: { floatingStash: true } } } });
  const { epoch, cursor } = await cmd('observe', { cursor: null });
  await cmd('engine', { type: 'floating.restoreAll', id: 'restore-1', epoch, data: { ignored: true } });
  assert.equal(calls.at(-1).type, 'floating.restoreAll');
  assert.equal(calls.at(-1).id, 'restore-1');
  assert.deepEqual(calls.at(-1).data, {});
  const reply = { type: 'floating.restored', data: { requestId: 'restore-1', restored: 3, skipped: 1 } };
  c.record(reply);
  assert.deepEqual((await cmd('observe', { epoch, cursor })).frames, [reply]);
});
test('bounded event history rejects obsolete epoch and cursor; owner-side hotkeys persist without the tab', async (t) => {
  const { c, calls, cmd } = await fixture(t);
  await cmd('view', {
    key: 'convenient-window-layouts',
    previous: null,
    value: JSON.stringify([{ id: 'desk', shortcut: 'Ctrl+1', windows: [] }]),
  });
  await cmd('save', {
    settings: { ...(await c.request(null)).settings, enabled: true },
  });
  await cmd('start');
  assert.equal(calls.at(-1).type, 'shortcut.hotkeys.sync');
  const trigger = (accelerator) => c.record({ type: 'shortcut.hotkey.triggered', data: { hotkeyId: 'desk', accelerator } });
  const recording = (recorder, active) => cmd('engine', { id: 'sync', epoch: c.epoch, type: 'shortcut.hotkeys.sync',
    data: { recorder, recording: active, hotkeys: active ? [] : [{ id: 'ignored', accelerator: 'Ctrl+9' }] } });
  await recording('tab-1', true);
  await recording('tab-2', true);
  await recording('tab-1', false);
  assert.deepEqual(calls.at(-1).data.hotkeys, []);
  trigger('Ctrl+1');
  assert.equal(calls.at(-1).type, 'shortcut.hotkeys.sync');
  await recording('tab-2', false);
  assert.deepEqual(calls.at(-1).data.hotkeys, [{ id: 'desk', accelerator: 'Ctrl+1' }]);
  trigger('Ctrl+2');
  assert.equal(calls.at(-1).type, 'shortcut.hotkeys.sync');
  trigger('Ctrl+1');
  assert.equal(calls.at(-1).type, 'window.layout.restore');
  const { epoch, cursor } = await cmd('observe', { cursor: null });
  c.record({ type: 'helper.pong', data: {} });
  assert.equal(
    (await cmd('observe', { epoch, cursor })).frames[0].type,
    'helper.pong',
  );
  for (let i = 0; i < 140; i++) c.record({ type: 'helper.pong' });
  await assert.rejects(cmd('observe', { epoch, cursor }), /stream-expired/);
  await assert.rejects(cmd('observe', { epoch: 'old', cursor: null }));
});
test('requires owned listener and handshaken PID, protocol and ordinary privilege', () => {
  const ready = {
    processId: 12,
    version: assets.version,
    protocolVersion: 7,
    schemaVersion: 9,
    desktopManaged: true,
    elevated: false,
  };
  assert(matchesReady(ready, 12));
  for (const bad of [
    { processId: 3 },
    { elevated: true },
    { desktopManaged: false },
    { protocolVersion: 6 },
  ])
    assert(!matchesReady({ ...ready, ...bad }, 12));
  assert.deepEqual(
    [
      ...listenerPids(
        'TCP  127.0.0.1:56873 0.0.0.0:0 LISTENING 12\nTCP 127.0.0.1:56873 127.0.0.1:65500 ESTABLISHED 13',
      ),
    ],
    [12],
  );
});
test('requires both DSH authentication and a direct loopback request', () => {
  const req = {
    headers: { host: '127.0.0.1:1234', 'sec-fetch-site': 'same-origin' },
    socket: { remoteAddress: '::ffff:127.0.0.1', localAddress: '::1' },
  };
  const ok = { requestRejection: () => undefined };
  assert(permitted(req, ok));
  assert(!permitted(req, { requestRejection: () => 401 }));
  assert(!permitted(req, {}));
  const current = { admit() {}, ...ok };
  const peer = {
    principal: { kind: 'owner' },
    signal: new AbortController().signal,
  };
  assert(permitted(req, current, peer));
  assert(!permitted(req, current));
  assert(!permitted(req, current, { principal: peer.principal }));
  assert(!permitted(req, current, { ...peer, signal: AbortSignal.abort() }));
  assert(!permitted(req, current, { ...peer, principal: { kind: 'guest' } }));
  assert(
    !permitted(
      { ...req, socket: { ...req.socket, localAddress: '192.0.2.10' } },
      current,
      peer,
    ),
  );
  assert(
    !permitted(
      { ...req, socket: { ...req.socket, remoteAddress: '192.0.2.10' } },
      ok,
    ),
  );
  for (const headers of [
    { host: 'remote.example' },
    { 'sec-fetch-site': 'cross-site' },
    { 'x-forwarded-for': '' },
    { forwarded: 'for=localhost' },
  ]) {
    const bad = { ...req, headers: { ...req.headers, ...headers } };
    assert(!permitted(bad, ok));
    assert(!permitted(bad, current, peer));
  }
});
test('DSH routes require a live owner for panel assets and control, without re-admission', async (t) => {
  const routes = new Map();
  const lifetime = new AbortController();
  const owner = { principal: { kind: 'owner' }, signal: lifetime.signal };
  const admit = t.mock.fn();
  t.mock.method(PanelController.prototype, 'activate', async () => {});
  const request = t.mock.method(
    PanelController.prototype,
    'request',
    async (body, signal) => {
      assert.equal(signal.aborted, false);
      if (body) lifetime.abort();
      return { aborted: signal.aborted };
    },
  );
  apply({
    profileContext: { dir: tmpdir() },
    effect: (run) => run(),
    connection: { admit },
    webServer: { register: (route) => routes.set(route.path, route) },
  });
  assert.equal(routes.size, 5);
  let peer;
  const server = createServer((req, res) =>
    routes.get(req.url).handler(req, res, peer),
  );
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => server.close());
  const url = `http://127.0.0.1:${server.address().port}`;
  for (const route of routes.values()) {
    assert.equal(route.auth, 'required');
    for (peer of [
      undefined,
      { ...owner, principal: { kind: 'guest' } },
      { ...owner, signal: AbortSignal.abort() },
    ]) {
      const response = await fetch(url + route.path, {
        headers: { 'x-peer': 'owner' },
      });
      assert.equal(response.status, 403, route.path);
    }
    peer = owner;
    const response = await fetch(url + route.path);
    assert.equal(response.status, 200, route.path);
    await response.arrayBuffer();
  }
  const response = await fetch(url + '/convenient-window/control', {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      'x-convenient-window': 'panel',
    },
    body: '{}',
  });
  assert.deepEqual(await response.json(), { aborted: true });
  assert.equal(request.mock.callCount(), 2);
  assert.equal(admit.mock.callCount(), 0);
});
test('loopback route rejects malformed requests, limits bodies and only exposes operator state', async (t) => {
  const { c } = await fixture(t);
  const server = createServer(
    handler(c, { requestRejection: () => undefined }),
  );
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => server.close());
  const url = `http://127.0.0.1:${server.address().port}/convenient-window/control`,
    hdr = {
      'content-type': 'application/json',
      'x-convenient-window': 'panel',
    };
  const get = await fetch(url);
  const v = await get.json();
  assert.equal(get.headers.get('cache-control'), 'no-store');
  assert(!Object.keys(v).some((k) => /token|path|pid/i.test(k)));
  for (const [method, body, headers, status] of [
    ['DELETE', undefined, {}, 405],
    ['POST', '{}', {}, 415],
    ['POST', 'null', hdr, 400],
    ['POST', '[', hdr, 400],
    ['POST', ' '.repeat(1024 * 1024 + 1), hdr, 413],
    ['POST', '{"action":"save"}', hdr, 409],
  ])
    assert.equal((await fetch(url, { method, body, headers })).status, status);
});
test('a damaged settings file is quarantined instead of locking the panel', async (t) => {
  const { dir, c, cmd } = await fixture(t);
  await cmd('save', {
    settings: { ...(await c.request(null)).settings, enabled: true },
  });
  await writeFile(join(dir, 'panel-settings.json'), 'not json');
  // The panel still answers and reports the default power state.
  const s = await c.request(null);
  assert.equal(s.settings.enabled, false);
  // Repeated reads must not duplicate the same damaged bytes or leave them active.
  await c.request(null);
  await c.request(null);
  const files = await readdir(dir);
  const backups = files.filter((f) =>
    f.startsWith('panel-settings.json.corrupt-'),
  );
  assert.equal(backups.length, 1, files.join(','));
  assert.equal(await readFile(join(dir, backups[0]), 'utf8'), 'not json');
  await assert.rejects(readFile(join(dir, 'panel-settings.json')), {
    code: 'ENOENT',
  });
  // And a new save restores a valid file.
  await cmd('save', { settings: { ...s.settings, enabled: true } });
  const panel = JSON.parse(
    await readFile(join(dir, 'panel-settings.json'), 'utf8'),
  );
  assert.equal(panel.format, 2);
  assert.equal(panel.rev, 1);
});
test('damaged view files are moved once and distinct damage preserves unique backups', async (t) => {
  const { dir, c } = await fixture(t);
  t.mock.method(Date, 'now', () => 1700000000000);
  const path = join(dir, 'panel-view.json');
  await writeFile(path, 'broken view');
  for (let i = 0; i < 3; i++) assert.deepEqual((await c.request(null)).view, {});
  let backups = (await readdir(dir)).filter((f) =>
    f.startsWith('panel-view.json.corrupt-'),
  );
  assert.equal(backups.length, 1);
  await assert.rejects(readFile(path), { code: 'ENOENT' });
  await writeFile(path, 'another broken view');
  await c.request(null);
  backups = (await readdir(dir)).filter((f) =>
    f.startsWith('panel-view.json.corrupt-'),
  );
  assert.equal(backups.length, 2);
  assert.deepEqual(
    (
      await Promise.all(backups.map((f) => readFile(join(dir, f), 'utf8')))
    ).sort(),
    ['another broken view', 'broken view'],
  );
});
test('quarantine ignores a missing source but surfaces other rename errors', async (t) => {
  const { dir, c } = await fixture(t);
  await c.quarantine('missing.json');
  await writeFile(join(dir, 'panel-settings.json'), 'damaged');
  // Renaming a directory into itself fails on Windows and Unix (ENOENT differs).
  await assert.rejects(c.quarantine('.'), /settings-unreadable/);
  assert.equal(
    await readFile(join(dir, 'panel-settings.json'), 'utf8'),
    'damaged',
  );
});
test('the host re-reads the settings revision instead of trusting a cached one', async (t) => {
  const { dir, c } = await fixture(t);
  const first = await c.request(null);
  // Another tab writes a newer revision behind this panel's back.
  await writeFile(
    join(dir, 'panel-settings.json'),
    JSON.stringify({ format: 2, rev: 5, settings: first.settings }),
  );
  await assert.rejects(
    c.request({
      session: first.session,
      rev: 0,
      action: 'save',
      settings: first.settings,
    }),
    /stale/,
  );
});
test('already aborted requests do not load state or invoke native operations', async (t) => {
  const { dir, c, helper } = await fixture(t);
  const before = await c.request(null);
  let nativeCalls = 0;
  helper.native = {
    call: async () => {
      nativeCalls++;
      return true;
    },
  };
  const controller = new AbortController();
  controller.abort();
  await assert.rejects(
    c.request(
      { session: before.session, action: 'native', op: 'set-login', data: true },
      controller.signal,
    ),
    /cancelled/,
  );
  await writeFile(join(dir, 'panel-view.json'), 'damaged but unobserved');
  await assert.rejects(c.request(null, controller.signal), /cancelled/);
  assert.equal(
    await readFile(join(dir, 'panel-view.json'), 'utf8'),
    'damaged but unobserved',
  );
  assert.equal(nativeCalls, 0);
});
test('a queued request aborted while waiting does not invoke native operations', async (t) => {
  const { c, helper } = await fixture(t);
  const before = await c.request(null);
  const settings = structuredClone(before.settings);
  settings.mouseGestures.gestures[0].action = {
    kind: 'open-command',
    value: 'not run',
  };
  let confirm;
  let entered;
  const confirmation = new Promise((resolve) => {
    confirm = resolve;
  });
  const prompt = new Promise((resolve) => {
    entered = resolve;
  });
  let nativeCalls = 0;
  helper.native = {
    call: async (op) => {
      if (op === 'confirm-commands') {
        entered();
        return confirmation;
      }
      nativeCalls++;
      return true;
    },
  };
  const saving = c.request({
    session: before.session,
    rev: before.rev,
    action: 'save',
    settings,
  });
  await prompt;
  const controller = new AbortController();
  const queued = assert.rejects(
    c.request(
      { session: before.session, action: 'native', op: 'set-login', data: true },
      controller.signal,
    ),
    /cancelled/,
  );
  controller.abort();
  confirm(true);
  await saving;
  await queued;
  assert.equal(nativeCalls, 0);
});
test('a late native confirmation cannot commit an aborted save', async (t) => {
  const { dir, c, helper } = await fixture(t);
  const before = await c.request(null);
  const settings = structuredClone(before.settings);
  settings.mouseGestures.gestures[0].action = {
    kind: 'open-command',
    value: 'not run',
  };
  let confirm;
  let entered;
  const confirmation = new Promise((resolve) => {
    confirm = resolve;
  });
  const prompt = new Promise((resolve) => {
    entered = resolve;
  });
  helper.native = {
    call: async (op, data) => {
      assert.equal(op, 'confirm-commands');
      assert.deepEqual(data, ['not run']);
      entered();
      return confirmation;
    },
  };
  const controller = new AbortController();
  const saving = assert.rejects(
    c.request(
      { session: before.session, rev: before.rev, action: 'save', settings },
      controller.signal,
    ),
    /cancelled/,
  );
  await prompt;
  controller.abort();
  confirm(true);
  await saving;
  assert.deepEqual(await c.request(null), before);
  await assert.rejects(readFile(join(dir, 'panel-settings.json')), {
    code: 'ENOENT',
  });
});
test('same-controller concurrent saves compare revisions at their serialized commit', async (t) => {
  const { dir, c } = await fixture(t);
  const before = await c.request(null);
  const save = (enabled) =>
    c.request({
      session: before.session,
      rev: before.rev,
      action: 'save',
      settings: { ...before.settings, enabled },
    });
  const results = await Promise.allSettled([save(true), save(false)]);
  assert.deepEqual(results[0], { status: 'fulfilled', value: { rev: 1 } });
  assert.equal(results[1].status, 'rejected');
  assert.match(results[1].reason.message, /stale/);
  const saved = JSON.parse(
    await readFile(join(dir, 'panel-settings.json'), 'utf8'),
  );
  assert.equal(saved.rev, 1);
  assert.equal(saved.settings.enabled, true);
});
test('dispose invalidates an in-flight save before it commits', async (t) => {
  const { dir, c, helper } = await fixture(t);
  const before = await c.request(null);
  const settings = { ...before.settings, enabled: true };
  let entered;
  const enteredPromise = new Promise((resolve) => {
    entered = resolve;
  });
  let release;
  const releasePromise = new Promise((resolve) => {
    release = resolve;
  });
  const readState = c.readState.bind(c);
  c.readState = async () => {
    const state = await readState();
    entered();
    await releasePromise;
    return state;
  };
  const saving = c.request({
    session: before.session,
    rev: before.rev,
    action: 'save',
    settings,
  });
  await enteredPromise;
  const disposing = c.dispose();
  release();
  await assert.rejects(saving, /unloaded/);
  await disposing;
  assert.equal(helper.running, false);
  await assert.rejects(readFile(join(dir, 'panel-settings.json')), {
    code: 'ENOENT',
  });
});

test('controllers sharing a profile serialize saves and reject the losing revision', async (t) => {
  const { dir, c } = await fixture(t);
  const second = new PanelController(dir, {
    running: false,
    start() {},
    stop() {},
    apply() {},
    ws: { send() {} },
  });
  const first = await c.request(null);
  const other = await second.request(null);
  const a = { ...first.settings, enabled: true };
  const b = { ...other.settings, enabled: false };
  const results = await Promise.allSettled([
    c.request({
      session: first.session,
      rev: first.rev,
      action: 'save',
      settings: a,
    }),
    second.request({
      session: other.session,
      rev: other.rev,
      action: 'save',
      settings: b,
    }),
  ]);
  assert.equal(results.filter((r) => r.status === 'fulfilled').length, 1);
  assert.equal(results.filter((r) => r.status === 'rejected').length, 1);
  assert.match(
    results.find((r) => r.status === 'rejected').reason.message,
    /stale/,
  );
  const stored = JSON.parse(
    await readFile(join(dir, 'panel-settings.json'), 'utf8'),
  );
  assert.equal(stored.rev, 1);
});

test('a profile save rechecks the disk revision after command confirmation', async (t) => {
  const { dir, c, helper } = await fixture(t);
  const before = await c.request(null);
  const settings = structuredClone(before.settings);
  settings.mouseGestures.gestures[0].action = {
    kind: 'open-command',
    value: 'not run',
  };
  let entered;
  const enteredPromise = new Promise((resolve) => {
    entered = resolve;
  });
  let release;
  const releasePromise = new Promise((resolve) => {
    release = resolve;
  });
  helper.native = {
    call: async (op, commands) => {
      assert.equal(op, 'confirm-commands');
      assert.deepEqual(commands, ['not run']);
      entered();
      await releasePromise;
      return true;
    },
  };
  const saving = c.request({
    session: before.session,
    rev: before.rev,
    action: 'save',
    settings,
  });
  await enteredPromise;
  const external = { ...before.settings, hoverDelayMs: 999 };
  await writeFile(
    join(dir, 'panel-settings.json'),
    JSON.stringify({ format: 2, rev: 8, settings: external }),
  );
  release();
  await assert.rejects(saving, /stale/);
  const stored = JSON.parse(
    await readFile(join(dir, 'panel-settings.json'), 'utf8'),
  );
  assert.equal(stored.rev, 8);
  assert.equal(stored.settings.hoverDelayMs, 999);
});

test('corrupt recovery stops a running helper and exposes stop failures', async (t) => {
  const { dir, c, cmd, helper } = await fixture(t);
  await cmd('save', {
    settings: { ...(await c.request(null)).settings, enabled: true },
  });
  await cmd('start');
  helper.stop = async () => {
    helper.stops++;
    throw Error('stop-failed');
  };
  await writeFile(join(dir, 'panel-settings.json'), 'not json');
  const snapshot = await c.request(null);
  assert.equal(snapshot.settings.enabled, false);
  const diagnostics = await c.request({
    session: snapshot.session,
    action: 'diagnostics',
  });
  assert.equal(diagnostics.lastError, 'stop-failed');
  assert.equal(helper.stops, 1);
});

test('corrupt recovery stops a running helper even when quarantine fails', async (t) => {
  for (const [code, stopFails] of [['EPERM', false], ['EACCES', true]]) {
    await t.test(code, async (t) => {
      const { dir, c, cmd, helper } = await fixture(t);
      await cmd('save', {
        settings: { ...(await c.request(null)).settings, enabled: true },
      });
      await cmd('start');
      const quarantineError = Object.assign(Error('settings-unreadable'), { code });
      t.mock.method(c, 'quarantine', async (file) => {
        assert.equal(file, 'panel-settings.json');
        throw quarantineError;
      });
      if (stopFails) {
        helper.stop = async () => {
          helper.stops++;
          throw Error('stop-failed');
        };
      }
      await writeFile(join(dir, 'panel-settings.json'), 'not json');
      await assert.rejects(c.request(null), (error) => error === quarantineError);
      assert.equal(helper.stops, 1);
      assert.equal(helper.running, stopFails);
      assert.equal(helper.fault, stopFails ? 'stop-failed' : 'settings-unreadable');
      assert.equal(await readFile(join(dir, 'panel-settings.json'), 'utf8'), 'not json');
      assert.equal((await readdir(dir)).some((file) => file.includes('.corrupt-')), false);
    });
  }
});

test('corrupt legacy JSON is quarantined while ordinary I/O errors remain visible', async (t) => {
  const { dir, c } = await fixture(t);
  await writeFile(join(dir, 'settings.json'), 'not json');
  const snapshot = await c.request(null);
  assert.equal(snapshot.settings.enabled, false);
  const files = await readdir(dir);
  const backups = files.filter((f) => f.startsWith('settings.json.corrupt-'));
  assert.equal(backups.length, 1);
  assert.equal(await readFile(join(dir, backups[0]), 'utf8'), 'not json');

  await mkdir(join(dir, 'settings.json'));
  await assert.rejects(c.request(null), /unreadable/);
  assert.equal(
    (await readdir(dir)).filter((f) => f.startsWith('settings.json.corrupt-')).length,
    1,
  );
});

test('native requests are validated before they reach the native host', () => {
  assert(validNativePayload('startup', { action: 'list' }));
  assert(
    validNativePayload('startup', {
      action: 'add',
      executablePath: 'C:\\a.exe',
      name: 'a',
    }),
  );
  assert(
    validNativePayload('startup', {
      action: 'setEnabled',
      id: 'x',
      revision: 'r1',
      enabled: true,
    }),
  );
  assert(validNativePayload('set-login', true));
  assert(validNativePayload('language', 'en-US'));
  for (const [op, data] of [
    ['startup', { action: 'remove' }],
    ['startup', { action: 'add', executablePath: '', name: 'a' }],
    ['startup', { action: 'setEnabled', id: 'x', revision: 'r1' }],
    ['set-login', 'yes'],
    ['language', 'fr-FR'],
    ['pick', { path: 'C:\\a.exe' }],
    ['unknown-op', null],
  ])
    assert.equal(
      validNativePayload(op, data),
      false,
      op + ' ' + JSON.stringify(data),
    );
});
test('resolvePanelLanguage preserves explicit preferences and falls back to system locale', () => {
  assert.equal(
    resolvePanelLanguage({ 'convenient-window-language': 'en-US' }),
    'en-US',
  );
  assert.equal(
    resolvePanelLanguage({ 'convenient-window-language': 'zh-CN' }),
    'zh-CN',
  );
  const expected = /^zh/i.test(
    Intl.DateTimeFormat().resolvedOptions().locale || '',
  )
    ? 'zh-CN'
    : 'en-US';
  assert.equal(resolvePanelLanguage({}), expected);
});
test('package and native asset versions agree without install hooks', () => {
  assert.equal(assets.platform, 'win32-x64');
  assert.equal(metadata.productVersion, assets.version);
  assert.equal(metadata.dependencies, undefined);
  for (const k of ['preinstall', 'install', 'postinstall', 'prepare'])
    assert.equal(metadata.scripts[k], undefined);
  assert.equal(metadata.name, 'dsh-convenient-window');
  assert.equal(metadata.version, '0.3.9');
});
test('limits installation to the reviewed DSH prereleases', () => {
  const supported = [
    '0.2.2-rc.1',
    '0.2.2-rc.5',
    '0.3.0-rc.1',
    '0.3.0-rc.2',
    '0.3.0-rc.3',
    '0.3.0-rc.4',
    '0.3.0-rc.5',
    '0.4.0-rc.1',
    '0.4.0-rc.2',
  ];
  assert.deepEqual(
    metadata.engines.dsh.split('||').map((v) => v.trim()),
    supported,
  );
});

test('publishes the same name in the lockfile, Cordis backend and compiled sidebar', async () => {
  const text = (path) => readFile(new URL(path, import.meta.url), 'utf8');
  const lock = JSON.parse(await text('../package-lock.json'));
  assert.equal(lock.name, metadata.name);
  assert.equal(lock.version, metadata.version);
  assert.deepEqual(lock.packages[''].engines, metadata.engines);
  assert.equal(lock.packages[''].name, metadata.name);
  assert.equal(lock.packages[''].version, metadata.version);
  assert.equal(hostName, metadata.name);
  const patch = await text('../cordis.patch.yml');
  assert.deepEqual(
    [...patch.matchAll(/^\s+name: (.+?)\s*$/gm)].map((m) => m[1]),
    [metadata.name],
  );

  let client;
  const loader = {
    load({ id, factory }) {
      assert.equal(id, metadata.name);
      client = factory((module) => {
        assert.equal(module, 'react');
        return {};
      });
    },
  };
  runInNewContext(await text('../lib/client.js'), {
    window: { __ModuleLoader__: loader },
  });
  assert.equal(client.name, metadata.name);
  const labels = [];
  client.apply({
    effect: (fn) => fn(),
    locale: { register() {}, bind: () => () => 'zh-CN' },
    slots: {
      inject: (_, register) => register(),
      register(slot) {
        if (slot.name === 'sidebar.panellist') labels.push(slot.label());
      },
    },
  });
  assert.deepEqual(labels, [metadata.name]);
});

test('refuses missing, unexpected, or corrupt native assets before launch', async (t) => {
  const { verifyPayload } = await import('../host/assets.js');
  const dir = await mkdtemp(
    join(process.env.CW_TEST_TMP || tmpdir(), 'cw-asset-check-'),
  );
  t.after(() => rm(dir, { recursive: true, force: true }));
  await assert.rejects(verifyPayload(dir), /payload-invalid/);
  for (const f of assets.files)
    await writeFile(join(dir, f.name), 'not a release file');
  await assert.rejects(verifyPayload(dir), /payload-invalid/);
  await writeFile(join(dir, 'unexpected.dll'), 'extra');
  await assert.rejects(verifyPayload(dir), /payload-invalid/);
});

test('background restore honors saved power and scopes administrator requests to the registered login profile', async (t) => {
  const { c, helper, cmd, dir } = await fixture(t);
  let reg = { enabled: true, admin: true };
  const switches = [];
  helper.native = {
    lang: 'zh-CN',
    call: async (op) => {
      assert.equal(op, 'login');
      return reg;
    },
  };
  helper.elevation = async (enabled) => {
    switches.push(enabled);
    return { elevated: enabled };
  };
  await c.activate(dir, '1');
  assert.equal(helper.running, false);
  const settings = { ...(await c.request(null)).settings, enabled: true };
  await cmd('save', { settings });
  await c.activate(dir + '-other', '1');
  assert(helper.running);
  assert.deepEqual(switches, []);
  await cmd('stop');
  reg = { enabled: false, admin: true };
  await c.activate(dir, '1');
  assert.deepEqual(switches, []);
  await cmd('stop');
  reg = { enabled: true, admin: true };
  await c.activate(dir, '1');
  assert.deepEqual(switches, [true]);
});
test('missing or changed native service fails verification independently of the helper', async (t) => {
  const { verifyNative } = await import('../host/native-service.js');
  const { dir } = await fixture(t);
  await assert.rejects(verifyNative(dir), /payload-invalid/);
  await writeFile(join(dir, 'cw-dsh-native.exe'), 'bad');
  await writeFile(
    join(dir, 'native-identity.json'),
    JSON.stringify({
      name: 'cw-dsh-native.exe',
      bytes: 3,
      sha256: '0'.repeat(64),
    }),
  );
  await assert.rejects(verifyNative(dir), /payload-invalid/);
});
