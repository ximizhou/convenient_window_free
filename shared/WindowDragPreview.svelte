<script lang="ts">
  import type { ModifierKey, MouseButton, WindowDragSettings } from '../apps/desktop/src/types';
  import { translator } from '../apps/desktop/src/i18n';

  export let config: WindowDragSettings;
  export let english = false;
  export let compact = false;

  const width = 1280, height = 720;
  const initial = { x: 320, y: 180, w: 640, h: 360 };
  const buttons: MouseButton[] = ['left', 'middle', 'right', 'x1', 'x2'];
  const clamp = (n: number, min: number, max: number) => Math.max(min, Math.min(max, n));
  let screen: HTMLDivElement;
  let target: HTMLButtonElement;
  let box = initial;
  type Action = 'move' | 'resize';
  let drag: {
    id: number; mode: Action; original: typeof initial; startX: number; startY: number;
    scaleX: number; scaleY: number; left: boolean; top: boolean;
  } | null = null;

  $: ui = translator(english ? 'en-US' : 'zh-CN');
  $: labels = { left: ui('leftButton'), right: ui('rightButton'), middle: ui('middleButton'), x1: ui('sideButton1'), x2: ui('sideButton2') };
  function chord(keys: ModifierKey[], button: string) {
    return [...keys.map(k => k[0].toUpperCase() + k.slice(1)), button].join(' + ');
  }
  function matches(event: PointerEvent, button: MouseButton, modifiers: ModifierKey[]) {
    return buttons[event.button] === button && event.altKey === modifiers.includes('alt')
      && event.ctrlKey === modifiers.includes('ctrl') && event.shiftKey === modifiers.includes('shift')
      && event.metaKey === modifiers.includes('win');
  }
  function begin(event: PointerEvent) {
    if (drag || !event.isPrimary) return;
    const plain = matches(event, 'left', []);
    const handle = plain && (event.target as Element).closest('.resize-handle');
    const mode = handle ? 'resize'
      : matches(event, config.moveButton, config.moveModifiers) ? 'move'
      : matches(event, config.resizeButton, config.resizeModifiers) ? 'resize'
      : plain ? 'move' : null;
    if (!mode) return;
    event.preventDefault();
    const bounds = screen.getBoundingClientRect();
    const rect = target.getBoundingClientRect();
    target.focus({ preventScroll: true });
    target.setPointerCapture(event.pointerId);
    drag = {
      id: event.pointerId, mode, original: box, startX: event.clientX, startY: event.clientY,
      scaleX: width / bounds.width, scaleY: height / bounds.height,
      left: !handle && event.clientX < rect.left + rect.width / 2,
      top: !handle && event.clientY < rect.top + rect.height / 2
    };
  }

  function update(original: typeof initial, mode: Action, dx: number, dy: number, left = false, top = false) {
    const { x, y, w, h } = original;
    if (mode === 'move') {
      box = { w, h, x: clamp(x + dx, 0, width - w), y: clamp(y + dy, 0, height - h) };
      return;
    }
    // The initial quadrant fixes the opposite corner for the whole gesture.
    const nextW = clamp(w + (left ? -dx : dx), 160, left ? x + w : width - x);
    const nextH = clamp(h + (top ? -dy : dy), 100, top ? y + h : height - y);
    box = { x: left ? x + w - nextW : x, y: top ? y + h - nextH : y, w: nextW, h: nextH };
  }
  function track(event: PointerEvent) {
    if (drag?.id !== event.pointerId) return;
    const { original, mode, startX, startY, scaleX, scaleY, left, top } = drag;
    update(original, mode, Math.round((event.clientX - startX) * scaleX), Math.round((event.clientY - startY) * scaleY), left, top);
  }
  function finish(event?: PointerEvent) {
    if (!drag || (event && drag.id !== event.pointerId)) return;
    if (event?.type === 'pointerup') track(event);
    else box = drag.original;
    const id = drag.id;
    drag = null;
    if (target.hasPointerCapture(id)) target.releasePointerCapture(id);
  }
  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && drag) {
      event.preventDefault();
      finish();
      return;
    }
    if (drag || event.altKey || event.metaKey || event.ctrlKey) return;
    const dx = event.key === 'ArrowLeft' ? -16 : event.key === 'ArrowRight' ? 16 : 0;
    const dy = event.key === 'ArrowUp' ? -16 : event.key === 'ArrowDown' ? 16 : 0;
    if (!dx && !dy) return;
    event.preventDefault();
    update(box, event.shiftKey ? 'resize' : 'move', dx, dy);
  }
</script>

<svelte:window on:blur={() => finish()} />

