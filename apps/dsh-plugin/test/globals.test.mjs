import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { runInNewContext } from 'node:vm';
import { transformSync } from 'esbuild';

// Execute the production modules; only browser, network and clock boundaries are stubbed.
const globalsCode = transformSync(
  await readFile(new URL('../src/globals.js', import.meta.url), 'utf8'),
  { format: 'cjs', loader: 'js' },
).code;
const panelCode = transformSync(
  await readFile(new URL('../src/panel.ts', import.meta.url), 'utf8'),
  { format: 'cjs', loader: 'ts' },
).code;
const LANGUAGE = 'convenient-window-language';
const THEME = 'convenient-window-theme';
const drain = () => new Promise((resolve) => setImmediate(resolve));
const response = (value, ok = true) => ({
  ok,
  json: async () => structuredClone(value),
});
function deferred() {
  let resolve;
  const promise = new Promise((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
function clock() {
  let now = 0,
    nextId = 0;
  const timers = new Map();
  return {
    setTimeout(fn, delay) {
      const id = ++nextId;
      timers.set(id, { fn, at: now + delay });
      return id;
    },
    clearTimeout(id) {
      timers.delete(id);
    },
    async advance(ms) {
      const end = now + ms;
      while (true) {
        const due = [...timers]
          .filter(([, timer]) => timer.at <= end)
          .sort((a, b) => a[1].at - b[1].at)[0];
        if (!due) break;
        now = due[1].at;
        timers.delete(due[0]);
        due[1].fn();
        await drain();
      }
      now = end;
      await drain();
    },
  };
}
function fixture({ view = {}, search = '', language = 'en-US', dispatch } = {}) {
  const timer = clock();
  const host = {
    session: 'fixture-session',
    rev: 'r1',
    settings: {},
    view: { ...view },
  };
  const requests = [];
  const message = { textContent: '' };
  const context = {
    module: { exports: {} },
    queueMicrotask,
    AbortController,
    EventTarget,
    Event,
    MessageEvent,
    URLSearchParams,
    navigator: { language },
    location: { search },
    window: { addEventListener() {} },
    document: {
      querySelector: (selector) => (selector === '#panel-message' ? message : {}),
      documentElement: { dataset: {} },
    },
    setTimeout: timer.setTimeout,
    clearTimeout: timer.clearTimeout,
    async fetch(url, options) {
      const data = options.body ? JSON.parse(options.body) : null;
      const request = { url, data, signal: options.signal };
      requests.push(request);
      if (options.signal.aborted) throw new DOMException('Aborted', 'AbortError');
      const result =
        dispatch?.(request, host) ??
        (() => {
          if (!data) return response(host);
          if (data.action === 'view') {
            // Same strict CAS contract as PanelController.request.
            if ((host.view[data.key] ?? null) !== data.previous)
              return response({ error: 'stale' }, false);
            host.view[data.key] = data.value;
          }
          return response({ rev: 'r2' });
        })();
      return new Promise((resolve, reject) => {
        const abort = () => reject(new DOMException('Aborted', 'AbortError'));
        options.signal.addEventListener('abort', abort, { once: true });
        Promise.resolve(result)
          .then(resolve, reject)
          .finally(() => options.signal.removeEventListener('abort', abort));
      });
    },
  };
  runInNewContext(globalsCode, context, { filename: 'globals.js' });
  return { api: context.module.exports, timer, host, requests, message, context };
}
async function bootPanel(f) {
  let bridge;
  const module = { exports: {} };
  runInNewContext(
    panelCode,
    {
      ...f.context,
      module,
      require(name) {
        if (name === './globals.js') return f.api;
        if (name === 'svelte') return { mount() {} };
        if (name.endsWith('host-bridge'))
          return {
            configureHostBridge(value) {
              bridge = value;
            },
          };
        if (name.endsWith('.svelte')) return { default: {} };
        if (name.endsWith('.css')) return {};
        throw Error(`Unexpected panel import: ${name}`);
      },
    },
    { filename: 'panel.ts' },
  );
  await drain();
  assert.ok(bridge, 'the actual panel boot must configure its host bridge');
  return bridge;
}

test('login flags share one snapshot without reusing a pending read on refocus', async () => {
  const first = deferred();
  let reads = 0;
  const f = fixture({
    dispatch({ data }) {
      if (data?.op === 'login')
        return ++reads === 1 ? first.promise : response({ enabled: false, admin: true });
    },
  });
  const bridge = await bootPanel(f);
  const initial = Promise.all([bridge.getStartup(), bridge.getAdminStartup()]);
  assert.equal(reads, 1);
  await Promise.resolve();
  const next = await Promise.all([bridge.getAdminStartup(), bridge.getStartup()]);
  assert.equal(reads, 2);
  assert.deepEqual(next.map(v => v.enabled), [true, false]);
  first.resolve(response({ enabled: true, admin: false }));
  assert.deepEqual((await initial).map(v => v.enabled), [true, false]);
});

test('login writes split snapshots and failed reads can be retried', async () => {
  const ops = [];
  let enabled = false;
  const f = fixture({
    dispatch({ data }) {
      if (data?.action !== 'native') return;
      ops.push(data.op);
      if (ops.length === 1) return response({ error: 'unavailable' }, false);
      if (data.op === 'set-login') enabled = data.data;
      return response({ enabled, admin: false });
    },
  });
  const bridge = await bootPanel(f);
  const failed = await Promise.all([bridge.getAdminStartup(), bridge.getStartup()]);
  assert.ok(failed.every(v => v.enabled === null && v.error));
  const calls = await Promise.all([
    bridge.getStartup(), bridge.setStartup(true), bridge.getStartup(),
    bridge.getAdminStartup(), bridge.setStartup(false), bridge.getStartup(),
  ]);
  assert.deepEqual(calls.map(v => v.enabled), [false, true, true, false, false, false]);
  assert.deepEqual(ops, ['login', 'login', 'set-login', 'login', 'set-login', 'login']);
});

test('fresh view follows system default language without auto-persisting a preference', async (t) => {
  for (const [language, expectZh, expectCancel] of [
    ['zh-CN', true, '已取消，保留原设置。'],
    ['zh-TW', true, '已取消，保留原设置。'],
    ['en-US', false, 'Cancelled. Your settings were kept.'],
    ['ja-JP', false, 'Cancelled. Your settings were kept.'],
  ])
    await t.test(language, async () => {
      const f = fixture({ language, search: '?lang=en-US' });
      await f.api.init();
      assert.equal(f.api.localStorage.getItem(LANGUAGE), null);
      assert.equal(f.api.zh(), expectZh);
      assert.equal(f.api.describe('cancelled'), expectCancel);
      assert.equal(
        f.requests.filter((r) => r.data).length,
        0,
        'system fallback must not write host preferences',
      );
      assert.equal(f.host.view[LANGUAGE], undefined);
    });
});

test('first explicit language switch CASes cleanly from null and is persisted', async () => {
  const f = fixture({ language: 'zh-CN', search: '?lang=en-US' });
  await f.api.init();
  assert.equal(f.api.localStorage.getItem(LANGUAGE), null);
  assert.equal(f.api.zh(), true);
  f.api.localStorage.setItem(LANGUAGE, 'en-US');
  await drain();
  assert.equal(
    f.requests.find((r) => r.data?.action === 'view').data.previous,
    null,
  );
  assert.equal(f.host.view[LANGUAGE], 'en-US');
  assert.equal(f.api.localStorage.getItem(LANGUAGE), 'en-US');
  assert.equal(f.api.zh(), false);
  assert.equal(f.requests.filter((r) => r.data?.action === 'view').length, 1);
});

test('a persisted English choice overrides Chinese system language and URL hint', async () => {
  const f = fixture({
    view: { [LANGUAGE]: 'en-US' },
    language: 'zh-CN',
    search: '?lang=zh-CN',
  });
  await f.api.init();
  assert.equal(f.api.localStorage.getItem(LANGUAGE), 'en-US');
  assert.equal(f.api.zh(), false);
  assert.equal(f.requests.filter((r) => r.data).length, 0);
  assert.equal(f.host.view[LANGUAGE], 'en-US');
});

test('a persisted Chinese choice overrides English system language and remains the CAS baseline', async () => {
  const f = fixture({
    view: { [LANGUAGE]: 'zh-CN' },
    language: 'en-US',
    search: '?lang=en-US',
  });
  await f.api.init();
  assert.equal(f.api.localStorage.getItem(LANGUAGE), 'zh-CN');
  assert.equal(f.api.zh(), true);
  assert.equal(f.requests.filter((r) => r.data).length, 0);
  assert.equal(f.host.view[LANGUAGE], 'zh-CN');
  f.api.localStorage.setItem(LANGUAGE, 'en-US');
  await drain();
  assert.equal(
    f.requests.find((r) => r.data?.action === 'view').data.previous,
    'zh-CN',
  );
  assert.equal(f.host.view[LANGUAGE], 'en-US');
});

test('errors before initialization follow system language', async (t) => {
  const zhFixture = fixture({ language: 'zh-CN', search: '?lang=en-US' });
  assert.equal(zhFixture.api.zh(), true);
  assert.equal(
    zhFixture.api.describe('stale'),
    '设置已在其他页签改变，请重新打开便捷窗口。',
  );
  const enFixture = fixture({ language: 'en-US', search: '?lang=zh-CN' });
  assert.equal(enFixture.api.zh(), false);
  assert.equal(
    enFixture.api.describe('stale'),
    'Settings changed in another panel. Reopen Convenient Window.',
  );
  for (const [name, result, message] of [
    [
      'host error',
      response({ error: 'cancelled' }, false),
      'Cancelled. Your settings were kept.',
    ],
    [
      'invalid response',
      {
        ok: true,
        json: async () => {
          throw Error('invalid JSON');
        },
      },
      'The host returned an invalid response.',
    ],
  ])
    await t.test(name, async () => {
      const failed = fixture({ language: 'en-US', dispatch: () => result });
      await assert.rejects(failed.api.init(), { message });
      assert.equal(failed.requests.filter((r) => r.data).length, 0);
    });
});

test('queued view write recovers with refreshed committed state after its predecessor fails', async () => {
  const first = deferred();
  let writes = 0;
  const f = fixture({
    view: { [THEME]: 'system' },
    dispatch(request, host) {
      if (request.data?.action === 'view' && ++writes === 1)
        return first.promise.then(() => {
          host.view[THEME] = 'external';
          return response({ error: 'stale' }, false);
        });
    },
  });
  await f.api.init();
  f.api.localStorage.setItem(THEME, 'light');
  await drain();
  f.api.localStorage.setItem(THEME, 'dark');
  assert.equal(f.api.localStorage.getItem(THEME), 'dark');
  first.resolve();
  await drain();
  const writesSent = f.requests.filter((r) => r.data?.action === 'view');
  assert.equal(writesSent.length, 2);
  assert.equal(writesSent[1].data.previous, 'external');
  assert.equal(f.host.view[THEME], 'dark');
  assert.equal(f.api.localStorage.getItem(THEME), 'dark');
  assert.equal(f.requests.filter((r) => !r.data).length, 2);
});

test('two failed queued view writes roll back to persisted state, never the failed optimistic value', async () => {
  const first = deferred();
  let writes = 0;
  const f = fixture({
    view: { [THEME]: 'system' },
    dispatch(request) {
      if (request.data?.action === 'view') {
        writes++;
        return writes === 1
          ? first.promise.then(() => response({ error: 'stale' }, false))
          : response({ error: 'stale' }, false);
      }
    },
  });
  await f.api.init();
  f.api.localStorage.setItem(THEME, 'light');
  await drain();
  f.api.localStorage.setItem(THEME, 'dark');
  first.resolve();
  await drain();
  assert.equal(writes, 2);
  assert.equal(f.api.localStorage.getItem(THEME), 'system');
  assert.equal(f.host.view[THEME], 'system');
});

test('an older failure cannot roll back a newer queued request with the same value', async () => {
  const first = deferred(),
    second = deferred();
  let writes = 0;
  const f = fixture({
    view: { [THEME]: 'system' },
    dispatch(request, host) {
      if (request.data?.action !== 'view') return;
      writes++;
      if (writes === 1)
        return first.promise.then(() => response({ error: 'stale' }, false));
      if (writes === 2)
        return second.promise.then(() => {
          host.view[THEME] = request.data.value;
          return response({});
        });
    },
  });
  await f.api.init();
  f.api.localStorage.setItem(THEME, 'light');
  await drain();
  f.api.localStorage.setItem(THEME, 'dark');
  f.api.localStorage.setItem(THEME, 'light');
  first.resolve();
  await drain();
  assert.equal(f.api.localStorage.getItem(THEME), 'light');
  second.resolve();
  await drain();
  assert.equal(f.host.view[THEME], 'light');
  assert.equal(
    f.requests.filter((r) => r.data?.action === 'view')[2].data.previous,
    'dark',
  );
});

test('failed recovery GET retains the last confirmed CAS baseline for the next queued write', async () => {
  const first = deferred();
  let writes = 0,
    gets = 0;
  const f = fixture({
    view: { [THEME]: 'system' },
    dispatch(request) {
      if (!request.data && ++gets > 1)
        return response({ error: 'offline' }, false);
      if (request.data?.action === 'view' && ++writes === 1)
        return first.promise.then(() => response({ error: 'stale' }, false));
    },
  });
  await f.api.init();
  f.api.localStorage.setItem(THEME, 'light');
  await drain();
  f.api.localStorage.setItem(THEME, 'dark');
  first.resolve();
  await drain();
  const writesSent = f.requests.filter((r) => r.data?.action === 'view');
  assert.equal(writesSent[1].data.previous, 'system');
  assert.equal(f.host.view[THEME], 'dark');
});

test('a pre-aborted caller cancels immediately instead of waiting for the request deadline', async () => {
  const f = fixture();
  await f.api.init();
  const controller = new AbortController();
  controller.abort();
  await assert.rejects(f.api.call(null, controller.signal), {
    name: 'AbortError',
  });
  assert.equal(f.requests.at(-1).signal.aborted, true);
});

test('ordinary host request stays pending until 15s and times out at its deadline', async () => {
  let hang = false;
  const f = fixture({
    view: { [LANGUAGE]: 'en-US' },
    dispatch() {
      if (hang) return new Promise(() => {});
    },
  });
  await f.api.init();
  hang = true;
  let settled = false;
  const pending = f.api.call({ action: 'diagnostics' });
  pending.then(
    () => {
      settled = true;
    },
    () => {
      settled = true;
    },
  );
  const rejected = assert.rejects(pending, /Request timed out/);
  await f.timer.advance(14999);
  assert.equal(settled, false);
  await f.timer.advance(1);
  await rejected;
  assert.equal(f.requests.at(-1).signal.aborted, true);
});

test('save, start and elevation allow modal interaction through 135s', async (t) => {
  for (const [name, invoke] of [
    ['save', (api) => api.save({ enabled: true })],
    ['start', (api) => api.start()],
    ['elevation', (api) => api.elevate(true)],
  ])
    await t.test(name, async () => {
      const f = fixture({
        view: { [LANGUAGE]: 'en-US' },
        dispatch(request) {
          if (request.data) return new Promise(() => {});
        },
      });
      await f.api.init();
      let settled = false;
      const pending = invoke(f.api);
      pending.then(
        () => {
          settled = true;
        },
        () => {
          settled = true;
        },
      );
      const rejected = assert.rejects(pending, /Request timed out/);
      await drain();
      await f.timer.advance(134999);
      assert.equal(
        settled,
        false,
        'interaction must outlive the native 120s modal deadline',
      );
      assert.equal(f.requests.at(-1).signal.aborted, false);
      await f.timer.advance(1);
      await rejected;
    });
});

test('actual panel native interactions use 135s while routine native requests keep 15s', async (t) => {
  for (const [name, invoke, deadline] of [
    ['pick', (host) => host.pickStartupExecutable(), 135000],
    ['startup', (host) => host.startupItems({ action: 'list' }), 135000],
    ['admin-login', (host) => host.setAdminStartup(true), 135000],
    ['set-login', (host) => host.setStartup(true), 135000],
    ['login', (host) => host.getStartup(), 15000],
  ])
    await t.test(name, async () => {
      const f = fixture({
        view: { [LANGUAGE]: 'en-US' },
        dispatch(request) {
          if (request.data?.action === 'native') return new Promise(() => {});
        },
      });
      const bridge = await bootPanel(f);
      let settled = false;
      const pending = invoke(bridge);
      const observed = pending.then(
        (value) => {
          settled = true;
          return value;
        },
        (error) => {
          settled = true;
          return error;
        },
      );
      await f.timer.advance(deadline - 1);
      assert.equal(settled, false);
      assert.equal(f.requests.at(-1).signal.aborted, false);
      await f.timer.advance(1);
      const result = await observed;
      assert.equal(settled, true);
      assert.equal(f.requests.at(-1).signal.aborted, true);
      assert.match(
        String(result.message ?? result.error?.message ?? result.error),
        /Request timed out/,
      );
    });
});
