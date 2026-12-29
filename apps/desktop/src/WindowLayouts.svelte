<script lang="ts">
  import { changed, reorder, surface } from "./motion";
  import { onMount, tick } from "svelte";
  import { offerUndo } from "./undo";
  import type { HelperClient } from "./helper-client";
  import { format, formatCount, translator } from "./i18n";
  import type { UiKey } from "./i18n";
  import { onLayoutHotkeySyncStatus, suspendLayoutHotkeysForRecording, syncLayoutHotkeys, type LayoutHotkeySyncStatus } from "./layout-hotkeys";
  import { indexLayoutShortcuts, isCommonWindowsLayoutShortcut, layoutShortcutFromKeyboardEvent } from "./layout-hotkey-utils";
  import { previewBounds, previewWindows, type WindowLayoutPreviewBounds } from "./window-layout-preview";
  import { filterLayoutWindows, loadLayoutExclusions, normalizeLayoutExclusions, saveLayoutExclusions } from "./window-layout-exclusions";
  import {
    assignLayoutShortcut,
    createWindowLayoutId,
    deleteWindowLayout,
    loadWindowLayouts,
    onWindowLayoutsChanged,
    saveWindowLayouts,
    type LayoutUndo,
    type WindowLayoutCapture,
    type WindowLayoutSnapshot,
    type WindowLayoutWindow,
    type WindowLayoutRestoreResult
  } from "./window-layout-store";

  export let helper: HelperClient;
  export let english = false;
  export let connected = false;
  export let supported = false;
  export let platformSupportsWindowControl = true;
  export let foregroundApp = "";

  let layoutList: HTMLElement | undefined;
  let layouts: WindowLayoutSnapshot[] = loadWindowLayouts();
  let exclusions: string[] = loadLayoutExclusions();
  let busy: "capture" | string = "";
  let editingId = "";
  let editName = "";
  let recordingShortcutId = "";
  let recording: ReturnType<typeof suspendLayoutHotkeysForRecording> | undefined;
  let recorderReady = false;
  let shortcutBusy = false;
  type ShortcutProposal = { id: string; shortcut: string; expected: string | undefined; owners: string[]; advisory: boolean };
  let proposal: ShortcutProposal | null = null;
  let syncStatus: LayoutHotkeySyncStatus = { kind: "idle" };
  let nameInput: HTMLInputElement | undefined = undefined;
  let status: { kind: "success" | "warning" | "error"; key: UiKey | "saveError" | "stale"; values?: Record<string, string | number> } | null = null;

  let ui = translator("zh-CN");
  $: ui = translator(english ? "en-US" : "zh-CN");
  $: text = (key: UiKey, values: Record<string, string | number> = {}) => format(ui(key), values);
  $: shortcutOwners = indexLayoutShortcuts(layouts);
  $: copy = english ? {
    conflict: "Already assigned to:", duplicate: "Shared with another layout. This shortcut is inactive:",
    advisory: "Windows commonly uses this shortcut. It may not work as expected.",
    replace: "Replace binding", keep: "Use anyway", cancel: "Cancel", show: "Go to layout:",
    preparing: "Preparing…", stale: "The binding changed. Record the shortcut again.", saveError: "Could not save the layout changes.",
    offline: "Helper is offline. Shortcut changes will sync when it reconnects.",
    rejected: "Helper rejected the shortcut for:", syncError: "Could not confirm that the helper applied the shortcut changes."
  } : {
    conflict: "此快捷键已分配给：", duplicate: "此快捷键与其他布局重复，暂不生效：",
    advisory: "这是 Windows 常用快捷键，实际效果可能与预期不同。",
    replace: "替换绑定", keep: "仍然使用", cancel: "取消", show: "查看布局：",
    preparing: "正在准备…", stale: "快捷键绑定已变化，请重新录制。", saveError: "无法保存布局更改。",
    offline: "助手离线，重新连接后将同步快捷键更改。",
    rejected: "助手拒绝了以下布局的快捷键：", syncError: "未能确认助手已应用快捷键更改。"
  };

  onMount(() => {
    const offLayouts = onWindowLayoutsChanged((next) => {
      const moved = layouts.length !== next.length || next.some((item, i) => item.id !== layouts[i]?.id);
      if (layoutList && moved) reorder(layoutList, () => { layouts = next; });
      else layouts = next;
    });
    const offStatus = onLayoutHotkeySyncStatus((next) => { syncStatus = next; });
    layouts = loadWindowLayouts();
    return () => { recording?.release(); offLayouts(); offStatus(); };
  });

  async function captureLayout(): Promise<void> {
    if (!connected || !supported || busy || shortcutBusy) return;
    busy = "capture";
    status = null;
    try {
      const result: WindowLayoutCapture = await helper.captureWindowLayout();
      // 排除名单在宿主侧过滤：helper 不参与，记录的窗口数量就是过滤后的数量。
      const windows = filterLayoutWindows(Array.isArray(result.windows) ? result.windows : [], exclusions);
      const current = loadWindowLayouts();
      const number = current.length + 1;
      const snapshot: WindowLayoutSnapshot = {
        id: createWindowLayoutId(),
        name: text("windowLayoutsDefaultName", { count: number }),
        capturedAt: result.capturedAt ?? Date.now(),
        windows
      };
      try { saveWindowLayouts([snapshot, ...current]); }
      catch { status = { kind: "error", key: "saveError" }; return; }
      if (current.length > 23 && current[23].shortcut) void syncLayoutHotkeys();
      status = windows.length ? {
        kind: "success", key: windows.length === 1 ? "windowLayoutsRecordedOne" : "windowLayoutsRecordedMany", values: { count: windows.length }
      } : { kind: "warning", key: "windowLayoutsNoWindows" };
    } catch {
      status = { kind: "error", key: "windowLayoutsError" };
    } finally {
      busy = "";
    }
  }

  async function restoreLayout(layout: WindowLayoutSnapshot): Promise<void> {
    if (!connected || !supported || busy || shortcutBusy) return;
    busy = layout.id;
    status = null;
    try {
      // 复位前先过滤排除的应用：被排除的窗口不发送给 helper，数量并入 skipped 提示。
      const windows = filterLayoutWindows(layout.windows, exclusions);
      const excluded = layout.windows.length - windows.length;
      const result: WindowLayoutRestoreResult = await helper.restoreWindowLayout(windows);
      const skipped = (Number.isFinite(result.skipped) ? result.skipped : 0) + excluded;
      const restored = Number.isFinite(result.restored) ? result.restored : 0;
      const failed = Array.isArray(result.errors) ? result.errors.length : 0;
      status = {
        kind: failed && restored === 0 ? "error" : (failed || skipped) ? "warning" : "success",
        key: failed ? "windowLayoutsRestoredErrors" : skipped ? "windowLayoutsRestoredSkipped" : restored === 1 ? "windowLayoutsRestoredOne" : "windowLayoutsRestoredMany",
        values: { restored, skipped, failed, count: restored }
      };
    } catch {
      status = { kind: "error", key: "windowLayoutsError" };
    } finally {
      busy = "";
    }
  }

  function addExclusion(): void {
    const app = foregroundApp.trim();
    if (!app) {
      status = { kind: "warning", key: "statusForegroundMissing" };
      return;
    }
    // 大小写不敏感去重；已达上限时名单不会变化，也不重复写存储。
    const next = normalizeLayoutExclusions([...exclusions, app]);
    if (sameEntries(next, exclusions)) return;
    exclusions = next;
    saveLayoutExclusions(exclusions);
    status = { kind: "success", key: "statusAppAdded", values: { app } };
  }

  function removeExclusion(app: string): void {
    const next = exclusions.filter((item) => item !== app);
    if (next.length === exclusions.length) return;
    exclusions = next;
    saveLayoutExclusions(exclusions);
  }

  function sameEntries(left: string[], right: string[]): boolean {
    return left.length === right.length && left.every((item, index) => item.toLowerCase() === right[index].toLowerCase());
  }

  function beginRename(layout: WindowLayoutSnapshot): void {
    editingId = layout.id;
    editName = layout.name;
    void tick().then(() => { nameInput?.focus(); nameInput?.select(); });
  }

  // No confirm button: the name is saved on Enter and on blur, while Escape
  // cancels. A blank name keeps the previous one instead of clearing it.
  function commitRename(layout: WindowLayoutSnapshot): void {
    if (editingId !== layout.id) return;
    const name = editName.trim().slice(0, 80);
    editingId = "";
    editName = "";
    if (!name || name === layout.name) return;
    try { saveWindowLayouts(loadWindowLayouts().map((item) => item.id === layout.id ? { ...item, name } : item)); }
    catch { status = { kind: "error", key: "saveError" }; }
  }

  function cancelRename(): void {
    editingId = "";
    editName = "";
  }

  function offerLayoutUndo(change: LayoutUndo, zh: string, en: string): void {
    // The shared bar owns the lifetime. This callback only touches storage/runtime, never the component.
    offerUndo({ zh, en, expire: change.expire, undo: () => {
      if (!change.undo()) return false;
      void syncLayoutHotkeys();
      return true;
    } });
  }

  async function deleteLayout(layout: WindowLayoutSnapshot): Promise<void> {
    if (busy || shortcutBusy) return;
    shortcutBusy = true;
    status = null;
    try {
      const change = deleteWindowLayout(layout.id);
      if (!change) return;
      if (editingId === layout.id) cancelRename();
      if (recordingShortcutId === layout.id) cancelShortcutRecording();
      if (proposal?.id === layout.id || proposal?.owners.includes(layout.id)) proposal = null;
      offerLayoutUndo(change, `已删除布局「${layout.name}」`, `Deleted layout “${layout.name}”`);
      if (layout.shortcut) await syncLayoutHotkeys();
    } catch {
      status = { kind: "error", key: "saveError" };
    } finally { shortcutBusy = false; }
  }

  function beginShortcutRecording(layout: WindowLayoutSnapshot): void {
    if (busy || shortcutBusy) return;
    proposal = null;
    status = null;
    const togglingOff = recordingShortcutId === layout.id;
    cancelShortcutRecording();
    if (togglingOff) return;
    recordingShortcutId = layout.id;
    const session = suspendLayoutHotkeysForRecording();
    recording = session;
    void session.ready.then(() => { if (session === recording) recorderReady = true; });
  }

  function cancelShortcutRecording(): void {
    recording?.release();
    recording = undefined;
    recordingShortcutId = "";
    recorderReady = false;
  }

  function reviewShortcut(layout: WindowLayoutSnapshot, shortcut: string): void {
    cancelShortcutRecording();
    const owners = (shortcutOwners.get(shortcut) ?? [])
      .filter((item) => item.id !== layout.id).map((item) => item.id);
    const next = { id: layout.id, shortcut, expected: layout.shortcut, owners,
      advisory: shortcut !== layout.shortcut && isCommonWindowsLayoutShortcut(shortcut) };
    if (!owners.length && !next.advisory) { void applyShortcut(next); return; }
    proposal = next;
    void tick().then(() => document.getElementById(`layout-review-cancel-${next.id}`)?.focus());
  }

  function focusShortcut(id: string): void {
    document.getElementById(`layout-shortcut-${id}`)?.focus();
  }

  function cancelProposal(): void {
    const id = proposal?.id;
    proposal = null;
    if (id) focusShortcut(id);
  }

  async function applyShortcut(next: ShortcutProposal): Promise<void> {
    if (busy || shortcutBusy) return;
    cancelProposal();
    shortcutBusy = true;
    status = null;
    try {
      const result = assignLayoutShortcut(next.id, next.shortcut, next.expected, next.owners);
      if (result.kind === "stale") { status = { kind: "warning", key: "stale" }; return; }
      if (result.kind === "saved") {
        if (result.undo) offerLayoutUndo(result.undo, `已替换快捷键 ${next.shortcut}`, `Replaced shortcut ${next.shortcut}`);
        await syncLayoutHotkeys();
      }
    } catch {
      status = { kind: "error", key: "saveError" };
    } finally { shortcutBusy = false; }
  }

  // Global keydown while recording. Escape cancels, Backspace/Delete clears the
  // binding, and only a real shortcut (modifier + main key) is committed.
  function handleShortcutKeydown(event: KeyboardEvent): void {
    if (!recordingShortcutId) {
      if (proposal && event.key === "Escape" && !event.defaultPrevented) { event.preventDefault(); cancelProposal(); }
      return;
    }
    const layout = layouts.find((item) => item.id === recordingShortcutId);
    if (!layout) { cancelShortcutRecording(); return; }
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      cancelShortcutRecording();
      return;
    }
    if (event.repeat || busy || shortcutBusy || !recorderReady) return;
    if ((event.key === "Backspace" || event.key === "Delete") && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
      event.preventDefault();
      event.stopPropagation();
      reviewShortcut(layout, "");
      return;
    }
    const shortcut = layoutShortcutFromKeyboardEvent(event);
    if (!shortcut) return;
    event.preventDefault();
    event.stopPropagation();
    reviewShortcut(layout, shortcut);
  }

  // The thumbnail draws the windows that are actually on the desktop, in
  // bottom-to-top order, using opaque fills so covered windows disappear.
  function previewStyle(bounds: WindowLayoutPreviewBounds, item: WindowLayoutWindow): string {
    const width = Math.max(1, bounds.right - bounds.left);
    const height = Math.max(1, bounds.bottom - bounds.top);
    const left = clamp(((item.rect.left - bounds.left) / width) * 100, 0, 96);
    const top = clamp(((item.rect.top - bounds.top) / height) * 100, 0, 94);
    const itemWidth = clamp(((item.rect.right - item.rect.left) / width) * 100, 4, 100 - left);
    const itemHeight = clamp(((item.rect.bottom - item.rect.top) / height) * 100, 5, 100 - top);
    return `left:${round(left)}%;top:${round(top)}%;width:${round(itemWidth)}%;height:${round(itemHeight)}%`;
  }

  function formatDate(value: number, english: boolean): string {
    try { return new Intl.DateTimeFormat(english ? "en-US" : "zh-CN", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }).format(value); }
    catch { return new Date(value).toLocaleString(); }
  }

  function clamp(value: number, min: number, max: number): number { return Math.min(max, Math.max(min, value)); }

  function round(value: number): number { return Math.round(value * 1000) / 1000; }
