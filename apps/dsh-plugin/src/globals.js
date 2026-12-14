// Lexically injected into this iframe's build only; never replace DSH globals.
let state;
const prefs = Object.create(null);
let committedView = Object.create(null);
const pendingView = new Map();
// Settings writes and view writes run in independent queues: a slow view write must not
// block a settings save, and a slow save must not block the view stream.
const queues = { save: Promise.resolve(), view: Promise.resolve() };
const sockets = new Set();
const CALL_TIMEOUT_MS = 15000;
export const INTERACTION_TIMEOUT_MS = 135000;
const OBSERVE_TIMEOUT_MS = 12000;
const OBSERVE_RETRY_MS = 1500;
const OBSERVE_MAX_ATTEMPTS = 3;
export const zh = () =>
  (
    prefs['convenient-window-language'] ??
    (typeof navigator === 'undefined' ? '' : navigator.language) ??
    ''
  )
    .toLowerCase()
    .startsWith('zh');
export const text = (cn, en) => (zh() ? cn : en);
const errors = {
  'ordinary-host-required': [
    '请用普通权限打开 DSH，然后在运行中心为助手请求管理员权限。',
    'Open DSH normally. You can elevate its helper in Runtime Center.',
  ],
  stale: [
    '设置已在其他页签改变，请重新打开便捷窗口。',
    'Settings changed in another panel. Reopen Convenient Window.',
  ],
  'helper-in-use': [
    '另一个版本的助手正在运行。请先在那个版本里关闭总开关。',
    'Another helper is running. Turn it off in its own host first.',
  ],
  cancelled: ['已取消，保留原设置。', 'Cancelled. Your settings were kept.'],
  'native-disconnected': [
    '系统服务已退出，请重新打开便捷窗口。',
    'The native service closed. Reopen Convenient Window.',
  ],
  'pick-again': [
    '请重新选择启动程序。',
    'Choose the startup executable again.',
  ],
  'entry-changed': [
    '启动项已变化，请刷新后重试。',
    'The startup item changed. Refresh and try again.',
  ],
  'settings-unreadable': [
    '无法读取设置，原文件未被覆盖。',
    'Settings could not be read. The original files were not overwritten.',
  ],
};
export function describe(code) {
  if (/^admin[A-Z]/.test(code)) return code;
  const parts = errors[code];
  return parts
    ? text(...parts)
    : `${text('便捷窗口', 'Convenient Window')}: ${code}`;
}
// Every host call is bounded: a request that never answers must not park the
// queue forever and leave the panel without any error.
export async function call(
  data,
  signal,
  timeoutMs = ['save', 'start', 'elevation'].includes(data?.action)
    ? INTERACTION_TIMEOUT_MS
    : CALL_TIMEOUT_MS,
) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  const onAbort = () => controller.abort();
  if (signal?.aborted) onAbort();
  else signal?.addEventListener('abort', onAbort, { once: true });
  try {
    const res = await fetch('./control', {
      method: data ? 'POST' : 'GET',
      credentials: 'same-origin',
      keepalive: data?.type === 'shortcut.hotkeys.sync' && data.data?.recording === false,
      cache: 'no-store',
      headers: data
        ? { 'content-type': 'application/json', 'x-convenient-window': 'panel' }
        : {},
      body: data
        ? JSON.stringify({ ...data, session: state.session })
        : undefined,
      signal: controller.signal,
    });
    let v;
    try {
      v = await res.json();
    } catch {
      throw Error(
        text('宿主返回了无效响应', 'The host returned an invalid response.'),
      );
    }
    if (!res.ok) throw Error(describe(v?.error ?? 'host-failed'));
    return v;
  } catch (e) {
    if (controller.signal.aborted && !signal?.aborted)
      throw Error(text('请求超时，请重试', 'Request timed out. Try again.'));
    throw e;
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener('abort', onAbort);
  }
}
// The panel message bar is a transient notice, not a permanent state.
let messageTimer = 0;
export function showMessage(message) {
  const el = document.querySelector('#panel-message');
  if (!el) return;
  el.textContent = message ?? '';
  if (messageTimer) clearTimeout(messageTimer);
  messageTimer = 0;
  if (message)
    messageTimer = setTimeout(() => {
      const box = document.querySelector('#panel-message');
      if (box && box.textContent === message) box.textContent = '';
      messageTimer = 0;
    }, 8000);
}
export function clearMessage() {
  showMessage('');
}
export async function init() {
  state = await call(null);
  committedView = Object.assign(Object.create(null), state.view);
  Object.assign(prefs, committedView);
  // When no language is saved, leave the preference unset so App.svelte resolves the
  // system default (navigator.language) without auto-persisting or polluting the CAS baseline.
  if (typeof window !== 'undefined')
    window.addEventListener('pagehide', () => {
      for (const socket of sockets) socket.close();
    });
  return state;
}
function serial(fn, kind = 'save') {
  const next = queues[kind].then(fn);
  queues[kind] = next.catch(() => {});
  return next;
}
export const save = (settings) =>
  serial(async () => {
    const v = await call({ action: 'save', rev: state.rev, settings });
    state.rev = v.rev;
    clearMessage();
  });
