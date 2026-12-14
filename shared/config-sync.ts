import { normalizeSettings, MAX_SETTINGS_STORAGE_BYTES } from '../apps/desktop/src/settings-store';
import type { AppSettings } from '../apps/desktop/src/types';
import { floatingDefaults } from './floating-stash';
import { retainSavedGestureSamples } from './saved-gesture-samples';

export const SYNC_PROTOCOL = 'CW_CONFIG_SYNC_PROTOCOL_V1';
export const SYNC_KEYS = ['schemaVersion','taskbarAppearance','hotzonesEnabled','showHotzoneHint','edgeSize','hoverDelayMs','pollIntervalMs','actionCooldownMs','pausedApps','hotzones','edgeHide','floatingStash','windowDrag','topmostPin','ocr','mouseGestures'] as const;
export const PREFERENCE_KEYS = ['convenient-window-theme','convenient-window-language'] as const;
export type Preferences = Partial<Record<typeof PREFERENCE_KEYS[number], string | null>>;
export interface PortableConfig { settings: Record<string, unknown>; preferences: Preferences }
export interface SyncConnection { provider: 'jianguo' | 'custom'; url: string; username: string; directory: string; name: string; automatic: boolean }
export interface SavedConfig { settings: AppSettings; preferences: Preferences; revision: string }
export interface SyncResponse {
  ok: boolean; version: number; capability: string; state?: string;
  connection?: SyncConnection | null; conditional?: boolean; hasPassword?: boolean;
  payload?: PortableConfig; token?: string; lastSync?: string | null;
  error?: { code: string }; backupCount?: number;
}
export interface SyncHost {
  request(request: Record<string, unknown>): Promise<SyncResponse>;
  read(): Promise<SavedConfig>;
  commit(value: { settings: AppSettings; preferences: Preferences }, expected: SavedConfig): Promise<SavedConfig>;
  restore(): Promise<SavedConfig>;
}
const plain = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);
export function canonical(value: unknown): string {
  if (Array.isArray(value)) return '[' + value.map(canonical).join(',') + ']';
  if (plain(value)) return '{' + Object.keys(value).filter(k => value[k] !== undefined).sort().map(k => JSON.stringify(k)+':'+canonical(value[k])).join(',') + '}';
  return JSON.stringify(value);
}
// A saved sample must not be resampled at every sync boundary: repeated
// interpolation changes corners, causing both drift and spurious conflicts.
export function normalizeSyncSettings(value: unknown): AppSettings {
  return retainSavedGestureSamples(normalizeSettings(value as AppSettings),value);
}
export function portableSettings(settings: AppSettings): Record<string, unknown> {
  const normalized = normalizeSyncSettings(settings);
  const selected: Record<string,unknown> = Object.fromEntries(SYNC_KEYS.map(k => [k, structuredClone(normalized[k])]));
  const edge = selected.edgeHide as Record<string, unknown>;
  delete edge.monitorProfiles;
  // Preserve the original v1 canonical payload and baseline for unchanged QA1 profiles.
  if (canonical(selected.floatingStash) === canonical(floatingDefaults)) delete selected.floatingStash;
  else {
    // Omit default switches, including autoAvoid: true, so v1 hashes stay stable.
    const stash = selected.floatingStash as Record<string, unknown>;
    if (!normalized.floatingStash.hoverToOpen) delete stash.hoverToOpen;
    if (normalized.floatingStash.centerOnly) delete stash.centerOnly;
    if (normalized.floatingStash.autoAvoid) delete stash.autoAvoid;
    for (const key of ['iconOpacity', 'dockedOpacity', 'windowOpacity'] as const) {
      if (stash[key] === floatingDefaults[key]) delete stash[key];
    }
  }
  return selected;
}
export function validatePreferences(value: unknown): Preferences {
  if (!plain(value) || Object.keys(value).some(k => !PREFERENCE_KEYS.includes(k as typeof PREFERENCE_KEYS[number]))) throw Error('invalidSnapshot');
  for (const [k,v] of Object.entries(value)) {
    if (v !== null && !(k.endsWith('theme') ? ['light','dark','system'] : ['zh-CN','en-US']).includes(v as string)) throw Error('invalidSnapshot');
  }
  return Object.fromEntries(PREFERENCE_KEYS.map(k=>[k,value[k]??null])) as Preferences;
}
export function project(value: SavedConfig): PortableConfig {
  const payload = { settings: portableSettings(value.settings), preferences: validatePreferences(value.preferences) };
  if (new TextEncoder().encode(JSON.stringify(payload)).length > MAX_SETTINGS_STORAGE_BYTES) throw Error('tooLarge');
  return payload;
}
export function validatePortable(value: unknown): PortableConfig {
  if (!plain(value) || Object.keys(value).sort().join(',') !== 'preferences,settings' || !plain(value.settings)) throw Error('invalidSnapshot');
  if (new TextEncoder().encode(JSON.stringify(value)).length > MAX_SETTINGS_STORAGE_BYTES) throw Error('tooLarge');
  const s = value.settings;
  if (s.schemaVersion !== 9) throw Error('futureSchema');
  if (Object.keys(s).some(k => !(SYNC_KEYS as readonly string[]).includes(k)) || !plain(s.edgeHide) || 'monitorProfiles' in s.edgeHide) throw Error('invalidSnapshot');
  const complete = normalizeSyncSettings({ ...s, enabled:false, monitorProfiles:[], edgeHide:{...s.edgeHide,monitorProfiles:[]} });
  if (canonical(portableSettings(complete)) !== canonical(s)) throw Error('invalidSnapshot');
  return {settings:structuredClone(s),preferences:validatePreferences(value.preferences)};
}
export function mergePortable(payload: unknown, local: SavedConfig): { settings: AppSettings; preferences: Preferences } {
  const remote = validatePortable(payload);
  const settings = normalizeSyncSettings({
    ...remote.settings, enabled:local.settings.enabled, monitorProfiles:structuredClone(local.settings.monitorProfiles),
    edgeHide:{ ...(remote.settings.edgeHide as object), monitorProfiles:structuredClone(local.settings.edgeHide.monitorProfiles) }
  } as AppSettings);
  settings.enabled=local.settings.enabled;
  settings.monitorProfiles=structuredClone(local.settings.monitorProfiles);
  settings.edgeHide.monitorProfiles=structuredClone(local.settings.edgeHide.monitorProfiles);
  return {settings, preferences:remote.preferences};
}
const syncErrors: Record<string, [string, string]> = {
  needsHelper: ['助手缺失、版本不支持或校验失败，请使用同批候选助手。', 'Install the matching helper. It is missing, unsupported, or failed verification.'],
  notConfigured: ['请先保存 WebDAV 连接配置。', 'Save the WebDAV connection first.'],
  invalidConnection: ['请检查 HTTPS 地址、账号、目录和配置名。', 'Check the HTTPS address, account, directory, and configuration name.'],
  ordinaryUserRequired: ['请以普通用户权限打开应用。', 'Open the app without administrator privileges.'],
  unavailable: ['连接失败，请检查网络、服务器和证书；待同步修改已保留。', 'Check the network, server, and certificate. Pending changes are retained.'],
  unauthorized: ['账号或应用密码不正确，或没有目录权限。', 'Check the account, app password, and directory permissions.'],
  passwordRequired: ['请为当前服务器和账户填写应用密码。', 'Enter the app password for this server and account.'],
  remoteMissing: ['云端还没有这份配置，请先上传。', 'No cloud copy exists yet. Upload this configuration first.'],
  conflict: ['本机和云端都有修改，请选择保留哪一份。', 'Local and cloud settings both changed. Choose which copy to keep.'],
  preconditionFailed: ['云端刚被其他设备修改，已停止覆盖，请重新检查。', 'Another device changed the cloud copy. Review it before trying again.'],
  localChanged: ['下载期间本机配置发生变化，已停止覆盖，请重试。', 'Local settings changed during download. Nothing was overwritten. Try again.'],
  invalidSnapshot: ['云端配置损坏或不符合当前格式，未覆盖本机。', 'The cloud copy is invalid. Local settings were not overwritten.'],
  futureSchema: ['云端格式较新或不受支持，请使用匹配版本。', 'The cloud format is newer or unsupported. Use a matching version.'],
  tooLarge: ['配置超过 900 KiB 主体或 1 MiB 封装上限。', 'The configuration exceeds 900 KiB of data or 1 MiB in total.'],
  storageFailed: ['本机保存或备份失败，未确认同步成功。', 'Local save or backup failed. Sync was not confirmed.'],
  manualOnly: ['服务器未通过条件写入验证，仅支持手动备份。', 'Conditional writes could not be verified. Only manual backups are available.'],
  writeUncertain: ['上传结果不确定，请立即同步重新核对；不会盲目重传。', 'Upload could not be confirmed. Sync now to check before uploading again.'],
  busy: ['此配置正在同步，请稍后重试。', 'Sync is already in progress. Try again later.'],
  noBackup: ['还没有可恢复的本机备份。', 'No local backup is available yet.'],
  invalidResponse: ['同步助手返回异常，未应用配置。', 'The sync helper returned an invalid response. Settings were not applied.']
};
export function syncError(code: string, english = false): string {
  if (Object.hasOwn(syncErrors, code)) return syncErrors[code][english ? 1 : 0];
  return english ? 'Sync did not finish. Settings and pending changes are retained.' : '同步未完成，原配置和待办已保留。';
}

