import { describe, expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import type { AppSettings } from './types';
import {
  addsConfigCommand, applyConfigWithBackup, changedConfigGroups, createConfigBackup,
  freshDefaultConfig, MAX_CONFIG_IMPORT_BYTES, pushConfigHistory, readConfigImport,
  validateConfigHistory, type ConfigBackup, type ConfigBackupStore,
} from '../../../shared/config-safety';

describe('shared settings import safety', () => {
  it('accepts a desktop export without changing stored gesture paths', async () => {
    const current = freshDefaultConfig();
    const result = await readConfigImport(JSON.stringify(current, null, 2));
    expect(result.legacy).toBe(false);
    expect(changedConfigGroups(current, result.settings)).toEqual([]);
  });

  it('round-trips optional window layouts and their shortcuts through the import boundary', async () => {
    const current = freshDefaultConfig();
    const bundle = {
      ...current,
      windowLayouts: [{
        id: 'layout-work', name: 'Work', capturedAt: 123, shortcut: 'Ctrl+Alt+1', windows: [{
          title: 'Editor', processName: 'code.exe', className: 'Code',
          rect: { left: 0, top: 0, right: 800, bottom: 600 }, minimized: false, maximized: false, topmost: false,
        }],
      }],
    };
    const result = await readConfigImport(bundle);
    expect(result.layouts).toEqual(bundle.windowLayouts);
  });

  it('migrates a real v2 fixture and an unversioned wheel binding', async () => {
    const fixture = JSON.parse(readFileSync(new URL('../../../tests/fixtures/config-contract.json', import.meta.url), 'utf8'));
    const result = await readConfigImport(fixture.input);
    expect(result).toMatchObject({ legacy: true, settings: { schemaVersion: 9, edgeSize: 48, showHotzoneHint: false } });
    const legacy = await readConfigImport({ hotzones: [{ id: 'top-left', enabled: true, trigger: 'wheel', action: { kind: 'show-desktop' } }] });
    expect(legacy.settings.hotzones[0].actions).toContainEqual(expect.objectContaining({ trigger: 'wheel-up', action: { kind: 'show-desktop' } }));
    expect(legacy.settings.hotzonesEnabled).toBe(true);
  });

  it.each([
    [{}, 'invalidConfig'], [{ schemaVersion: 9 }, 'invalidConfig'], [{ enabled: true }, 'invalidConfig'],
    [{ enabled: true, hoverDelayMs: 2 }, 'invalidConfig'],
    [{ schemaVersion: 1, jobs: [] }, 'invalidConfig'], [{ schemaVersion: '9' }, 'invalidConfig'],
    [{ schemaVersion: 9.5 }, 'invalidConfig'], [{ schemaVersion: -1 }, 'invalidConfig'],
    [{ schemaVersion: 10 }, 'futureSchema'], [['unrelated'], 'invalidConfig'], ['{', 'invalidJson'],
    [new Blob([new Uint8Array([0xC0, 0xAF])]), 'invalidJson'],
  ])('rejects input %j rather than returning defaults', async (input, code) => {
    await expect(readConfigImport(input)).rejects.toMatchObject({ code });
  });

  it('rejects corrupt nested fields, unknown keys and duplicate zone identities', async () => {
    const current = freshDefaultConfig();
    for (const broken of [
      { ...current, mouseGestures: { ...current.mouseGestures, gestures: [null] } },
      { ...current, edgeHide: { ...current.edgeHide, excludedApps: [42] } },
      { ...current, hotzones: [current.hotzones[0], current.hotzones[0]] },
      { ...current, ocr: { ...current.ocr, extra: true } },
      { ...current, windowLayouts: [{ id: 'layout', name: 'Layout', capturedAt: 1, windows: [], extra: true }] },
      { ...current, connection: { password: 'secret' } },
    ]) await expect(readConfigImport(broken)).rejects.toMatchObject({ code: 'invalidConfig' });
  });

  it('limits source bytes including BOM, whitespace and multi-byte characters', async () => {
    const raw = JSON.stringify({ ...freshDefaultConfig(), pausedApps: ['测'.repeat(100)] });
    const exact = '\uFEFF' + raw + ' '.repeat(MAX_CONFIG_IMPORT_BYTES - new TextEncoder().encode(raw).length - 3);
    await expect(readConfigImport(new Blob([exact]))).resolves.toMatchObject({ legacy: false });
    await expect(readConfigImport(new Blob([exact, ' ']))).rejects.toMatchObject({ code: 'tooLarge' });
    await expect(readConfigImport(exact + ' ')).rejects.toMatchObject({ code: 'tooLarge' });
    await expect(readConfigImport({ ...freshDefaultConfig(), pausedApps: ['测'.repeat(MAX_CONFIG_IMPORT_BYTES / 3)] })).rejects.toMatchObject({ code: 'tooLarge' });
  });

  it('summarizes only changed groups and flags added custom commands without returning their contents', () => {
    const current = freshDefaultConfig();
    const next = structuredClone(current);
    next.ocr.pinOffset = !next.ocr.pinOffset;
    next.hotzones[0].actions[0].action = { kind: 'open-command', value: 'cmd example' };
    expect(changedConfigGroups(current, next)).toEqual(['hotzones', 'ocr']);
    expect(addsConfigCommand(current, next)).toBe(true);
    expect(addsConfigCommand(next, current)).toBe(false);
  });

  it('includes layouts in the local backup used before an import or reset', () => {
    const backup = createConfigBackup(freshDefaultConfig(), 'import', 10, [{ id: 'layout-1', name: 'Work', capturedAt: 1, windows: [] }]);
    expect(backup.layouts).toEqual([{ id: 'layout-1', name: 'Work', capturedAt: 1, windows: [] }]);
    expect(validateConfigHistory([backup])).toEqual([backup]);
  });

  it('keeps old backups layout-neutral instead of clearing current layouts on restore', () => {
    const current = freshDefaultConfig();
    const oldBackup = { at: 10, operation: 'import', settings: current };
    const [validated] = validateConfigHistory([oldBackup]);
    expect(validated).not.toHaveProperty('layouts');
  });
});

describe('local backup before replacement', () => {
  const setup = () => {
    const baseline = freshDefaultConfig();
    const next = { ...baseline, enabled: !baseline.enabled };
    let current: AppSettings | null = baseline;
    let history: ConfigBackup[] = [];
    const store: ConfigBackupStore = {
      list: async () => history,
      push: vi.fn(async backup => { history = pushConfigHistory(history, backup); }),
    };
    const onApply = vi.fn(async (value: AppSettings) => { current = value; return true; });
    return { baseline, next, store, onApply, current: () => current, set: (value: AppSettings | null) => { current = value; } };
  };

  it('writes only settings fields, preserving settings exactly, and keeps the latest three', () => {
    const source = Object.assign(freshDefaultConfig(), { password: 'never-write' });
    Object.assign(source.hotzones[0].actions[0].action, { password: 'nested-secret' });
    Object.assign(source.mouseGestures.gestures[0].samples[0][0], { token: 'sample-secret' });
    let history: ConfigBackup[] = [];
    for (const at of [1, 2, 3, 4]) history = pushConfigHistory(history, createConfigBackup(source, 'import', at));
    expect(history.map(item => item.at)).toEqual([4, 3, 2]);
    const json = JSON.stringify(history);
    expect(json).not.toMatch(/never-write|nested-secret|sample-secret/);
    expect(validateConfigHistory(JSON.parse(json))).toEqual(history);
    expect(history[0].settings).toEqual(JSON.parse(JSON.stringify(freshDefaultConfig())));
  });

  it.each(['import', 'reset', 'restore'] as const)('waits for the %s backup acknowledgment', async operation => {
    const context = setup();
    let ack!: () => void;
    vi.mocked(context.store.push).mockReturnValueOnce(new Promise<void>(resolve => { ack = resolve; }));
    const result = applyConfigWithBackup({ ...context, operation });
    expect(context.store.push).toHaveBeenCalledWith(expect.objectContaining({ operation, settings: expect.objectContaining({ enabled: context.baseline.enabled }) }));
    expect(context.onApply).not.toHaveBeenCalled();
    ack();
    await expect(result).resolves.toBe('applied');
    expect(context.onApply).toHaveBeenCalledExactlyOnceWith(context.next);
  });

  it('never applies after a failed backup, or when the current settings change during backup', async () => {
    const context = setup();
    vi.mocked(context.store.push).mockRejectedValueOnce(Error('quota'));
    await expect(applyConfigWithBackup({ ...context, operation: 'reset' })).resolves.toBe('backupFailed');
    vi.mocked(context.store.push).mockImplementationOnce(async () => context.set(context.next));
    await expect(applyConfigWithBackup({ ...context, operation: 'reset' })).resolves.toBe('changed');
    expect(context.onApply).not.toHaveBeenCalled();
  });

  it('keeps the prior settings when the app rejects the replacement callback', async () => {
    const context = setup();
    context.onApply.mockResolvedValueOnce(false);
    await expect(applyConfigWithBackup({ ...context, operation: 'restore' })).resolves.toBe('applyFailed');
    expect(context.current()).toEqual(context.baseline);
    expect(await context.store.list()).toHaveLength(1);
  });
});
