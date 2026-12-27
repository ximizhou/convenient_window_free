import { canonical } from './config-sync';
import {
  MAX_SETTINGS_STORAGE_BYTES, normalizeSettings, SETTINGS_SCHEMA_VERSION,
} from '../apps/desktop/src/settings-store';
import type { AppSettings } from '../apps/desktop/src/types';
import { loadWindowLayouts, normalizeWindowLayouts, type WindowLayoutSnapshot } from '../apps/desktop/src/window-layout-store';
import { floatingDefaults } from './floating-stash';
import { retainSavedGestureSamples } from './saved-gesture-samples';

export const MAX_CONFIG_IMPORT_BYTES = MAX_SETTINGS_STORAGE_BYTES;
export const CONFIG_BACKUP_LIMIT = 3;

type Issue = 'tooLarge' | 'invalidJson' | 'invalidConfig' | 'futureSchema' | 'backupFailed';
export class ConfigSafetyError extends Error {
  constructor(readonly code: Issue) { super(code); }
}

type RecordValue = Record<string, unknown>;
type Rule = ((value: unknown) => boolean) | { object: Shape; required: string[] } |
  { list: Rule; id?: string } | { select: (value: unknown) => Rule };
type Shape = Record<string, Rule>;
const bool = (v: unknown) => typeof v === 'boolean';
const num = (v: unknown) => typeof v === 'number' && Number.isFinite(v);
const str = (v: unknown) => typeof v === 'string';
const text = (v: unknown) => typeof v === 'string' && v.trim().length > 0;
const oneOf = (...values: string[]) => (v: unknown) => typeof v === 'string' && values.includes(v);
const obj = (object: Shape, ...required: string[]): Rule => ({ object, required });
const list = (item: Rule, id?: string): Rule => ({ list: item, id });
const record = (v: unknown): v is RecordValue => {
  if (v === null || typeof v !== 'object') return false;
  const proto = Object.getPrototypeOf(v);
  return proto === null || proto === Object.prototype;
};
const invalid = (): never => { throw new ConfigSafetyError('invalidConfig'); };

// One shape serves both the import boundary and the backup allowlist. Unknown
// fields in a file are rejected; extra runtime fields are never copied to disk.
function copyShape(value: unknown, rule: Rule, strict: boolean): unknown {
  if (typeof rule === 'function') {
    if (!rule(value)) invalid();
    return value;
  }
  if ('select' in rule) return copyShape(value, rule.select(value), strict);
  if ('list' in rule) {
    if (!Array.isArray(value)) return invalid();
    const items: unknown[] = [];
    const ids = new Set<unknown>();
    for (const item of value) {
      const copied = copyShape(item, rule.list, strict);
      if (rule.id && strict) {
        const id = (copied as RecordValue)[rule.id];
        if (ids.has(id)) invalid();
        ids.add(id);
      }
      items.push(copied);
    }
    return items;
  }
  if (!record(value)) return invalid();
  if (strict && Object.keys(value).some(key => !Object.hasOwn(rule.object, key))) invalid();
  const output: RecordValue = {};
  for (const [key, field] of Object.entries(rule.object)) {
    if (Object.hasOwn(value, key) && value[key] !== undefined) {
      output[key] = copyShape(value[key], field, strict);
    } else if (rule.required.includes(key)) invalid();
  }
  return output;
}

const trigger = oneOf('hover', 'left-click', 'right-click', 'wheel-up', 'wheel-down', 'slide-forward', 'slide-backward');
const modifiers = list(oneOf('ctrl', 'alt', 'shift', 'win'));
const buttons = oneOf('left', 'right', 'middle', 'x1', 'x2');
const edges = list(oneOf('left', 'top', 'right', 'bottom'));
const apps = list(str);
const layoutRect = obj({ left: num, top: num, right: num, bottom: num }, 'left', 'top', 'right', 'bottom');
const layoutEdgeHidden = obj({ edge: oneOf('left', 'top', 'right', 'bottom'), restoreRect: layoutRect, hiddenRect: layoutRect }, 'edge', 'restoreRect', 'hiddenRect');
const layoutWindow = obj({
  title: str, processName: str, className: str, occurrence: num, rect: layoutRect, placementRect: layoutRect,
  minimized: bool, maximized: bool, topmost: bool, monitorId: str, zIndex: num, edgeHidden: layoutEdgeHidden,
}, 'title', 'processName', 'className', 'rect', 'minimized', 'maximized', 'topmost');
const windowLayouts = list(obj({
  id: text, name: text, capturedAt: num, shortcut: str, windows: list(layoutWindow),
}), 'id');
const action = obj({ kind: text, value: str }, 'kind');
const modifierActions = list(obj({ modifiers, action }, 'modifiers', 'action'));
const triggers = list(obj({ trigger, action, modifierActions, cooldownMs: num, hoverDelayMs: num }, 'trigger', 'action'), 'trigger');
const corner = obj({ kind: oneOf('corner'), width: num, height: num, linked: bool }, 'kind', 'width', 'height');
const edge = obj({ kind: oneOf('edge'), thickness: num, lengthPercent: num }, 'kind', 'thickness', 'lengthPercent');
function hotzoneShape(value: unknown, legacy: boolean): Rule {
  if (!record(value)) return invalid();
  const geometry = record(value.geometry) && value.geometry.kind === 'edge' ? edge : corner;
  const shape = {
    id: oneOf('top-left', 'top', 'top-right', 'right', 'bottom-right', 'bottom', 'bottom-left', 'left'),
    enabled: bool, geometry, actions: triggers,
    ...(legacy ? { trigger: (v: unknown) => v === 'wheel' || trigger(v), action } : {}),
  };
  if (legacy && ('trigger' in value || 'action' in value) &&
      (!('trigger' in value && 'action' in value) || 'actions' in value)) invalid();
  return obj(shape, 'id', 'enabled', ...(legacy ? [] : ['actions']));
}