<div class="drag-preview" class:compact data-mode={drag?.mode ?? 'idle'}>
  <div class="monitor">
    <div class="drag-screen" bind:this={screen}>
      <button type="button" class="drag-window" bind:this={target} class:resizing={drag?.mode === 'resize'}
        aria-label={english ? 'Preview window. Arrow keys move, Shift and arrows resize.' : '预览窗口，方向键移动，Shift 加方向键缩放'}
        style:translate={`${box.x / box.w * 100}% ${box.y / box.h * 100}%`}
        style:width={box.w / width * 100 + '%'} style:height={box.h / height * 100 + '%'}
        on:pointerdown={begin} on:pointermove={track} on:pointerup={finish}
        on:pointercancel={finish} on:lostpointercapture={finish} on:keydown={keydown}
        on:contextmenu|preventDefault on:auxclick|preventDefault>
        <span class="bar" aria-hidden="true"><i></i><i></i><i></i></span>
        <svg class="movement" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
          {#if drag?.mode === 'resize'}
            <path d="M15 3h6v6M3 15v6h6M21 3 3 21"/>
          {:else}
            <path d="M12 2v20M2 12h20M8 6l4-4 4 4M8 18l4 4 4-4M6 8l-4 4 4 4M18 8l4 4-4 4"/>
          {/if}
        </svg>
        <span class="resize-handle" aria-hidden="true"></span>
      </button>
    </div>
    <div class="drag-values">
      <span>X {box.x} · Y {box.y}</span>
      <span>{box.w} × {box.h}</span>
      <button class="drag-reset" type="button" on:click={() => { finish(); box = initial; }}
        aria-label={english ? 'Reset preview' : '重置预览'} title={english ? 'Reset preview' : '重置预览'}>
        <svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 11a9 9 0 1 1 2.8 7.5M3 4v7h7" />
        </svg>
      </button>
    </div>
  </div>
  <div class="bindings">
    <span class:active={drag?.mode === 'move'}>{ui('move')} <kbd>{chord(config.moveModifiers, labels[config.moveButton])}</kbd></span>
    <span class:active={drag?.mode === 'resize'}>{ui('resize')} <kbd>{chord(config.resizeModifiers, labels[config.resizeButton])}</kbd></span>
  </div>
</div>
<style>
  .drag-preview {
    display: grid; align-content: center; justify-items: center; gap: 16px;
    min-height: 0; min-width: 0; padding: 0 4%; font-size: var(--fs-sm); color: var(--muted);
  }
  .monitor {
    box-sizing: border-box; width: min(100%, 680px, 75vh); padding: 5px 5px 0;
    border-radius: 14px; background: var(--panel); border: 1px solid var(--line-strong); box-shadow: var(--shadow-raise);
  }
  .drag-screen {
    position: relative; aspect-ratio: 16 / 9; border-radius: 9px; overflow: hidden;
    background: linear-gradient(var(--grid-line) 1px, transparent 1px) center / 5% 8.889%,
      linear-gradient(90deg,var(--grid-line) 1px,transparent 1px) center / 5% 8.889%,
      radial-gradient(ellipse at 50% 25%, var(--accent-bg), transparent 80%), linear-gradient(153deg,var(--screen-a),var(--screen-b));
  }
  .drag-window {
    position: absolute; left: 0; top: 0; padding: 0; border-radius: 7px; border: 1px solid var(--accent-line); overflow: hidden;
    color: var(--accent-soft); background: var(--panel); box-shadow: var(--shadow-raise); box-sizing: border-box;
    touch-action: none; user-select: none; cursor: grab; transition: border-color var(--dur-fast);
  }
  .drag-window:is(:hover,:focus-visible,:active) { border-color: var(--accent); }
  .drag-window:active { cursor: grabbing; }
  .drag-window.resizing, .resize-handle { cursor: nwse-resize; }
  .bar {
    position: absolute; inset: 0 0 auto; height: min(20%, 24px); display: flex; align-items: center;
    gap: 4px; padding-inline: 7px; background: var(--accent-bg); overflow: hidden;
  }
  i { width: 5px; height: 5px; border-radius: 50%; background: currentColor; opacity: .7; }
  .movement { position: absolute; left: 50%; top: 57%; transform: translate(-50%, -50%); width: min(26%, 28px); height: 42%; }
  .resize-handle { position: absolute; width: 22px; height: 22px; right: 0; bottom: 0; }
  .resize-handle::after {
    content: ''; position: absolute; right: 4px; bottom: 4px; width: 11px; height: 11px;
    background: linear-gradient(135deg, transparent 42%, currentColor 43% 53%, transparent 54% 69%, currentColor 70% 80%, transparent 81%);
  }
  .drag-values, .bindings, .bindings span { display: flex; align-items: center; flex-wrap: wrap; gap: 5px 12px; }
  .drag-values { min-height: 32px; padding-left: 5px; font-variant-numeric: tabular-nums; font-size: var(--fs-xs); }
  .drag-reset { margin-left: auto; padding: 6px; display: grid; border: 0; border-radius: 6px; background: none; color: inherit; }
  .drag-reset:hover { background: var(--hover); color: var(--accent-soft); }
  .bindings, .bindings span { justify-content: center; }
  .bindings span { column-gap: 6px; }
  kbd { transition: background-color var(--dur-fast), border-color var(--dur-fast), color var(--dur-fast); font: inherit; padding: 3px 7px; background: var(--panel); border: 1px solid var(--line-strong); border-bottom-width: 2px; border-radius: 5px; }
  .active kbd { color: var(--accent-soft); background: var(--accent-bg); border-color: var(--accent-line); }
  .compact { padding: 0; gap: 9px; font-size: var(--fs-xs); }
  .compact .monitor { max-width: 360px; }
  @media (prefers-reduced-motion: reduce) { .drag-window { transition: none; } }
</style>
