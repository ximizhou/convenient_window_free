<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { getOptionalHostBridge } from '../apps/desktop/src/host-bridge';
  import type { AppSettings } from '../apps/desktop/src/types';
  import {
    addsConfigCommand, applyConfigWithBackup, changedConfigGroups, ConfigSafetyError,
    createBrowserConfigBackupStore, freshDefaultConfig, readConfigImport,
    type BackupOperation, type ConfigBackup, type ConfigBackupStore, type ConfigGroup,
  } from './config-safety';
  import { loadWindowLayouts, type WindowLayoutSnapshot } from '../apps/desktop/src/window-layout-store';

  export let english: boolean;
  export let backupCount: number | null = null;
  export let current: AppSettings;
  export let onApply: (next: AppSettings, layouts?: WindowLayoutSnapshot[]) => Promise<boolean>;
  export let backupStore: ConfigBackupStore | undefined = undefined;

  function resolveStore(): ConfigBackupStore {
    const bridged = getOptionalHostBridge()?.configSafetyBackupStore;
    const utools = typeof window !== 'undefined' && ('utools' in window || 'magicCorners' in window);
    return bridged ?? createBrowserConfigBackupStore(utools ? 'utools' : 'desktop');
  }
  const defaultStore = resolveStore();
  const copy = {
    import: ['导入设置', 'Import settings'], reset: ['恢复默认设置', 'Reset to defaults'],
    restore: ['恢复备份', 'Restore backup'], history: ['本地备份', 'Local backups'],
    beforeImport: ['导入前', 'Before import'], beforeReset: ['恢复默认前', 'Before reset'],
    beforeRestore: ['恢复备份前', 'Before restore'],
    cancel: ['取消', 'Cancel'], close: ['关闭', 'Close'],
    confirm: ['确认覆盖', 'Confirm replacement'], preview: ['将变更的设置', 'Settings that will change'],
    saving: ['正在保存…', 'Saving…'], loading: ['正在加载…', 'Loading…'],
    none: ['没有配置变化。', 'No configuration changes.'], empty: ['暂无备份。', 'No backups yet.'],
    before: ['覆盖前会保存当前设置。', 'Current settings will be backed up before replacement.'],
    legacy: ['这是旧版配置，已转换为当前格式。', 'This older configuration has been migrated.'],
    command: ['此配置包含新的自定义命令。仅在信任来源时继续。', 'This configuration adds custom commands. Continue only if you trust its source.'],
    windowLayouts: ['窗口布局', 'Window layouts'],
    tooLarge: ['配置超过 900 KiB。', 'Configuration exceeds 900 KiB.'],
    invalidJson: ['文件不是有效的 UTF-8 JSON。', 'The file is not valid UTF-8 JSON.'],
    invalidConfig: ['这不是有效的便捷窗口配置。', 'This is not a valid Convenient Window configuration.'],
    futureSchema: ['此配置来自更高版本，请先更新应用。', 'This configuration requires a newer app version.'],
    backupFailed: ['未能保存备份，未覆盖设置。', 'Backup failed. Settings were not replaced.'],
    applyFailed: ['未能应用设置。', 'Could not apply settings.'],
    changed: ['当前设置已变化，请重新预览。', 'Settings changed. Open a new preview.'],
    historyFailed: ['无法读取本地备份。', 'Could not read local backups.'],
    general: ['通用', 'General'], hotzones: ['触发角与屏幕配置', 'Hot zones and displays'],
    edgeHide: ['贴边隐藏', 'Edge hiding'], floatingStash: ['浮窗收纳', 'Floating stash'],
    windowDrag: ['窗口拖拽', 'Window dragging'], topmostPin: ['窗口置顶', 'Always on top'],
    mouseGestures: ['鼠标手势', 'Mouse gestures'], ocr: ['截图识字', 'Screenshot OCR'],
    taskbarAppearance: ['任务栏外观', 'Taskbar appearance'],
  } as const;
  const historyLabels = { import: 'beforeImport', reset: 'beforeReset', restore: 'beforeRestore' } as const;
  type Label = keyof typeof copy;
  type Preview = { operation: BackupOperation; baseline: AppSettings; next: AppSettings; groups: ConfigGroup[]; legacy: boolean; newCommand: boolean; layouts?: WindowLayoutSnapshot[]; layoutsChanged: boolean };
  $: t = (key: Label) => copy[key][english ? 1 : 0];
  $: dates = new Intl.DateTimeFormat(english ? 'en-US' : 'zh-CN', { dateStyle: 'medium', timeStyle: 'short' });

  let dialog: HTMLDialogElement;
  let preview: Preview | null = null;
  let issue: Label | null = null;
  let title: BackupOperation = 'import';
  let busy = false;
  let alive = true;
  let generation = 0;
  let history: ConfigBackup[] = [];
  let historyState: 'loading' | 'ready' | 'failed' = 'loading';
  let historyGeneration = 0;
  onMount(() => { void refreshHistory(); });
  onDestroy(() => { alive = false; });

  async function refreshHistory(): Promise<void> {
    const request = ++historyGeneration;
    historyState = 'loading';
    try {
      const listed = await (backupStore ?? defaultStore).list();
      if (!alive || request !== historyGeneration) return;
      history = listed;
      backupCount = listed.length;
      historyState = 'ready';
    } catch {
      if (alive && request === historyGeneration) { historyState = 'failed'; backupCount = null; }
    }
  }

  async function openPreview(operation: BackupOperation, load: () => Promise<{ settings: AppSettings; legacy?: boolean; layouts?: WindowLayoutSnapshot[] }>): Promise<void> {
    if (busy || !alive) return;
    const request = ++generation;
    title = operation;
    preview = null;
    issue = null;
    try {
      const { settings: next, legacy = false, layouts } = await load();
      if (!alive || request !== generation) return;
      const baseline = structuredClone(current);
      const layoutsChanged = layouts !== undefined && JSON.stringify(loadWindowLayouts()) !== JSON.stringify(layouts);
      preview = { operation, baseline, next, groups: changedConfigGroups(baseline, next), legacy, newCommand: addsConfigCommand(baseline, next), layouts, layoutsChanged };
    } catch (error) {
      if (!alive || request !== generation) return;
      issue = error instanceof ConfigSafetyError ? error.code : 'invalidConfig';
    }
    await tick();
    if (alive && request === generation && dialog.isConnected && !dialog.open) dialog.showModal();
  }

  export async function previewImport(raw: unknown): Promise<void> {
    await openPreview('import', () => readConfigImport(raw));
  }
  export async function previewReset(): Promise<void> {
    await openPreview('reset', async () => ({ settings: freshDefaultConfig() }));
  }
  function previewRestore(backup: ConfigBackup): void {
    void openPreview('restore', async () => ({ settings: structuredClone(backup.settings), layouts: backup.layouts ? structuredClone(backup.layouts) : undefined }));
  }
  function close(event?: Event): void {
    event?.preventDefault();
    if (busy) return;
    const closing = ++generation;
    dialog.close();
    // Native close releases modal focus immediately. Never clear a newer preview.
    const clear = () => {
      if (!alive || closing !== generation) return;
      preview = null;
      issue = null;
    };
    const exit = dialog.getAnimations?.().find(a => 'transitionProperty' in a && a.transitionProperty === 'opacity');
    if (exit) void exit.finished.then(clear, clear);
    else clear();
  }
  function handleDialogKeydown(event: KeyboardEvent): void {
    // Let the dialog's native cancel event handle Escape, not the App drawer.
    if (event.key === 'Escape') event.stopPropagation();
  }
  async function confirm(): Promise<void> {
    if (busy || !preview || (!preview.groups.length && !preview.layoutsChanged) || issue) return;
    const { operation, baseline, next, layouts } = preview;
    busy = true;
    const result = await applyConfigWithBackup({
      store: backupStore ?? defaultStore,
      operation, baseline, next, current: () => alive ? current : null,
      onApply: value => onApply(value, layouts),
    });
    if (!alive) return;
    busy = false;
    void refreshHistory();
    if (result === 'applied') close();
    else issue = result;
  }