function copySettings(value: unknown, version: number, strict: boolean): AppSettings {
  if (!record(value)) return invalid();
  const hotzones = list({ select: v => hotzoneShape(v, version < SETTINGS_SCHEMA_VERSION) }, 'id');
  const shape = {
    schemaVersion: num, enabled: bool, hotzonesEnabled: bool, showHotzoneHint: bool,
    edgeSize: num, hoverDelayMs: num, pollIntervalMs: num, actionCooldownMs: num, pausedApps: apps,
    hotzones, monitorProfiles: list(obj({ monitorId: text, hotzones }, 'monitorId', 'hotzones'), 'monitorId'),
    edgeHide: obj({
      enabled: bool, animationEnabled: bool, animationDurationMs: num, topTriggerDistance: num,
      topHoverDelayMs: num, showPreview: bool, showRestoreHint: bool, keepExpandedWhenForeground: bool,
      edges, monitorProfiles: list(obj({ monitorId: text, edges }, 'monitorId', 'edges'), 'monitorId'),
      stripSize: num, triggerDistance: num, distanceTriggerEnabled: bool, ratioTriggerEnabled: bool,
      triggerRatio: num, collapseDelayMs: num, restoreDelayMs: num, excludedApps: apps,
    }),
    floatingStash: obj(Object.fromEntries(Object.entries(floatingDefaults).map(([key, initial]) =>
      [key, typeof initial === 'boolean' ? bool : num]))),
    windowDrag: obj({ enabled: bool, updateHz: num, moveModifiers: modifiers, resizeModifiers: modifiers,
      moveButton: buttons, resizeButton: buttons, pausedApps: apps }),
    topmostPin: obj({ enabled: bool, defaultsVersion: num }),
    ocr: obj({ language: oneOf('auto', 'zh-Hans', 'en'), screenshotResult: oneOf('pin', 'copy-text', 'pin-and-copy'), pinOffset: bool }),
    taskbarAppearance: obj({ enabled: bool, mode: oneOf('transparent', 'acrylic', 'solid'), opacity: num, tint: str, showBorder: bool }),
    mouseGestures: obj({
      enabled: bool, triggerButton: oneOf('right', 'middle', 'x1', 'x2'), minDistance: num, sensitivity: num,
      showTrail: bool, fullscreenPause: bool, pausedApps: apps,
      gestures: list(obj({ id: text, name: str, enabled: bool, builtin: bool, mode: oneOf('action', 'region-screenshot'),
        action, modifierActions, samples: list(list(obj({ x: num, y: num }, 'x', 'y'))) }, 'id'), 'id'),
    }),
    windowLayouts,
  } satisfies Record<keyof AppSettings, Rule> & { windowLayouts: Rule };
  return copyShape(value, obj(shape), strict) as AppSettings;
}

const bytes = (value: string) => new TextEncoder().encode(value).byteLength;
function checkSize(value: string): void {
  if (value.length > MAX_CONFIG_IMPORT_BYTES || bytes(value) > MAX_CONFIG_IMPORT_BYTES) throw new ConfigSafetyError('tooLarge');
}

export interface ImportedConfig {
  settings: AppSettings;
  legacy: boolean;
  /** Present when the file explicitly carries layouts, including an empty list. */
  layouts?: WindowLayoutSnapshot[];
}