</script>

<svelte:window on:keydown|capture={handleShortcutKeydown} />

<section class="window-layouts-panel" aria-label={text("windowLayouts")}>
  <div class="window-layouts-intro">
    <div>
      <p>{text("windowLayoutsDescription")}</p>
      <small class="window-layouts-backup-hint">{text("windowLayoutsBackupHint")}</small>
    </div>
    <button class="apply layout-capture" disabled={!connected || !supported || Boolean(busy) || shortcutBusy} on:click={captureLayout} type="button">
      <span aria-hidden="true">＋</span>{busy === "capture" ? text("windowLayoutsRecording") : text("windowLayoutsRecord")}
    </button>
  </div>

  {#if !connected}
    <div class="window-layouts-connection" role="status"><i></i>{text("windowLayoutsConnection")}</div>
  {:else if !platformSupportsWindowControl}
    <div class="window-layouts-connection" role="status"><i></i>{text("windowLayoutsUnsupported")}</div>
  {:else if !supported}
    <div class="window-layouts-connection" role="status"><i></i>{text("windowLayoutsHelperOutdated")}</div>
  {/if}
  {#if status}
    <div class:success={status.kind === "success"} class:warning={status.kind === "warning"} class:error={status.kind === "error"} class="window-layouts-status" use:changed={status.key} role="status"><i></i>{status.key === "stale" || status.key === "saveError" ? copy[status.key] : text(status.key, status.values)}</div>
  {/if}
  {#if syncStatus.kind === "offline" && layouts.some((layout) => layout.shortcut)}
    <div class="window-layouts-status warning" role="status"><i></i>{copy.offline}</div>
  {:else if syncStatus.kind === "rejected"}
    {@const rejectedIds = syncStatus.ids}
    <div class="window-layouts-status warning" role="status"><i></i>{copy.rejected} {layouts.filter((layout) => rejectedIds.includes(layout.id)).map((layout) => layout.name).join(", ")}</div>
  {:else if syncStatus.kind === "error"}
    <div class="window-layouts-status error" role="status"><i></i>{copy.syncError}</div>
  {/if}

  {#if layouts.length === 0}
    <div class="window-layouts-empty">
      <div class="layout-empty-mark" aria-hidden="true"><i></i><i></i><i></i></div>
      <strong>{text("windowLayoutsEmpty")}</strong>
      <p>{text("windowLayoutsEmptyDescription")}</p>
    </div>
  {:else}
    <div class="window-layout-list" bind:this={layoutList}>
      {#each layouts as layout (layout.id)}
        {@const visibleWindows = filterLayoutWindows(layout.windows, exclusions)}
        {@const bounds = previewBounds(visibleWindows)}
        {@const windows = previewWindows(visibleWindows, bounds)}
        {@const duplicates = (shortcutOwners.get(layout.shortcut ?? "") ?? []).filter((item) => item.id !== layout.id)}
        {@const reviewing = proposal?.id === layout.id ? proposal : null}
        {@const owners = reviewing ? layouts.filter((item) => reviewing.owners.includes(item.id)) : duplicates}
        {@const shortcutAria = recordingShortcutId === layout.id ? text("windowLayoutsShortcutRecording") : layout.shortcut ? text("windowLayoutsShortcutAria", { name: layout.name }) : text("windowLayoutsShortcutSet")}
        <article class="window-layout-row" in:surface={'pane'}>
          <button class="layout-preview" aria-label={text("windowLayoutsRestoreAria", { name: layout.name })} disabled={!connected || !supported || Boolean(busy) || shortcutBusy} on:click={() => restoreLayout(layout)} type="button">
            <span class="layout-preview-grid" aria-hidden="true"></span>
            <span class="layout-preview-canvas" aria-hidden="true">
              {#each windows as item}
                <span class="layout-preview-window" style={previewStyle(bounds, item)}></span>
              {/each}
            </span>
          </button>
          <div class="window-layout-copy">
            {#if editingId === layout.id}
              <input bind:this={nameInput} aria-label={text("windowLayoutsLayoutName")} bind:value={editName} on:blur={() => commitRename(layout)} on:keydown={(event) => {
                if (event.key === "Enter") { event.preventDefault(); commitRename(layout); }
                else if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); cancelRename(); }
              }} />
            {:else}
              <button class="layout-name" on:click={() => beginRename(layout)} title={text("windowLayoutsRename")} type="button">{layout.name}</button>
            {/if}
            <p>{formatCount(ui, visibleWindows.length, "windowLayoutsWindowCountOne", "windowLayoutsWindowCountMany")} · {formatDate(layout.capturedAt, english)}</p>
          </div>
          <button id={`layout-shortcut-${layout.id}`} class:recording={recordingShortcutId === layout.id} class="layout-shortcut" aria-label={shortcutAria} title={recordingShortcutId === layout.id ? text("windowLayoutsShortcutHint") : shortcutAria} disabled={Boolean(busy) || shortcutBusy} on:click={() => beginShortcutRecording(layout)} on:blur={() => { if (recordingShortcutId === layout.id) cancelShortcutRecording(); }} type="button">
            {#if recordingShortcutId === layout.id}
              {recorderReady ? text("windowLayoutsShortcutRecording") : copy.preparing}
            {:else if layout.shortcut}
              {layout.shortcut}
            {:else}
              <span aria-hidden="true">⌨</span>
            {/if}
          </button>
          <div class="window-layout-actions">
            <button class="apply layout-restore" disabled={!connected || !supported || Boolean(busy) || shortcutBusy} on:click={() => restoreLayout(layout)} type="button">{busy === layout.id ? text("windowLayoutsRestoring") : text("windowLayoutsRestore")}</button>
            <button class="icon-button danger-icon" aria-label={text("windowLayoutsDelete")} title={text("windowLayoutsDelete")} disabled={Boolean(busy) || shortcutBusy} on:click={() => deleteLayout(layout)} type="button">×</button>
          </div>
          {#if reviewing || duplicates.length}
            <div class="layout-review">
              {#if reviewing || owners.length}
                <p role="status">
                  <strong>{reviewing?.shortcut ?? layout.shortcut}</strong>
                  {#if owners.length}{reviewing ? copy.conflict : copy.duplicate}{:else if reviewing?.advisory}{copy.advisory}{/if}
                </p>
              {/if}
              {#if owners.length}
                <ul aria-label={copy.show}>
                  {#each owners as owner (owner.id)}
                    <li><a href={`#layout-shortcut-${owner.id}`} on:click|preventDefault={() => focusShortcut(owner.id)}>{owner.name}</a></li>
                  {/each}
                </ul>
                {#if reviewing?.advisory}<p>{copy.advisory}</p>{/if}
              {/if}
              {#if reviewing}
                <div class="layout-review-actions">
                  <button id={`layout-review-cancel-${layout.id}`} class="quiet layout-review-cancel" on:click={cancelProposal} type="button">{copy.cancel}</button>
                  <button class="apply" disabled={Boolean(busy) || shortcutBusy} on:click={() => applyShortcut(reviewing)} type="button">{reviewing.owners.length ? copy.replace : copy.keep}</button>
                </div>
              {/if}
            </div>
          {/if}
        </article>
      {/each}
    </div>
  {/if}

  <div class="list-section layout-excluded-apps">
    <div class="subhead">
      <div>
        <h2>{text("layoutExcludedApps")}</h2>
        <p>{text("foreground")}{foregroundApp || text("noForeground")}</p>
      </div>
      <button class="quiet" on:click={addExclusion} type="button">+ {text("addCurrentApp")}</button>
    </div>
    <div class="app-list">
      {#each exclusions as app}
        <div><span>{app}</span><button aria-label={`${text("removeApp")} ${app}`} on:click={() => removeExclusion(app)} type="button">×</button></div>
      {:else}
        <p class="empty">{text("noLayoutExcludedApps")}</p>
      {/each}
    </div>
  </div>
</section>

<style>
  .window-layouts-panel { gap: 14px; }
  .window-layouts-intro { align-items: center; gap: 12px; }
  .window-layouts-intro p { max-width: 32em; margin: 0; line-height: 1.5; }
  .window-layouts-backup-hint { display: block; max-width: 32em; margin-top: 4px; color: var(--faint); line-height: 1.4; }
  .layout-capture, .layout-restore {
    border: 1px solid var(--accent-line);
    border-radius: var(--radius-sm);
    background: var(--accent-bg);
    color: var(--accent-soft);
    box-shadow: none;
    font-weight: 620;
    transition: background var(--dur-fast), border-color var(--dur-fast), transform var(--dur-fast);
  }
  .layout-capture:hover:not(:disabled), .layout-restore:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--hover);
    transform: translateY(-1px);
  }
  .window-layouts-status, .window-layouts-connection { border-radius: var(--radius-sm); }
  .window-layout-list { gap: 9px; }
  .window-layout-row {
    grid-template-columns: 64px minmax(0, 1fr) auto;
    grid-template-rows: minmax(34px, auto) 34px;
    gap: 8px 12px;
    padding: 11px 12px;
    border-radius: var(--radius-sm);
    background: var(--surface);
    box-shadow: none;
    transition: border-color var(--dur-fast), background var(--dur-fast);
  }
  .window-layout-row:hover { border-color: var(--line-strong); background: var(--raised); }
  .layout-preview { grid-column: 1; grid-row: 1 / span 2; width: 64px; height: 50px; border-radius: 7px; }
  .layout-preview-canvas { position: absolute; inset: 4px; }
  .window-layout-copy { grid-column: 2; grid-row: 1; align-self: end; }
  .layout-name { font-size: var(--fs-md); }
  .window-layout-copy p { margin-top: 4px; }
  .layout-shortcut {
    grid-column: 3;
    grid-row: 1;
    align-self: center;
    justify-self: end;
    min-width: 30px;
    max-width: 132px;
    height: 26px;
    padding: 0 8px;
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-xs);
    background: var(--surface);
    color: var(--faint-text);
    font-size: var(--fs-2xs);
    font-weight: 620;
    line-height: 24px;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: color var(--dur-fast), border-color var(--dur-fast), background var(--dur-fast), box-shadow var(--dur-fast);
  }
  .layout-shortcut:hover { border-color: var(--accent); color: var(--ink); }
  .layout-shortcut:focus-visible { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-bg); outline: none; }
  .layout-shortcut.recording { border-color: var(--accent); background: var(--accent-bg); color: var(--accent-soft); box-shadow: 0 0 0 3px var(--accent-bg); }
  .window-layout-actions {
    grid-column: 1 / -1;
    grid-row: 2;
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) 32px;
    align-items: center;
    justify-items: stretch;
    gap: 8px;
    padding: 0;
  }
  .window-layout-actions .layout-restore { grid-column: 2; justify-self: center; width: auto; min-width: 96px; padding-inline: 16px; min-height: 31px; }
  .window-layout-actions .danger-icon { grid-column: 3; justify-self: end; }
  .window-layout-actions .icon-button { width: 30px; height: 30px; border-radius: 7px; }
  .layout-review {
    grid-column: 1 / -1;
    border-top: 1px solid var(--line);
    padding-top: 8px;
    color: var(--muted);
    font-size: var(--fs-sm);
    overflow-wrap: anywhere;
  }
  .layout-review p { margin: 0; }
  .layout-review strong { color: var(--ink); margin-inline-end: 4px; }
  .layout-review ul { margin: 4px 0; padding-inline-start: 18px; }
  .layout-review a { color: var(--accent-soft); text-underline-offset: 3px; }
  .layout-review-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; margin-top: 6px; }
  .layout-name:hover { text-decoration: underline; text-underline-offset: 3px; }
  @media (max-width: 520px) {
    .window-layouts-intro { display: flex; align-items: flex-start; }
    .layout-capture { align-self: center; }
    .window-layout-row { grid-template-columns: 56px minmax(0, 1fr) auto; }
    .layout-preview { width: 56px; height: 46px; }
    .layout-shortcut { max-width: 96px; }
  }
</style>