</script>

<div class="history">
  <h4>{t('history')}</h4>
  {#if historyState === 'loading'}
    <p role="status">{t('loading')}</p>
  {:else if historyState === 'failed'}
    <p class="error" role="alert">{t('historyFailed')} <button type="button" on:click={refreshHistory}>{english ? 'Retry' : '重试'}</button></p>
  {:else if historyState === 'ready'}
    {#if history.length === 0}
      <p>{t('empty')}</p>
    {:else}
      <ul class="backups" aria-label={t('history')}>
        {#each history as backup}
          {@const date = new Date(backup.at)}
          <li>
            <div><time datetime={date.toISOString()}>{dates.format(date)}</time><small>{t(historyLabels[backup.operation])}</small></div>
            <button type="button" disabled={busy} on:click={() => previewRestore(backup)}>{t('restore')}</button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<dialog bind:this={dialog} aria-label={t(title)} aria-busy={busy} on:cancel={close} on:keydown={handleDialogKeydown}>
  <h3>{t(title)}</h3>
  {#if issue}
    <p class="error" role="alert">{t(issue)}</p>
  {/if}
  {#if preview}
    {#if preview.legacy}<p>{t('legacy')}</p>{/if}
    {#if preview.groups.length || preview.layoutsChanged}
      <p>{t('preview')}</p>
      <ul class="changes" aria-label={t('preview')}>
        {#each preview.groups as group}<li>{t(group)}</li>{/each}
        {#if preview.layoutsChanged}<li>{t('windowLayouts')}</li>{/if}
      </ul>
      {#if preview.newCommand}<p class="warning">{t('command')}</p>{/if}
      <p>{t('before')}</p>
    {:else}
      <p>{t('none')}</p>
    {/if}
  {/if}
  <div class="actions">
    <button type="button" disabled={busy} on:click={() => close()}>{t(!issue && preview && (preview.groups.length || preview.layoutsChanged) ? 'cancel' : 'close')}</button>
    {#if !issue && preview && (preview.groups.length || preview.layoutsChanged)}
      <button class="confirm" type="button" disabled={busy} on:click={confirm}>{t(busy ? 'saving' : 'confirm')}</button>
    {/if}
  </div>
</dialog>

<style>
  .history { min-width: 0; margin-block: 4px 8px; font-size: var(--fs-sm, .875rem); }
  h4 { margin: 0 0 5px; color: var(--muted); font-size: inherit; font-weight: 500; }
  .history p { margin: 4px 0 8px; }
  .backups { list-style: none; padding: 0; margin: 0; }
  .backups li { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 14px; justify-content: space-between; padding: 6px 0; border-top: 1px solid var(--line, GrayText); }
  .backups small { display: block; color: var(--muted, GrayText); }
  dialog { box-sizing: border-box; width: min(360px, calc(100% - 20px)); max-width: 100%; max-height: calc(100% - 20px); overflow: auto; overflow-wrap: anywhere; padding: 14px; border: 1px solid var(--line-strong, GrayText); border-radius: 8px; background: var(--panel, Canvas); color: var(--ink, CanvasText); font-size: var(--fs-sm, .875rem); }
  dialog::backdrop { background: rgb(0 0 0 / 46%); }
  h3 { margin: 0 0 10px; font-size: var(--fs-md, 1rem); }
  p { margin: 0 0 8px; color: var(--muted, GrayText); }
  .changes { margin: 0 0 10px; padding-inline-start: 1.25em; }
  .warning { color: var(--amber, CanvasText); }
  .error { color: var(--danger, CanvasText); }
  .actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; margin-top: 12px; }
  button { max-width: 100%; min-height: 28px; padding: 4px 9px; border: 1px solid var(--line-strong, GrayText); border-radius: 6px; color: inherit; background: var(--raised, ButtonFace); font: inherit; cursor: pointer; white-space: normal; overflow-wrap: anywhere; }
  button:hover:not(:disabled) { background: var(--hover-strong, ButtonFace); }
  button:focus-visible { outline: 2px solid var(--accent, Highlight); outline-offset: 2px; }
  button:disabled { cursor: default; opacity: .7; }
  .confirm { color: var(--danger, CanvasText); background: var(--danger-bg, ButtonFace); }
</style>