function normalizeImport(value: unknown): ImportedConfig {
  if (!record(value)) return invalid();
  const version = Object.hasOwn(value, 'schemaVersion') ? value.schemaVersion : 0;
  if (typeof version !== 'number' || !Number.isSafeInteger(version) || version < 0) return invalid();
  if (version > SETTINGS_SCHEMA_VERSION) throw new ConfigSafetyError('futureSchema');
  const selected = copySettings(value, version, true);
  const legacy = version < SETTINGS_SCHEMA_VERSION;
  if (legacy) {
    // An older export may lack a version or feature blocks. A version alone or
    // a lone generic setting such as {enabled:true} does not identify this app.
    const sections = [selected.edgeHide, selected.mouseGestures, selected.windowDrag, selected.floatingStash,
      selected.topmostPin, selected.ocr, selected.taskbarAppearance].filter(section => section && Object.keys(section).length > 0);
    const tuning = [selected.edgeSize, selected.hoverDelayMs, selected.pollIntervalMs, selected.actionCooldownMs,
      selected.showHotzoneHint, selected.hotzonesEnabled].filter(value => value !== undefined);
    if (!selected.hotzones?.length && !selected.monitorProfiles?.length &&
        !(sections.length >= 2 || (sections.length === 1 && (tuning.length || typeof selected.enabled === 'boolean')) ||
          (tuning.length >= 2 && typeof selected.enabled === 'boolean'))) invalid();
  } else if (typeof selected.enabled !== 'boolean' || !selected.hotzones?.length ||
             typeof selected.mouseGestures?.enabled !== 'boolean' || !Array.isArray(selected.mouseGestures.gestures) ||
             typeof selected.edgeHide?.enabled !== 'boolean') invalid();
  const settings = retainSavedGestureSamples(normalizeSettings(selected), selected);
  checkSize(JSON.stringify(settings));
  const hasLayouts = Object.hasOwn(value, 'windowLayouts');
  const layouts = hasLayouts ? normalizeWindowLayouts((selected as unknown as RecordValue).windowLayouts) : undefined;
  return { settings, legacy, ...(hasLayouts ? { layouts } : {}) };
}

export async function readConfigImport(raw: unknown): Promise<ImportedConfig> {
  if (typeof Blob !== 'undefined' && raw instanceof Blob) {
    if (raw.size > MAX_CONFIG_IMPORT_BYTES) throw new ConfigSafetyError('tooLarge');
    try { raw = new TextDecoder('utf-8', { fatal: true }).decode(await raw.arrayBuffer()); }
    catch { throw new ConfigSafetyError('invalidJson'); }
  }
  if (typeof raw === 'string') {
    checkSize(raw);
    try { raw = JSON.parse(raw.replace(/^\uFEFF/, '')); }
    catch { throw new ConfigSafetyError('invalidJson'); }
  } else {
    let serialized: string | undefined;
    try { serialized = JSON.stringify(raw); }
    catch { return invalid(); }
    if (serialized !== undefined) checkSize(serialized);
  }
  return normalizeImport(raw);
}

export const freshDefaultConfig = () => normalizeSettings(null);

const groups = {
  general: ['enabled', 'pausedApps', 'pollIntervalMs'],
  hotzones: ['hotzonesEnabled', 'showHotzoneHint', 'edgeSize', 'hoverDelayMs', 'actionCooldownMs', 'hotzones', 'monitorProfiles'],
  edgeHide: ['edgeHide'], floatingStash: ['floatingStash'], windowDrag: ['windowDrag'],
  topmostPin: ['topmostPin'], mouseGestures: ['mouseGestures'], ocr: ['ocr'], taskbarAppearance: ['taskbarAppearance'],
} as const satisfies Record<string, readonly (keyof AppSettings)[]>;
export type ConfigGroup = keyof typeof groups;
export function changedConfigGroups(current: AppSettings, next: AppSettings): ConfigGroup[] {
  return (Object.keys(groups) as ConfigGroup[]).filter(group =>
    groups[group].some(key => canonical(current[key]) !== canonical(next[key])));
}

function commands(settings: AppSettings): Set<string> {
  const zoneActions = [...settings.hotzones, ...settings.monitorProfiles.flatMap(profile => profile.hotzones)]
    .flatMap(zone => zone.actions);
  return new Set([...zoneActions, ...settings.mouseGestures.gestures]
    .flatMap(binding => [binding.action, ...(binding.modifierActions ?? []).map(variant => variant.action)])
    .filter(action => action.kind === 'open-command' && action.value).map(action => action.value!));
}

export function addsConfigCommand(current: AppSettings, next: AppSettings): boolean {
  const previous = commands(current);
  return [...commands(next)].some(command => !previous.has(command));
}