export const start = () =>
  serial(() => call({ action: 'start', rev: state.rev }));
export const elevate = (enabled) =>
  serial(() => call({ action: 'elevation', enabled, rev: state.rev }));
const syncPreferenceKeys=['convenient-window-theme','convenient-window-language'];
function acceptSync(saved){
  state.rev=Number(saved.revision);state.settings=saved.settings;
  for(const k of syncPreferenceKeys){if(saved.preferences[k]==null){delete prefs[k];delete committedView[k];}else{prefs[k]=saved.preferences[k];committedView[k]=saved.preferences[k];}}
  return saved;
}
export const configSyncHost={
  request:request=>call({action:'sync-request',request},undefined,65000),
  async read(){await Promise.all([queues.save,queues.view]);return call({action:'sync-read'});},
  async commit(value,expected){
    await queues.view;
    return serial(async()=>acceptSync(await call({action:'sync-commit',settings:value.settings,preferences:value.preferences,previousPreferences:expected.preferences,expected:expected.revision},undefined,INTERACTION_TIMEOUT_MS)));
  },
  async restore(){await queues.view;return serial(async()=>{const before=await call({action:'sync-read'});return acceptSync(await call({action:'sync-restore',expected:before.revision}));});}
};
// The host view protocol stores key/value pairs and has no delete operation, so the
// removal members of the Storage interface only affect this session.
export const localStorage = {
  getItem: (key) => prefs[key] ?? null,
  setItem(key, value) {
    value = String(value);
    if (value === prefs[key]) return;
    prefs[key] = value;
    const write = Symbol();
    pendingView.set(key, write);
    void serial(async () => {
      // Read the CAS baseline only when this write reaches the front of the queue.
      const previous = committedView[key] ?? null;
      try {
        await call({ action: 'view', key, value, previous });
        committedView[key] = value;
      } catch (e) {
        // A rejected/aborted response may still have persisted. Reconcile before
        // allowing the next queued write to choose its baseline.
        try {
          const current = await call(null);
          committedView = Object.assign(Object.create(null), current.view);
        } catch {
          // Keep the last confirmed baseline if the refresh is also unavailable.
        }
        if (pendingView.get(key) === write) {
          if (committedView[key] == null) delete prefs[key];
          else prefs[key] = committedView[key];
        }
        showMessage(e.message);
      } finally {
        if (pendingView.get(key) === write) pendingView.delete(key);
      }
    }, 'view');
  },
  removeItem(key) {
    delete prefs[key];
  },
  clear() {
    for (const key of Object.keys(prefs)) delete prefs[key];
  },
  key(index) {
    return Object.keys(prefs)[index] ?? null;
  },
  get length() {
    return Object.keys(prefs).length;
  },
};
// Keep the desktop protocol client's request correlation, recoveries and UI events. Its
// socket is backed by an authenticated, finite set of host operations, not a token in JS.
export class WebSocket extends EventTarget {
  static CONNECTING = 0;
  static OPEN = 1;
  static CLOSING = 2;
  static CLOSED = 3;
  readyState = 0;
  recorder = crypto.randomUUID();
  recording = false;
  abort = new AbortController();
  queue = Promise.resolve();
  constructor(url, protocols) {
    super();
    // The desktop client passes the helper URL and an optional token. The DSH host
    // authenticates every request itself, so both are recorded but never used.
    this.url = url ?? null;
    this.protocols = protocols ?? null;
    sockets.add(this);
    void this.poll();
  }
  frame(frame) {
    this.dispatchEvent(
      new MessageEvent('message', { data: JSON.stringify(frame) }),
    );
  }
  async poll(attempt = 0) {
    let cursor = null;
    try {
      while (this.readyState !== 3) {
        const v = await call(
          { action: 'observe', cursor, epoch: this.epoch, wait: true, recorder: this.recording ? this.recorder : undefined },
          this.abort.signal,
          OBSERVE_TIMEOUT_MS,
        );
        if (this.readyState === 3) return;
        this.epoch = v.epoch;
        cursor = v.cursor;
        if (this.readyState === 0) {
          this.readyState = 1;
          this.dispatchEvent(new Event('open'));
        }
        for (const frame of v.frames) this.frame(frame);
        await new Promise((r) => setTimeout(r, 100));
      }
    } catch (e) {
      if (this.readyState === 3) return;
      const message = String(e?.message ?? '');
      // A helper that is not running yet, a busy event stream or a slow host is
      // recoverable: back off and keep this socket instead of rebuilding it every
      // 1.5 seconds and filling the host's waiter slots.
      if (
        attempt < OBSERVE_MAX_ATTEMPTS &&
        /helper-disconnected|stream-busy|stream-expired|timed out|超时/i.test(
          message,
        )
      ) {
        await new Promise((r) =>
          setTimeout(r, OBSERVE_RETRY_MS * (attempt + 1)),
        );
        if (this.readyState !== 3) {
          // Restart the stream from the beginning: a restarted helper has a new
          // epoch and an expired cursor.
          this.epoch = null;
          await this.poll(attempt + 1);
        }
        return;
      }
      // Report the failure the way a browser socket does, then close.
      this.dispatchEvent(new Event('error'));
      this.close();
    }
  }
  send(raw) {
    if (this.readyState !== 1) throw Error('Disconnected');
    const { type, data, id } = JSON.parse(raw);
    const task = this.queue.then(async () => {
      if (this.readyState !== 1) return;
      await queues.save;
      if (type === 'config.update' || type === 'shortcut.hotkeys.sync') await queues.view;
      if (this.readyState !== 1) return;
      const d = type === 'config.update' ? { revision: data.revision } : data;
      if (type === 'shortcut.hotkeys.sync') {
        // The host derives all registrations from the committed layout list.
        this.recording = data.recording === true;
        d.recorder = this.recorder;
        d.recording = this.recording;
      }
      const res = await call(
        {
          action: 'engine',
          epoch: this.epoch,
          type,
          id,
          data: d,
          rev: state.rev,
        },
        this.abort.signal,
      );
      if (type === 'config.update' && this.readyState === 1)
        this.frame({
          id,
          type: 'config.applied',
          data: { requestId: id, revision: res.applied },
        });
      if (type === 'helper.stop') this.close();
    });
    this.queue = task.catch(() => {
      if (this.readyState === 1)
        this.frame({
          id,
          type: 'runtime.error',
          data: { requestId: id, details: 'Operation failed' },
        });
    });
  }
  close() {
    if (this.readyState === 3) return;
    if (this.recording && this.epoch) {
      this.recording = false;
      void call({ action: 'engine', epoch: this.epoch, type: 'shortcut.hotkeys.sync', id: crypto.randomUUID(),
        data: { recorder: this.recorder, recording: false }, rev: state.rev }).catch(() => {});
    }
    this.readyState = 3;
    this.abort.abort();
    sockets.delete(this);
    this.dispatchEvent(new Event('close'));
  }
}
