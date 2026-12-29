// The DSH renderer never receives the engine token or a generic IPC/shell/file API.
import { rename, readFile, stat } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { randomUUID } from 'node:crypto';
import { verifyNative } from './native-service.js';
import { Helper } from './helper.js';
import { assets, metadata, root, verifyPayload } from './assets.js';
import { atomicJSON, readPrefs, runtimeConfig } from './settings.js';
import {
  defaultSettings,
  LIGHT_PALETTE_KEY,
  DARK_PALETTE_KEY,
  PALETTE_IDS,
  normalizeSettings,
  settingsForHelper,
  MAX_SETTINGS_STORAGE_BYTES,
  gestureLabels,
  translator,
  indexLayoutShortcuts,
  toHostAccelerator,
  filterLayoutWindows,
  normalizeLayoutExclusions,
  validatePreferences,
  normalizeSyncSettings,
  pushConfigHistory,
  validateConfigBackup,
  validateConfigHistory,
} from '../lib/model.mjs';
const configBackupFile = 'config-safety-history.json';
async function readConfigBackups(dir) {
  try {
    return validateConfigHistory(await boundedJSON(join(dir, configBackupFile), 3 * 1024 * 1024));
  } catch (error) {
    if (error.code === 'ENOENT') return [];
    throw error;
  }
}
// These are profile-local view preferences, independent of the synced theme mode.
const paletteKeys = new Set([LIGHT_PALETTE_KEY, DARK_PALETTE_KEY]);
const keys = new Set([
  ...paletteKeys,
  'convenient-window-theme',
  'convenient-window-language',
  'convenient-window-navigation',
  'usageEstimateRates',
  'convenient-window-pane-widths',
  'convenient-window-layouts',
  'convenient-window-layout-exclusions',
]);
const allowedEvents = new Set([
  'helper.ready',
  'helper.pong',
  'runtime.status',
  'runtime.error',
  'action.triggered',
  'gesture.recognized',
  'ocr.completed',
  'usage.status',
  'usage.history',
  'taskbar.status',
  'shortcut.recording',
  'shortcut.hotkeys.synced',
  'window.layout.captured',
  'window.layout.restored',
  'floating.restored',
  'adjustment.updated',
]);
// Controllers in this host share one queue for each profile's persisted state.
const profileQueues = new Map();
const plain = (v) => !!v && typeof v === 'object' && !Array.isArray(v);
const idOk = (v) => typeof v === 'string' && /^[a-zA-Z0-9._:-]{1,128}$/.test(v);
async function boundedJSON(path, limit) {
  if ((await stat(path)).size > limit) {
    const err = Error('settings-unreadable');
    err.corrupt = true;
    throw err;
  }
  const text = await readFile(path, 'utf8');
  try {
    return JSON.parse(text);
  } catch {
    const err = Error('settings-unreadable');
    err.corrupt = true;
    throw err;
  }
}
function systemLanguage() {
  const locale = Intl.DateTimeFormat().resolvedOptions().locale || '';
  return /^zh/i.test(locale) ? 'zh-CN' : 'en-US';
}
export function resolvePanelLanguage(view) {
  const saved = view?.['convenient-window-language'];
  return saved === 'en-US' || saved === 'zh-CN' ? saved : systemLanguage();
}
export function cleanConfig(s) {
  if (
    !plain(s) ||
    s.schemaVersion !== 9 ||
    typeof s.enabled !== 'boolean' ||
    !Array.isArray(s.hotzones) ||
    !plain(s.mouseGestures) ||
    Buffer.byteLength(JSON.stringify(s)) > MAX_SETTINGS_STORAGE_BYTES
  )
    throw Error('invalid-settings');
  const cfg = normalizeSyncSettings(s);
  return cfg;
}
export function configuredCommands(cfg) {
  const actions = [
    ...cfg.hotzones,
    ...cfg.monitorProfiles.flatMap((p) => p.hotzones),
  ]
    .flatMap((z) => z.actions)
    .concat(cfg.mouseGestures.gestures);
  const commands = new Set();
  for (const s of actions)
    for (const a of [
      s.action,
      ...(s.modifierActions ?? []).map((x) => x.action),
    ])
      if (a?.kind === 'open-command' && a.value?.trim()) commands.add(a.value);
  return [...commands].sort();
}
// Every native request is validated before it reaches the native host: that host
// runs in its own process, shows its own prompts and starts Windows processes, so an
// unchecked payload must never get that far.
export function validNativePayload(op, data) {
  if (op === 'startup') {
    const action = data?.action;
    if (action === 'list') return true;
    if (action === 'add')
      return (
        typeof data?.executablePath === 'string' &&
        data.executablePath.length > 0 &&
        data.executablePath.length < 1024 &&
        typeof data?.name === 'string' &&
        data.name.length <= 256
      );
    if (action === 'setEnabled')
      return (
        typeof data?.id === 'string' &&
        data.id.length > 0 &&
        data.id.length <= 256 &&
        (typeof data?.revision === 'string' || Number.isSafeInteger(data?.revision)) &&
        typeof data?.enabled === 'boolean'
      );
    return false;
  }
  if (op === 'pick' || op === 'login') return data === null || data === undefined;
  if (op === 'set-login' || op === 'set-login-admin')
    return typeof data === 'boolean';
  if (op === 'language') return data === 'en-US' || data === 'zh-CN';
  if (op === 'config-sync') return plain(data) && ['status','save','test','clear','exchange','confirm'].includes(data.action) && Buffer.byteLength(JSON.stringify(data)) <= 1024*1024+16*1024;
  return false;
}
function corruptError() {
  const err = Error('settings-unreadable');
  err.corrupt = true;
  return err;
}
export async function readPanel(dir) {
  try {
    const v = await boundedJSON(
      join(dir, 'panel-settings.json'),
      MAX_SETTINGS_STORAGE_BYTES + 1024,
    );
    if (!plain(v) || v.format !== 2 || !Number.isSafeInteger(v.rev) || v.rev < 0)
      throw corruptError();
    try {
      return { rev: v.rev, settings: cleanConfig(v.settings) };
    } catch {
      throw corruptError();
    }
  } catch (e) {
    if (e.code !== 'ENOENT') {
      if (e.corrupt) throw e;
      throw Error('settings-unreadable');
    }
  }
  try {
    await stat(join(dir, 'settings.json'));
    const legacy = await readPrefs(dir);
    const cfg = await runtimeConfig(legacy.prefs);
    return { rev: 0, settings: { ...cfg, enabled: false } };
  } catch (e) {
    if (e.corrupt) {
      e.file = 'settings.json';
      throw e;
    }
    if (e.code !== 'ENOENT') throw Error('settings-unreadable');
  }
  return {
    rev: 0,
    settings: { ...structuredClone(defaultSettings), enabled: false },
  };
}
export async function loadView(dir) {
  try {
    const v = await boundedJSON(join(dir, 'panel-view.json'), 2 * 1024 * 1024);
    if (
      !plain(v) ||
      Object.entries(v).some(([k, v]) => !keys.has(k) || typeof v !== 'string')
    )
      throw corruptError();
    return v;
  } catch (e) {
    if (e.code === 'ENOENT') return {};
    if (e.corrupt) throw e;
    throw Error('settings-unreadable');
  }
}
function viewJSON(view, key, fallback) {
  try {
    return JSON.parse(view[key]);
  } catch {
    return fallback;
  }
}
export class PanelController {
  constructor(dir, helper = new Helper(join(dir, 'runtime'))) {
    this.dir = dir;
    this.helper = helper;
    this.session = randomUUID();
    this.queue = Promise.resolve();
    this.seq = 0;
    this.events = [];
    this.disposed = false;
    this.waiters = new Set();
    this.recorders = new Map();
    this.verified = null;
    helper.onEnd = () => this.notify();
    helper.onFrame = (m) => this.record(m);
  }
  // The bundled payload cannot change while the host runs, so its verification is
  // cached. The settings and view files can be changed by another panel tab or by
  // an external tool, so they are re-read on every request: a cached revision would
  // let a save overwrite newer settings.
  verify() {
    if (!this.verified)
      this.verified = Promise.all([verifyPayload(), verifyNative()]).then(
        () => true,
        () => {
          this.verified = null;
          return false;
        },
      );
    return this.verified;
  }
  async quarantine(file) {
    // Move damaged bytes aside once, preserving every distinct file for diagnosis.
    const backup = join(
      this.dir,
      `${file}.corrupt-${Date.now()}-${randomUUID()}.bak`,
    );
    try {
      await rename(join(this.dir, file), backup);
    } catch (e) {
      if (e.code !== 'ENOENT') throw Error('settings-unreadable');
    }
    return backup;
  }
  async readState() {
    try {
      return await readPanel(this.dir);
    } catch (e) {
      if (!e?.corrupt) throw e;
      // Only quarantine definite JSON/format corruption; transient I/O locks surface
      // settings-unreadable without moving a healthy user file aside.
      try {
        await this.quarantine(e.file ?? 'panel-settings.json');
      } catch (quarantineError) {
        this.helper.fault = quarantineError.message;
        throw quarantineError;
      } finally {
        if (this.helper.running) {
          try {
            await this.helper.stop();
          } catch (stopError) {
            this.helper.fault = stopError.message;
          }
        }
      }
      return {
        rev: 0,
        settings: { ...structuredClone(defaultSettings), enabled: false },
      };
    }
  }
  async readView() {
    try {
      return await loadView(this.dir);
    } catch (e) {
      if (!e?.corrupt) throw e;
      await this.quarantine('panel-view.json');
      return {};
    }
  }
  load() {
    return Promise.all([
      this.readState(),
      this.readView(),
      this.verify(),
    ]).then(([v, view, valid]) => {
      this.v = v;
      this.view = view;
      this.payloadValid = valid;
      if (this.helper.native)
        this.helper.native.lang = resolvePanelLanguage(view);
    });
  }
  serial(fn) {
    const path = resolve(this.dir);
    const key = process.platform === 'win32' ? path.toLowerCase() : path;
    const p = (profileQueues.get(key) ?? Promise.resolve()).then(fn);
    const tail = p.catch(() => {});
    this.queue = tail;
    profileQueues.set(key, tail);
    void tail.then(() => {
      if (profileQueues.get(key) === tail) profileQueues.delete(key);
    });
    return p;
  }
  checkActive(signal) {
    if (signal?.aborted) throw Error('cancelled');
    if (this.disposed) throw Error('unloaded');
  }
  async syncSnapshot() {
    let settings=this.v.settings;
    try{const raw=await boundedJSON(join(this.dir,'panel-settings.json'),MAX_SETTINGS_STORAGE_BYTES+1024);if(raw.rev!==this.v.rev)throw Error('localChanged');settings=normalizeSyncSettings(raw.settings);}catch(e){if(e.code!=='ENOENT')throw e;}
    return {settings,revision:String(this.v.rev),preferences:Object.fromEntries(['convenient-window-theme','convenient-window-language'].map(k=>[k,this.view[k]??null]))};
  }
  snapshot() {
    return {
      ...this.v,
      view: this.view,
      session: this.session,
      helperVersion: assets.version,
      installed: this.payloadValid,
      product: metadata.productVersion,
      bytes: assets.files.reduce((n, f) => n + f.bytes, 0),
      running: !!this.helper.running,
      elevated: this.helper.running ? (this.helper.elevated ?? null) : false,
      adapter: metadata.version,
    };
  }
  send(type, data = {}, id = randomUUID()) {
    if (!this.helper.running) throw Error('helper-disconnected');
    this.helper.ws.send(JSON.stringify({ type, id, data, time: Date.now() }));
  }
  record(m) {
    if (m.type === 'shortcut.hotkey.triggered') {
      const binding = this.layoutHotkeys().find((b) => b.id === m.data?.hotkeyId);
      if (!binding || binding.accelerator !== m.data?.accelerator) return;
      const layouts = viewJSON(
          this.view ?? {},
          'convenient-window-layouts',
          [],
        ),
        l =
          Array.isArray(layouts) &&
          layouts.find((l) => l?.id === m.data?.hotkeyId);
      if (l && Array.isArray(l.windows) && l.windows.length <= 64) {
        const exclusions = normalizeLayoutExclusions(
          viewJSON(this.view, 'convenient-window-layout-exclusions', []),
        );
        try {
          this.send('window.layout.restore', {
            windows: filterLayoutWindows(l.windows, exclusions),
          });
        } catch {}
      }
      return;
    }
    if (!allowedEvents.has(m.type)) return;
    if (m.type === 'helper.ready') {
      this.clearRecorders();
      this.epoch = randomUUID();
      this.events = [];
      this.status = null;
      this.taskbar = null;
      this.ready = m;
    }
    if (m.type === 'runtime.status' && Array.isArray(m.data?.displays))
      this.status = m;
    if (m.type === 'taskbar.status') this.taskbar = m;
    const item = { seq: ++this.seq, m };
    this.events.push(item);
    if (this.events.length > 128) this.events.shift();
    this.notify();
  }
  notify() {
    for (const wake of this.waiters) wake();
  }
  // The helper may still be starting up. Waiting for its ready frame is better
  // than failing the first observation and forcing the panel to rebuild its socket.
  waitReady(signal, timeoutMs = 4000) {
    if (this.ready) return Promise.resolve(true);
    return new Promise((ok) => {
      const wake = () => {
        clearTimeout(timer);
        signal?.removeEventListener('abort', wake);
        this.waiters.delete(wake);
        ok(!!this.ready);
      };
      const timer = setTimeout(wake, timeoutMs);
      this.waiters.add(wake);
      signal?.addEventListener('abort', wake, { once: true });
    });
  }
  async observe(b, signal) {
    const check = () => {
      if (this.disposed || b.session !== this.session) throw Error('stale');
      // An obsolete epoch means the helper restarted: the client has to restart the
      // stream from the beginning instead of waiting for a dead session.
      if (b.epoch && b.epoch !== this.epoch) throw Error('stream-expired');
    };
    check();
    if (!this.helper.running) throw Error('helper-disconnected');
    if (this.recorders.has(b.recorder)) this.recorders.get(b.recorder).refresh();
    if (!this.ready) {
      await this.waitReady(signal);
      check();
      if (!this.ready) throw Error('helper-disconnected');
    }
    if (b.cursor === null)
      return {
        epoch: this.epoch,
        cursor: this.seq,
        frames: [this.ready, this.status, this.taskbar].filter(Boolean),
      };
    if (!Number.isSafeInteger(b.cursor) || b.cursor < 0 || b.cursor > this.seq)
      throw Error('stream-expired');
    if (b.wait === true && b.cursor === this.seq && !signal?.aborted) {
      if (this.waiters.size >= 4) throw Error('stream-busy');
      await new Promise((ok) => {
        const wake = () => {
          clearTimeout(timer);
          signal?.removeEventListener('abort', wake);
          this.waiters.delete(wake);
          ok();
        };
        const timer = setTimeout(wake, 8000);
        this.waiters.add(wake);
        signal?.addEventListener('abort', wake, { once: true });
      });
    }
    check();
    if (b.cursor < (this.events[0]?.seq ?? 1) - 1)
      throw Error('stream-expired');
    return {
      epoch: this.epoch,
      cursor: this.seq,
      frames: this.events.filter((x) => x.seq > b.cursor).map((x) => x.m),
    };
  }
  helperSettings(lang) {
    const supportsStash = this.ready?.data?.platform?.capabilities?.floatingStash === true;
    const cfg = settingsForHelper(this.v.settings, supportsStash);
    if (cfg.floatingStash) cfg.floatingStash.english = lang === 'en-US';
    return cfg;
  }
  clearRecorders() {
    for (const timer of this.recorders.values()) clearTimeout(timer);
    this.recorders.clear();
  }
  // A tab can disappear without pagehide. Its existing 8 s observe loop renews
  // the lease, so a lost tab cannot leave background shortcuts disabled.
  setRecording(owner, active) {
    if (!idOk(owner)) throw Error('invalid-command');
    clearTimeout(this.recorders.get(owner));
    this.recorders.delete(owner);
    if (!active) return;
    if (this.recorders.size >= 4) throw Error('stream-busy');
    const timer = setTimeout(() => {
      if (this.recorders.get(owner) !== timer) return;
      this.recorders.delete(owner);
      if (!this.disposed && this.helper.running) {
        try { this.syncHotkeys(); } catch { /* helper disconnected */ }
      }
    }, 30000);
    timer.unref?.();
    this.recorders.set(owner, timer);
  }
  layoutHotkeys() {
    if (this.recorders.size) return [];
    const layouts = viewJSON(this.view, 'convenient-window-layouts', []);
    const eligible = (Array.isArray(layouts) ? layouts : [])
      .filter((l) => l && idOk(l.id) && typeof l.shortcut === 'string');
    const hotkeys = [];
    for (const [shortcut, owners] of indexLayoutShortcuts(eligible)) {
      if (owners.length !== 1) continue;
      const accelerator = toHostAccelerator(shortcut);
      if (accelerator) hotkeys.push({ id: owners[0].id, accelerator });
      if (hotkeys.length === 24) break;
    }
    return hotkeys;
  }
  syncHotkeys(id) {
    this.send('shortcut.hotkeys.sync', { hotkeys: this.layoutHotkeys() }, id);
  }
  activate(loginDir, requestAdmin) {
    return this.serial(async () => {
      await this.load();
      if (this.disposed || !this.v.settings.enabled || this.helper.running)
        return;
      try {
        // Restore the saved master switch even when the settings tab is never opened.
        await this.helper.start();
        if (
          loginDir &&
          resolve(loginDir).toLowerCase() === resolve(this.dir).toLowerCase() &&
          requestAdmin === '1'
        ) {
          const login = await this.helper.native.call('login');
          if (login.enabled && login.admin) await this.helper.elevation(true);
        }
        const lang = this.helper.native.lang;
        const cfg = this.helperSettings(lang);
        await this.helper.apply(
          cfg,
          this.v.rev,
          gestureLabels(cfg.mouseGestures.gestures, translator(lang)),
        );
        this.syncHotkeys();
      } catch (e) {
        await this.helper.stop().catch(() => {});
        this.helper.fault = e.message;
      }
    });
  }
  request(b, signal) {
    if (signal?.aborted) return Promise.reject(Error('cancelled'));
    if (b?.action === 'observe') return this.observe(b, signal);
    // Network latency must not hold the profile's settings write queue.
    if (b?.action === 'sync-request') return (async()=>{
      this.checkActive(signal);
      if(b.session!==this.session || !validNativePayload('config-sync',b.request))throw Error('invalid-command');
      if(!(await this.verify()))throw Error('payload-invalid');
      this.checkActive(signal);
      return this.helper.native.call('config-sync',b.request,60000);
    })();
    return this.serial(async () => {
      this.checkActive(signal);
      await this.load();
      this.checkActive(signal);
      if (b === null) return this.snapshot();
      if (!plain(b) || b.session !== this.session) throw Error('stale');
      if (b.action === 'config-backup-list') return readConfigBackups(this.dir);
      if (b.action === 'config-backup-push') {
        const backup = validateConfigBackup(b.backup);
        const history = pushConfigHistory(await readConfigBackups(this.dir), backup);
        await atomicJSON(this.dir, configBackupFile, history, undefined, () => this.checkActive(signal));
        return { ok: true };
      }
      if (b.action === 'sync-read') return this.syncSnapshot();
      if (b.action === 'sync-restore') {
        if(String(this.v.rev)!==b.expected)throw Error('localChanged');
        const old=await boundedJSON(join(this.dir,'sync-import-backup.json'),3*1024*1024);
        cleanConfig(old.settings);
        const restored=normalizeSyncSettings(old.settings);
        restored.enabled=this.v.settings.enabled;
        restored.monitorProfiles=this.v.settings.monitorProfiles;
        restored.edgeHide.monitorProfiles=this.v.settings.edgeHide.monitorProfiles;
        await atomicJSON(this.dir,'panel-settings.json',{format:2,rev:this.v.rev+1,settings:restored},undefined,()=>this.checkActive(signal));
        await atomicJSON(this.dir,'panel-view.json',old.view,undefined,()=>this.checkActive(signal));
        await this.load();return this.syncSnapshot();
      }
      if (b.action === 'stop') {
        await this.helper.stop();
        return { ok: true };
      }
      if (b.action === 'save' || b.action === 'sync-commit') {
        const syncing=b.action==='sync-commit';
        if(syncing){
          if(String(this.v.rev)!==b.expected || JSON.stringify((await this.syncSnapshot()).preferences)!==JSON.stringify(b.previousPreferences))throw Error('localChanged');
          validatePreferences(b.preferences);
          b={...b,rev:this.v.rev};
        }
        if (b.rev !== this.v.rev) throw Error('stale');
        let settings = cleanConfig(b.settings);
        if(syncing)settings=normalizeSyncSettings(b.settings);
        const previous = new Set(configuredCommands(this.v.settings));
        const added = configuredCommands(settings).filter(
          (x) => !previous.has(x),
        );
        if (
          added.length &&
          !(await this.helper.native.call('confirm-commands', added))
        )
          throw Error('cancelled');
        this.checkActive(signal);
        if(syncing)await atomicJSON(this.dir,'sync-import-backup.json',{settings:this.v.settings,view:this.view},undefined,()=>this.checkActive(signal));
        const next = { rev: this.v.rev + 1, settings };
        await atomicJSON(
          this.dir,
          'panel-settings.json',
          { format: 2, ...next },
          async () => {
            this.checkActive(signal);
            const current = await this.readState();
            this.checkActive(signal);
            if (current.rev !== b.rev) throw Error('stale');
          },
          () => this.checkActive(signal),
        );
        this.v = next;
        if(syncing){
          const view={...this.view};
          for(const key of ['convenient-window-theme','convenient-window-language']){if(b.preferences[key]==null)delete view[key];else view[key]=b.preferences[key];}
          try{await atomicJSON(this.dir,'panel-view.json',view,undefined,()=>this.checkActive(signal));this.view=view;}
          catch(error){
            const old=await boundedJSON(join(this.dir,'sync-import-backup.json'),3*1024*1024);
            await atomicJSON(this.dir,'panel-settings.json',{format:2,rev:next.rev+1,settings:old.settings});
            await this.load();throw error;
          }
          return this.syncSnapshot();
        }
        return { rev: next.rev };
      }
      if (b.action === 'view') {
        if (
          !keys.has(b.key) ||
          typeof b.value !== 'string' ||
          b.value.length > 750000 ||
          (paletteKeys.has(b.key) && !PALETTE_IDS.includes(b.value))
        )
          throw Error('invalid-settings');
        if ((this.view[b.key] ?? null) !== b.previous) throw Error('stale');
        const v = { ...this.view, [b.key]: b.value };
        if (Buffer.byteLength(JSON.stringify(v)) > 2 * 1024 * 1024)
          throw Error('invalid-settings');
        await atomicJSON(
          this.dir,
          'panel-view.json',
          v,
          undefined,
          () => this.checkActive(signal),
        );
        this.view = v;
        if (b.key === 'convenient-window-layouts' && this.helper.running)
          this.syncHotkeys();
        return { ok: true };
      }
      if (b.action === 'start') {
        if (b.rev !== this.v.rev) throw Error('stale');
        if (!this.v.settings.enabled) throw Error('power-off');
        const alreadyRunning = !!this.helper.running;
        const info = await this.helper.start();
        if (!alreadyRunning) this.syncHotkeys();
        return {
          alreadyRunning,
          elevated: info?.elevated ?? false,
          warning: info?.warning ?? null,
        };
      }
      if (b.action === 'native') {
        if (!this.payloadValid && this.helper instanceof Helper)
          throw Error('payload-invalid');
        if (!validNativePayload(b.op, b.data)) throw Error('invalid-command');
        if (b.op === 'language') {
          this.helper.native.lang = b.data === 'en-US' ? 'en-US' : 'zh-CN';
          if (!this.helper.native.child) return null;
        }
        return this.helper.native.call(b.op, b.data);
      }
      if (b.action === 'elevation') {
        if (
          b.rev !== this.v.rev ||
          typeof b.enabled !== 'boolean' ||
          !this.helper.running
        )
          throw Error('stale');
        const r = await this.helper.elevation(b.enabled);
        this.syncHotkeys();
        return { elevated: r.elevated, warning: r.warning };
      }
      if (b.action === 'diagnostics') {
        const native = this.helper.native?.session
          ? await this.helper.native.call('status').catch(() => null)
          : null;
        return {
          installed: this.payloadValid,
          development: false,
          helperRunning: !!this.helper.running,
          lastExitCode: native?.lastExitCode ?? null,
          hudTitle: native?.hudTitle ?? null,
          loginTargetValid: native?.loginTargetValid ?? false,
          installedProfile: native?.installedProfile ?? false,
          lastError: this.helper.fault ?? null,
        };
      }
      if (
        b.action !== 'engine' ||
        !this.helper.running ||
        !idOk(b.id) ||
        b.epoch !== this.epoch ||
        !plain(b.data)
      )
        throw Error('invalid-command');
      const d = b.data;
      switch (b.type) {
        case 'config.update': {
          if (
            b.rev !== this.v.rev ||
            !Number.isSafeInteger(d.revision) ||
            d.revision < 0
          )
            throw Error('stale');
          const lang = resolvePanelLanguage(this.view);
          const cfg = this.helperSettings(lang);
          try {
            await this.helper.apply(
              cfg,
              d.revision,
              gestureLabels(cfg.mouseGestures.gestures, translator(lang)),
            );
          } catch (e) {
            await this.helper.stop();
            throw e;
          }
          return { applied: d.revision };
        }
        case 'helper.stop':
          await this.helper.stop();
          break;
        case 'helper.ping':
        case 'usage.get':
        case 'usage.history.get':
        case 'floating.restoreAll':
        case 'window.layout.capture':
          this.send(b.type, {}, b.id);
          break;
        case 'shortcut.record.begin':
        case 'shortcut.record.cancel':
          if (!idOk(d.sessionId)) throw Error('invalid-command');
          this.send(b.type, { sessionId: d.sessionId }, b.id);
          break;
        case 'shortcut.hotkeys.sync':
          if (d.recorder !== undefined) {
            if (typeof d.recording !== 'boolean' || (d.recording && (!Array.isArray(d.hotkeys) || d.hotkeys.length)))
              throw Error('invalid-command');
            this.setRecording(d.recorder, d.recording);
          }
          this.syncHotkeys(b.id);
          break;
        case 'window.layout.restore':
          if (
            !Array.isArray(d.windows) ||
            d.windows.length > 64 ||
            d.windows.some(
              (w) =>
                !plain(w) ||
                typeof w.processName !== 'string' ||
                !plain(w.rect),
            )
          )
            throw Error('invalid-command');
          this.send(b.type, { windows: d.windows }, b.id);
          break;
        default:
          throw Error('invalid-command');
      }
      return { ok: true };
    });
  }
  dispose() {
    this.disposed = true;
    this.clearRecorders();
    this.notify();
    return this.helper.dispose
      ? this.helper.dispose()
      : this.serial(() => this.helper.stop());
  }
}