export const BACKUP_OPERATIONS = ['import', 'reset', 'restore'] as const;
export type BackupOperation = typeof BACKUP_OPERATIONS[number];
export interface ConfigBackup {
  at: number;
  operation: BackupOperation;
  settings: AppSettings;
  /** Layouts are optional for backward compatibility with pre-layout backups. */
  layouts?: WindowLayoutSnapshot[];
}

export function createConfigBackup(current: AppSettings, operation: BackupOperation, at = Date.now(), layouts = loadWindowLayouts()): ConfigBackup {
  const settings = copySettings(current, SETTINGS_SCHEMA_VERSION, false);
  const normalizedLayouts = normalizeWindowLayouts(layouts);
  checkSize(JSON.stringify({ settings, layouts: normalizedLayouts }));
  return { at, operation, settings, layouts: normalizedLayouts };
}

export function validateConfigBackup(value: unknown): ConfigBackup {
  if (!record(value) || !Number.isSafeInteger(value.at) || Number(value.at) <= 0 || Number(value.at) > 8.64e15 ||
      !BACKUP_OPERATIONS.includes(value.operation as BackupOperation)) return invalid();
  const current = record(value.settings) && value.settings.schemaVersion === SETTINGS_SCHEMA_VERSION;
  const settings = current
    ? copySettings(value.settings, SETTINGS_SCHEMA_VERSION, true)
    : normalizeImport(value.settings).settings;
  if (current && Object.keys(groups).some(group => groups[group as ConfigGroup].some(key => !Object.hasOwn(settings, key)))) invalid();
  // 旧版本备份没有布局字段。保留字段缺失状态，恢复旧备份时不会误清空当前布局。
  const hasLayouts = Object.hasOwn(value, 'layouts');
  const layouts = hasLayouts ? normalizeWindowLayouts(value.layouts) : undefined;
  const backup: ConfigBackup = {
    at: Number(value.at),
    operation: value.operation as BackupOperation,
    settings,
    ...(hasLayouts ? { layouts } : {}),
  };
  checkSize(JSON.stringify(backup));
  return backup;
}

export function validateConfigHistory(value: unknown): ConfigBackup[] {
  if (!Array.isArray(value) || value.length > CONFIG_BACKUP_LIMIT) return invalid();
  return value.map(validateConfigBackup);
}

export function pushConfigHistory(history: ConfigBackup[], backup: ConfigBackup): ConfigBackup[] {
  return [backup, ...history].slice(0, CONFIG_BACKUP_LIMIT);
}

export interface ConfigBackupStore {
  list(): Promise<ConfigBackup[]>;
  push(backup: ConfigBackup): Promise<void>;
}

// IndexedDB avoids the small localStorage quota and acknowledges the committed
// transaction; closing the uTools panel before completion cannot authorize an overwrite.
export function createBrowserConfigBackupStore(host: 'desktop' | 'utools'): ConfigBackupStore {
  async function access(backup?: ConfigBackup): Promise<ConfigBackup[]> {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open(`convenient-window-config-safety-${host}`, 1);
      request.onupgradeneeded = () => request.result.createObjectStore('backups');
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    try {
      return await new Promise<ConfigBackup[]>((resolve, reject) => {
        const tx = backup ? db.transaction('backups', 'readwrite', { durability: 'strict' }) : db.transaction('backups');
        const store = tx.objectStore('backups');
        const load = store.get('history');
        let history: ConfigBackup[] = [];
        tx.oncomplete = () => resolve(history);
        tx.onabort = () => reject(tx.error ?? new ConfigSafetyError('backupFailed'));
        load.onsuccess = () => {
          try {
            history = load.result === undefined ? [] : validateConfigHistory(load.result);
            if (backup) store.put(pushConfigHistory(history, validateConfigBackup(backup)), 'history');
          } catch { tx.abort(); }
        };
      });
    } finally { db.close(); }
  }
  return { list: () => access(), async push(backup) { await access(backup); } };
}

export async function applyConfigWithBackup(options: {
  store: ConfigBackupStore;
  operation: BackupOperation;
  baseline: AppSettings;
  current: () => AppSettings | null;
  next: AppSettings;
  onApply: (next: AppSettings) => Promise<boolean>;
}): Promise<'applied' | 'changed' | 'backupFailed' | 'applyFailed'> {
  const unchanged = () => {
    const latest = options.current();
    return latest !== null && canonical(latest) === canonical(options.baseline);
  };
  if (!unchanged()) return 'changed';
  try { await options.store.push(createConfigBackup(options.baseline, options.operation)); }
  catch { return 'backupFailed'; }
  if (!unchanged()) return 'changed';
  try { return await options.onApply(options.next) ? 'applied' : 'applyFailed'; }
  catch { return 'applyFailed'; }
}
