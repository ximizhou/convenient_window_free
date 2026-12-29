<script lang="ts">
  import type { MouseGestureSettings } from '../apps/desktop/src/types';
  import { gestureDisplayName } from '../apps/desktop/src/gesture-names';
  import { translator } from '../apps/desktop/src/i18n';
  import { circleBinding, floatingDefaults, stashGesture, type FloatingStashSettings, type RestoreResult } from './floating-stash';
  import type { SaveState } from './save-feedback';
  import FloatingStashPreview from './FloatingStashPreview.svelte';

  export let english: boolean;
  export let master: boolean;
  export let connected: boolean;
  export let supported: boolean | null;
  export let saveFeedback: SaveState = 'idle';
  export let config: FloatingStashSettings;
  export let mouse: MouseGestureSettings;
  export let onChange: (next: FloatingStashSettings) => void;
  export let onBind: () => void;
  export let onEdit: () => void;
  export let onHotzones: () => void;
  export let onRestore: () => Promise<RestoreResult>;

  let busy = false;
  let result: RestoreResult | 'failed' | null = null;
  $: ui = translator(english ? 'en-US' : 'zh-CN');
  $: buttonLabel = { right: ui('rightButton'), middle: ui('middleButton'), x1: ui('sideButton1'), x2: ui('sideButton2') }[mouse.triggerButton];
  $: binding = circleBinding(mouse);
  $: bound = stashGesture(mouse);
  $: circle = !bound || bound.gesture.id === 'gesture-circle';
  $: gesture = circle ? (english ? 'Draw a circle' : '画圆') : gestureDisplayName(bound!.gesture, ui);
  $: modifiers = (bound?.modifiers ?? ['shift']).map(k => k.charAt(0).toUpperCase() + k.slice(1));
  $: occupied = !bound && (binding === 'occupied' || binding === 'unavailable');
  $: hasBinding = !!bound || binding === 'paused';
  $: enabled = !!bound && mouse.enabled;
  $: status = supported === false ? (english ? 'This helper does not support floating stash.' : '当前助手不支持悬浮收纳，请使用配套的 Windows 助手。')
    : !config.enabled ? (english ? 'Stash is off. Stashed windows are restored.' : '悬浮收纳已关闭，已收纳的窗口会恢复。')
    : !master ? (english ? 'The master switch is off.' : '功能总开关已关闭。')
    : !connected ? (english ? 'Preview only while the helper is offline.' : '助手未就绪，当前仅可预览。')
    : supported === null ? (english ? 'Checking helper support…' : '正在检查助手支持情况…') : '';
  $: applied = enabled && !status && saveFeedback === 'applied';
  $: bindingState = !mouse.enabled ? (english ? 'Mouse gestures off' : '鼠标手势已关闭')
    : !bound ? (english ? 'Gesture off' : '此手势已关闭')
    : status ? (english ? 'Inactive' : '未启用')
    : saveFeedback === 'error' || saveFeedback === 'rejected' ? (english ? 'Save failed' : '保存失败')
    : saveFeedback === 'saving' ? (english ? 'Saving…' : '正在保存')
    : saveFeedback === 'waiting' || saveFeedback === 'saved' ? (english ? 'Awaiting confirmation' : '等待助手确认')
    : applied ? (english ? 'Applied' : '已应用')
    : english ? 'Switches on' : '开关均已开启';
  $: speeds = [
    ...(config.hoverToOpen ? [{ key: 'hoverDelayMs' as const, label: english ? 'Hover delay' : '悬停延迟', max: 1000 }] : []),
    { key: 'leaveDelayMs' as const, label: english ? 'Leave to hide' : '移开收起', max: 2000 }
  ];
  const opacityKeys = ['iconOpacity', 'dockedOpacity', 'windowOpacity'] as const;
  function resetGroup(opacity: boolean) {
    const { iconOpacity, dockedOpacity, windowOpacity } = opacity ? floatingDefaults : config;
    onChange({ ...(opacity ? config : floatingDefaults), enabled: config.enabled, iconOpacity, dockedOpacity, windowOpacity });
  }
  async function restore() {
    busy = true; result = null;
    try { result = await onRestore(); } catch { result = 'failed'; } finally { busy = false; }
  }