export class ConfigSync {
  status: SyncResponse = {ok:true,version:1,capability:SYNC_PROTOCOL,state:'unconfigured'};
  busy = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private queue: Promise<unknown> = Promise.resolve();
  private initializing: Promise<SyncResponse> | null = null;
  private disposed = false;
  private changes = 0;
  private holds = 0;
  private holdEpoch = 0;
  private autoPending = false;
  private listeners = new Set<() => void>();
  constructor(readonly host: SyncHost, private readonly applied: (saved: SavedConfig) => void = () => {}) {}
  subscribe(callback: () => void) { this.listeners.add(callback); callback(); return () => {this.listeners.delete(callback);}; }
  private emit() { for(const fn of this.listeners) fn(); }
  private serial<T>(fn: () => Promise<T>): Promise<T> {
    const next = this.queue.then(async () => { if(this.disposed) throw Error('cancelled'); this.busy=true; this.emit(); try{return await fn();}finally{this.busy=false;this.emit();} });
    this.queue=next.catch(()=>undefined); return next;
  }
  private async call(request: Record<string,unknown>): Promise<SyncResponse> {
    let r: SyncResponse;
    try {r=await this.host.request(request);} catch {r={ok:false,version:1,capability:SYNC_PROTOCOL,error:{code:'unavailable'}};}
    if(r.version!==1 || r.capability!==SYNC_PROTOCOL || typeof r.ok!=='boolean') throw Error('invalidResponse');
    this.status={...this.status,...r,error:r.ok?undefined:r.error}; this.emit();
    if(!r.ok) throw Error(r.error?.code ?? 'unavailable');
    return r;
  }
  initialize() {
    return this.initializing ??= this.serial(()=>this.call({action:'status'})).finally(()=>{this.initializing=null;});
  }
  async connection(action: 'save'|'test'|'clear', connection?: SyncConnection, password?: string) {
    return this.serial(async()=>{
      const r=await this.call({action,...(connection?{connection}:{}),...(password?{password}: {})});
      // A probe may target an unsaved draft. Keep its result separate from
      // the capabilities of the connection used for actual transfers.
      if(action==='test') await this.call({action:'status'});
      return r;
    });
  }
  saved() {
    this.changes++;
    if(!this.autoEnabled()) return;
    this.autoPending=true;
    this.scheduleAutomatic();
  }
  /** Acquire before the first write; release after the operation or undo is durable. */
  hold(): () => void {
    this.holds++;
    // Invalidate any automatic attempt that was queued or reading a snapshot.
    this.holdEpoch++;
    this.clearTimer();
    let released=false;
    return ()=>{
      if(released) return;
      released=true;
      if(--this.holds===0) this.scheduleAutomatic();
    };
  }
  private clearTimer() {
    if(this.timer!==null) clearTimeout(this.timer);
    this.timer=null;
  }
  private autoEnabled() {
    return !this.disposed && !!this.status.connection?.automatic && this.status.state!=='conflict'
      && !['conflict','preconditionFailed'].includes(this.status.error?.code??'');
  }
  private scheduleAutomatic() {
    this.clearTimer();
    if(!this.autoPending || !this.autoEnabled() || this.holds) return;
    this.timer=setTimeout(()=>{
      this.timer=null;
      void this.exchange('sync',this.holdEpoch).catch(()=>{});
    },2000);
  }
  async opened() {
    await this.initialize();
    if(!this.autoEnabled()) return;
    this.autoPending=true;
    if(!this.holds) await this.exchange('sync',this.holdEpoch);
  }
  synchronize(direction:'sync'|'upload'|'download') {
    this.clearTimer();
    return this.exchange(direction);
  }
  private exchange(direction:'sync'|'upload'|'download', epoch?:number) {
    const autoBlocked=()=>epoch!==undefined && (epoch!==this.holdEpoch || !!this.holds || !this.autoEnabled());
    const deferDownload=()=>{
      if(epoch===undefined || epoch===this.holdEpoch) return false;
      this.autoPending=true;
      this.scheduleAutomatic();
      return true;
    };
    return this.serial(async()=>{
      if(epoch!==undefined && (!this.autoPending || autoBlocked())) return this.status;
      try{
        const generation=this.changes, before=await this.host.read();
        if(this.disposed) throw Error('cancelled');
        if(autoBlocked() || (epoch!==undefined && generation!==this.changes)) return this.status;
        const payload=project(before);
        // This snapshot consumes the pending attempt; later saves schedule their own.
        if(generation===this.changes){this.autoPending=false;this.clearTimer();}
        const r=await this.call({action:'exchange',direction,payload});
        if(r.state==='download' && r.payload && r.token){
          if(deferDownload()) return this.status;
          if(this.disposed || generation!==this.changes) throw Error('localChanged');
          const current=await this.host.read();
          if(deferDownload()) return this.status;
          if(this.disposed || generation!==this.changes || current.revision!==before.revision || canonical(current)!==canonical(before)) throw Error('localChanged');
          const committed=await this.host.commit(mergePortable(r.payload,before),before);
          this.applied(committed);
          await this.call({action:'confirm',token:r.token,payload:project(committed)});
        }
        return this.status;
      }catch(error){
        const code=error instanceof Error?error.message:'unavailable';
        this.status={...this.status,ok:false,error:{code}};this.emit();throw error;
      }
    });
  }
  restore() {
    const release=this.hold();
    return this.serial(async()=>{
      // Use the helper's profile-local flag, not webview state or a cloud preference.
      // Pause durably before changing local data; a restart between steps is safe.
      const {connection}=await this.call({action:'status'});
      if(connection===undefined) throw Error('invalidResponse');
      if(connection?.automatic){
        const paused=await this.call({action:'save',connection:{...connection,automatic:false}});
        if(paused.connection?.automatic!==false) throw Error('invalidResponse');
      }
      const saved=await this.host.restore();
      this.autoPending=false;
      this.changes++;
      this.applied(saved);
      return saved;
    }).finally(release);
  }
  dispose(){this.disposed=true;this.clearTimer();this.listeners.clear();}
}