</script>

<section class="stash-panel" class:off={!master || !config.enabled} aria-label={english ? 'Floating stash settings' : '悬浮收纳设置'}>
  <div class="inline-preview"><FloatingStashPreview {english} {config} compact /></div>
  <div class="intro">
    <h3>{english ? 'How to stash a window' : '收纳当前窗口'}</h3>
    <div class="shortcut">
      <div class="keys">
        {#each modifiers as key}<kbd>{key}</kbd><span>+</span>{/each}
        <kbd>{buttonLabel}</kbd>
        {#if circle}<svg viewBox="0 0 26 26" width="21" height="21" fill="none" aria-hidden="true"><path d="M21 9c-2-7-14-7-17 1s5 15 13 12c4-1 6-5 5-9m-4 3 4-4 3 5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>{/if}
        <b>{gesture}</b>
      </div>
      {#if occupied}
        <p class="attention">{binding === 'occupied' ? (english ? 'Shift + circle is already assigned. Choose another gesture.' : 'Shift + 画圆已有绑定，请在手势中另选。') : (english ? 'Record or select a gesture first.' : '请先录制或选择一个可用的手势。')}</p>
      {:else}
        <p>{english ? 'Repeat on the expanded window to unstash.' : '展开后重复手势可解除收纳。'}</p>
      {/if}
      {#if hasBinding}
        <p class="bound" class:applied role="status">{english ? 'Bound' : '已绑定'} · {bindingState}</p>
      {/if}
      <div class="actions">
        {#if !enabled && !occupied}
          <button class="bind" type="button" disabled={supported === false || !config.enabled} on:click={onBind}>{binding === 'paused' && mouse.enabled ? (english ? 'Enable gesture' : '启用此手势') : hasBinding ? (english ? 'Enable gestures' : '开启鼠标手势') : mouse.enabled ? (english ? 'Bind gesture' : '绑定此手势') : (english ? 'Enable & bind' : '开启手势并绑定')}</button>
        {/if}
        <button class="link" type="button" on:click={onEdit}>{english ? 'Edit gesture' : '编辑手势'}</button>
        <button class="link" type="button" on:click={onHotzones}>{english ? 'Hot corners' : '改用触发角'}</button>
      </div>
    </div>
    {#if status}<p class="status" role="status">{status}</p>{/if}
  </div>
  <div class="tune">
    <div class="heading"><h3>{english ? 'Response & size' : '响应与大小'}</h3>
      <button class="link" type="button" on:click={() => resetGroup(false)}>{english ? 'Reset' : '恢复默认'}</button>
    </div>
    <label class="hover-toggle">
      <span>{english ? 'Open on hover' : '悬停展开'}</span>
      <span class="mini-switch"><input type="checkbox" role="switch" checked={config.hoverToOpen}
        on:change={event => onChange({ ...config, hoverToOpen: event.currentTarget.checked })} /><span></span></span>
    </label>
    <label class="center-toggle" title={english ? 'Drag from the rim. The entire interior opens the window, including gaps in the icon.' : '最外圈可拖动，内部包括图案空白处都能展开窗口'}>
      <span>{english ? 'Ignore the outer rim' : '忽略最外圈'}</span>
      <span class="mini-switch"><input type="checkbox" role="switch" checked={config.centerOnly}
        on:change={event => onChange({ ...config, centerOnly: event.currentTarget.checked })} /><span></span></span>
    </label>
    <label class="center-toggle" title={english ? 'Move only the new or dragged icon' : '仅移动新收纳或刚拖动的图标'}>
      <span>{english ? 'Avoid overlap' : '自动避让'} <small>≥ 70%</small></span>
      <span class="mini-switch"><input type="checkbox" role="switch" checked={config.autoAvoid}
        on:change={event => onChange({ ...config, autoAvoid: event.currentTarget.checked })} /><span></span></span>
    </label>
    {#each speeds as speed (speed.key)}
      <label class="delay">
        <span>{speed.label}</span>
        <input type="range" aria-label={speed.label} min="0" max={speed.max} step="25" value={config[speed.key]}
          style:--fill={`${100 * config[speed.key] / speed.max}%`}
          on:input={(event) => onChange({ ...config, [speed.key]: event.currentTarget.valueAsNumber })} />
        <output>{config[speed.key]} <small>ms</small></output>
      </label>
    {/each}
    <div class="size">
      <span>{english ? 'Icon size' : '图标大小'}</span>
      <div class="segments" role="group" aria-label={english ? 'Icon size' : '图标大小'}>
        {#each [40, 44, 48] as size, index}
          <button type="button" aria-pressed={config.iconSize === size} title={`${size} px`} on:click={() => onChange({ ...config, iconSize: size })}>{(english ? ['S', 'M', 'L'] : ['小', '中', '大'])[index]}</button>
        {/each}
      </div>
    </div>
  </div>
  <div class="tune opacity-controls">
    <div class="heading">
      <h3>{english ? 'Opacity' : '不透明度'}</h3>
      <button class="link" type="button" on:click={() => resetGroup(true)}>{english ? 'Reset' : '恢复默认'}</button>
    </div>
    {#each opacityKeys as key, index}
      {@const label = (english ? ['Free icon', 'Docked icon', 'Open window'] : ['未吸附图标', '已吸附图标', '展开窗口'])[index]}
      {@const value = config[key]}
      <label class="opacity-row">
        <span>{label}</span>
        <input type="range" aria-label={label} aria-valuetext={`${value}%`} min="10" max="100" step="1" value={value}
          style:--fill={`${100 * (value - 10) / 90}%`}
          on:input={event => onChange({ ...config, [key]: event.currentTarget.valueAsNumber })} />
        <output>{value}<small>%</small></output>
      </label>
    {/each}
  </div>
  <div class="tips">
    <h3>{english ? 'Using the icon' : '使用悬浮图标'}</h3>
    <dl>
      <dt>{english ? 'Click' : '单击'}</dt><dd>{english ? 'Open and work until you switch away and leave.' : '展开并操作，切到别处并移开鼠标后收起。'}</dd>
      {#if config.hoverToOpen}<dt>{english ? 'Hover' : '悬停'}</dt><dd>{english ? 'Peek without taking focus.' : '只查看，不打断当前输入。'}</dd>{/if}
      <dt>{english ? 'Drag' : '拖动'}</dt><dd>{english ? 'The icon follows the window. Drag the icon to an edge to tuck it halfway.' : '图标跟随窗口移动，拖到屏幕边缘可半隐藏。'}</dd>
      <dt>{english ? 'Unstash' : '退出'}</dt><dd>{english ? 'The × restores the window without closing it.' : '点图标右上角的 × 解除收纳，不关闭应用。'}</dd>
      <dt>{english ? 'Right-click' : '右键'}</dt><dd>{english ? 'Restore this window or all windows.' : '恢复这个窗口，或一次恢复全部。'}</dd>
    </dl>
    <button class="restore" type="button" disabled={busy || !connected || !supported} on:click={restore}>{busy ? (english ? 'Restoring…' : '正在恢复…') : (english ? 'Restore all stashed windows' : '恢复全部收纳窗口')}</button>
    {#if result}<p role="status">{result === 'failed' ? (english ? 'Restore failed. Check the helper connection.' : '恢复失败，请检查助手连接。') : result.restored + result.skipped === 0 ? (english ? 'No windows are stashed.' : '当前没有收纳的窗口。') : (english ? `Restored ${result.restored}, skipped ${result.skipped}.` : `已恢复 ${result.restored} 个，跳过 ${result.skipped} 个。`)}</p>{/if}
  </div>
</section>
<style>
  .stash-panel { display: grid; gap: var(--settings-gap); color: var(--ink); container-type: inline-size; font-size: var(--fs-sm); }
  .stash-panel.off :is(.shortcut, .tune) { filter: grayscale(1); opacity: .7; }
  .inline-preview { display: none; }
  @media (max-width: 700px) { .inline-preview { display: block; } }
  .intro, .tune, .tips { padding: var(--settings-inset); background: var(--panel); border-radius: var(--radius-lg); }
  .tune > label + label, .size { border-top: 1px solid var(--line); }
  h3 { font-size: calc(var(--fs-md) + 1px); font-weight: 600; margin: 0; }
  p { margin: 7px 0 0; line-height: 1.6; color: var(--muted); }
  .status { font-size: var(--fs-xs); margin: 9px 1px 0; }
  .shortcut { padding-top: 12px; }
  .heading, .size, .keys, .actions, .segments { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .heading, .size { justify-content: space-between; }
  .heading { margin-bottom: 4px; }
  .hover-toggle, .center-toggle { display:flex; justify-content:space-between; align-items:center; min-height:40px; cursor:pointer; }
  .keys { font-size: var(--fs-sm); color: var(--muted); gap: 7px; }
  .keys b { color: var(--ink); font-weight: 600; overflow-wrap: anywhere; }
  .keys svg { color: var(--drawer-icon); }
  kbd { color: var(--ink); font: inherit; font-weight: 600; line-height: 1.45; background: var(--panel); border: 1px solid var(--line-strong); border-bottom-width: 2px; border-radius: 6px; padding: 4px 8px; white-space: nowrap; }
  .actions { margin-top: 10px; column-gap: 13px; }
  button { border: 0; color: var(--ink); background: transparent; padding: 0; font-size: var(--fs-sm); border-radius: 6px; transition: background var(--dur-fast) var(--ease-out), color var(--dur-fast) var(--ease-out); }
  button:disabled { opacity: .52; cursor: default; }
  .bind { color: white; background: var(--accent-strong); font-weight: 560; padding: 7px 11px; }
  .bind:enabled:hover { background: var(--accent); }
  .link { font-size: var(--fs-xs); color: var(--accent-soft); padding-block: 4px; }
  .link:hover { text-decoration: underline; text-underline-offset: 3px; }
  .attention { color: var(--amber); }
  .shortcut p { text-wrap: balance; }
  .bound { display: flex; align-items: center; gap: 6px; font-size: var(--fs-xs); }
  .bound.applied { color: var(--green); }
  .bound::before { content: ''; flex: 0 0 6px; height: 6px; border-radius: 100%; background: currentColor; }
  .delay, .opacity-row { display: grid; align-items: center; grid-template-columns: minmax(66px, auto) minmax(48px, 1fr) 58px; gap: 8px; min-height: 36px; }
  output { font-size: var(--fs-sm); font-variant-numeric: tabular-nums; text-align: right; }
  small { color: var(--muted); font-size: var(--fs-xs); }
  .tune input[type="range"] { width: 100%; min-width: 0; margin: 0; height: 22px; padding: 0; cursor: pointer; appearance: none; background: transparent; }
  .tune input[type="range"]::-webkit-slider-runnable-track { height: 4px; border-radius: 4px; background: linear-gradient(to right, var(--drawer-control) var(--fill), var(--track) var(--fill)); }
  .tune input[type="range"]::-webkit-slider-thumb { appearance: none; height: 14px; width: 14px; background: var(--drawer-control); border: 2px solid var(--panel); border-radius: 50%; box-shadow: 0 0 0 1px var(--accent-line), 0 1px 3px #0002; margin-top: -5px; }
  .size { padding-top: 8px; }
  .segments { gap: 2px; border-radius: 8px; padding: 3px; background: var(--raised); }
  .segments button { width: 43px; min-height: 25px; color: var(--muted); }
  .segments button:hover, .restore:enabled:hover { color: var(--ink); background: var(--hover-strong); }
  .segments button[aria-pressed="true"] { color: var(--drawer-icon); background: var(--chip-a); box-shadow: var(--shadow-raise); font-weight: 600; }
  dl { margin: 11px 0 16px; display: grid; grid-template-columns: auto minmax(0, 1fr); line-height: 1.6; gap: 8px 14px; }
  dd { margin: 0; color: var(--muted); }
  .restore { border: 1px solid var(--line-strong); width: 100%; min-height: 33px; }
  @container (max-width: 259px) { .delay, .opacity-row { grid-template-columns: auto minmax(0,1fr) auto; } .actions { column-gap: 9px; } }
</style>
