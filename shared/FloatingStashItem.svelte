<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { FloatingStashSettings } from './floating-stash';

  export let config: FloatingStashSettings;
  export let english = false;
  export let compact = false;

  export let number: number;
  export let width: number;
  export let height: number;
  export let sibling: { x: number; y: number; released: boolean };
  export let report: (position: typeof sibling) => void;
  export let state: 'icon' | 'peek' | 'active' | 'released' = 'icon';
  export let activate: () => void;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let inside = false;

  let noteX = .5, noteY = .5;
  let anchor: { x: number; y: number } | null = null;
  let edge: 'left' | 'right' | 'top' | 'bottom' | null = null;
  let drag: { id: number; x: number; y: number; ix: number; iy: number; left: number; top: number; note: boolean; moved: boolean } | null = null;
  let ignoreClick = false;
  const clamp = (v: number, max: number) => Math.max(0, Math.min(v, max));
  $: icon = config.iconSize;
  $: w = Math.min(compact ? 222 : 320, Math.max(icon, width - 48));
  $: h = Math.min(compact ? 104 : 187, Math.max(icon, height - 24));
  $: homeLeft = noteX * (width - w);
  $: homeTop = noteY * (height - h);
  $: ix = anchor ? anchor.x * (width - icon) : homeLeft + 12 + (number - 1) * (icon + 14);
  $: iy = anchor ? anchor.y * (height - icon) : homeTop + 12;
  $: nearHome = state === 'released' || (ix + icon / 2 >= homeLeft && ix + icon / 2 < homeLeft + w
    && iy + icon / 2 >= homeTop && iy + icon / 2 < homeTop + h);
  $: left = nearHome ? homeLeft : clamp(ix + (icon - w) / 2, width - w);
  $: top = nearHome ? homeTop : clamp(iy - icon / 2, height - h);
  $: report({ x: ix, y: iy, released: state === 'released' });
  $: title = number === 1 ? (english ? 'A weekend by the lake' : '周末去湖边') : (english ? 'Shopping list' : '采购清单');
  $: opacity = state === 'released' ? 100 : state === 'icon' ? config.iconOpacity : config.windowOpacity;
  // Match the native threshold on pointer release, not during the drag.
  function avoidSibling() {
    if (!config.autoAvoid || sibling.released || !anchor) return;
    const x = anchor.x * (width - icon), y = anchor.y * (height - icon);
    const dx = Math.max(0, icon - Math.abs(x - sibling.x));
    const dy = Math.max(0, icon - Math.abs(y - sibling.y));
    if (dx * dy * 10 < icon * icon * 7) return;
    const gap = icon + 6;
    const choices = [[sibling.x - gap, y], [sibling.x + gap, y], [x, sibling.y - gap], [x, sibling.y + gap]]
      .filter(([l, t]) => l >= 0 && t >= 0 && l <= width - icon && t <= height - icon);
    const score = ([l, t]: number[]) => {
      const keepsEdge = !edge || (edge === 'left' || edge === 'right' ? l === x : t === y);
      return (keepsEdge ? 0 : width ** 2 + height ** 2) + (x - l) ** 2 + (y - t) ** 2;
    };
    const best = choices.sort((a, b) => score(a) - score(b) || a[1] - b[1] || a[0] - b[0])[0];
    if (!best) return;
    if (edge && (edge === 'left' || edge === 'right' ? best[0] !== x : best[1] !== y)) edge = null;
    anchor = { x: best[0] / (width - icon), y: best[1] / (height - icon) };
  }
  $: if (!config.hoverToOpen && state === 'icon') clear();

  function clear() { clearTimeout(timer); timer = undefined; }
  onDestroy(clear);
  function opensHere(target: EventTarget | null) {
    return !config.centerOnly || (target instanceof Element && target.matches('.tile-interior'));
  }
  function enter(e: PointerEvent) {
    inside = true;
    if (state !== 'icon' || !config.hoverToOpen || drag || !opensHere(e.target)) {
      clear();
      return;
    }
    if (timer === undefined) timer = setTimeout(() => {
      timer = undefined;
      if (inside && config.hoverToOpen && !drag && state === 'icon') { activate(); state = 'peek'; }
    }, config.hoverDelayMs);
  }
  function leave() {
    clear(); inside = false;
    if (state === 'peek' && !drag) timer = setTimeout(() => {
      timer = undefined;
      state = 'icon';
    }, config.leaveDelayMs);
  }
  function click(e: MouseEvent) {
    clear();
    if (ignoreClick) { ignoreClick = false; return; }
    if (state === 'icon' && e.detail !== 0) {
      const hit = document.elementFromPoint(e.clientX, e.clientY);
      if (!(e.currentTarget as HTMLElement).contains(hit) || !opensHere(hit)) return;
    }
    if (state !== 'released') { activate(); state = 'active'; }
  }
  function release() {
    activate(); clear(); inside = false; state = 'released';
    anchor = null; edge = null;
  }
  function blur() {
    if (state !== 'active') return;
    state = 'peek';
    if (!inside) leave();
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    activate(); clear(); ignoreClick = false;
    const note = state !== 'icon';
    if (!note) ignoreClick = !opensHere(e.target);
    if (note && !(e.target as HTMLElement).closest('.note-bar')) return;
    if (state === 'peek') state = 'active';
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, ix, iy, left, top, note, moved: false };
  }
  function move(e: PointerEvent) {
    if (!drag && state === 'icon') enter(e);
    if (!drag || e.pointerId !== drag.id || width <= w || height <= h) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (!drag.moved && Math.max(Math.abs(dx), Math.abs(dy)) < 4) return;
    drag.moved = true;
    edge = null;
    let x = clamp(drag.ix + dx, width - icon), y = clamp(drag.iy + dy, height - icon);
    if (drag.note) {
      const l = clamp(drag.left + dx, width - w), t = clamp(drag.top + dy, height - h);
      noteX = l / (width - w); noteY = t / (height - h);
      x = l + clamp(drag.ix - drag.left, w - icon);
      y = t + clamp(drag.iy - drag.top, h - icon);
    }
    anchor = { x: x / (width - icon), y: y / (height - icon) };
  }
  function up(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    if (drag.moved && !drag.note && anchor) {
      const distances = [ix, width - icon - ix, iy, height - icon - iy];
      const nearest = Math.min(...distances);
      if (nearest <= 0) {
        edge = (['left', 'right', 'top', 'bottom'] as const)[distances.indexOf(nearest)];
        if (edge === 'left' || edge === 'right') anchor.x = edge === 'left' ? 0 : 1;
        else anchor.y = edge === 'top' ? 0 : 1;
      }
    }
    if (drag.moved) avoidSibling();
    ignoreClick ||= drag.moved; drag = null;
  }
</script>

    <div class="sample-slot" class:front={state === 'active' || state === 'peek' || drag !== null} class:stashed={state === 'icon'} data-edge={state === 'icon' ? edge : null}
      style:--opacity={opacity / 100} style:--docked={config.dockedOpacity / 100}
      style:--size={`${icon}px`} style:--w={`${w}px`} style:--h={`${h}px`}
      style:translate={`${state === 'icon' ? ix : left}px ${state === 'icon' ? iy : top}px`}>
    <button type="button" class="sample" class:expanded={state !== 'icon'} class:using={state === 'active'} class:moving={drag?.moved}
      aria-label={title} title={state === 'icon' ? title : undefined} aria-expanded={state !== 'icon'}
      on:pointerenter={enter} on:pointerleave={leave} on:pointerdown={down} on:pointermove={move}
      on:pointerup={up} on:pointercancel={up} on:click={click} on:blur={blur}
      on:keydown={(e) => { if (e.key === 'Escape' && state !== 'released') { e.stopPropagation(); clear(); state = 'icon'; } else ignoreClick = false; }}>
      {#if state === 'icon'}
        <span class="tile-interior" aria-hidden="true"></span>
        <svg viewBox="0 0 36 36" aria-hidden="true" class="note-icon"><path fill="#ffbf49" d="M4 8a4 4 0 0 1 4-4h20a4 4 0 0 1 4 4v14L22 32H8a4 4 0 0 1-4-4Z"/><path fill="#fff6cf" d="M4 12h28v10L22 32H8a4 4 0 0 1-4-4Z"/><path fill="#ef9d25" d="M22 32v-6a4 4 0 0 1 4-4h6Z"/><path d="M10 17h16m-16 5h8" stroke="#c68f40" stroke-width="1.8" stroke-linecap="round"/></svg>
        {#if !sibling.released}<span class="ordinal" aria-hidden="true">{number}</span>{/if}
      {:else}
        <span class="note" style:transform-origin={`${ix + icon / 2 - left}px ${iy + icon / 2 - top}px`}>
          <span class="note-bar"><i></i>{english ? 'Notes' : '便签'}<b>···</b></span>
          <strong>{title}</strong>
          <span class="line done">{number === 1 ? (english ? 'Plan a walking route' : '选好徒步路线') : (english ? 'Coffee beans' : '咖啡豆')}</span>
          <span class="line">{number === 1 ? (english ? 'Pack the camera and coffee' : '带上相机和咖啡') : (english ? 'Fresh fruit' : '新鲜水果')}</span>
        </span>
      {/if}
    </button>
    {#if state === 'icon'}
      <button class="unstash" type="button" aria-label={english ? 'Unstash note' : '解除便签收纳'}
        title={english ? 'Unstash note' : '解除收纳，不关闭便签'} on:pointerenter={clear} on:click={release}>×</button>
    {/if}
    </div>
<style>
  .sample-slot { position: absolute; left: 0; top: 0; opacity: var(--opacity); }
  .sample-slot.stashed { z-index: 1; }
  .sample-slot.front { z-index: 2; }
  .sample-slot[data-edge] { transition: opacity var(--dur-fast) var(--ease-out), transform var(--dur-fast) var(--ease-out); }
  .sample-slot[data-edge]:not(:hover, :has(:focus-visible)) { opacity: var(--docked); transition-duration: var(--dur-base); }
  .ordinal { position: absolute; bottom: 9%; left: 10%; background: #425267; color: white; font: 600 10px/14px system-ui; width: 14px; border-radius: 50%; pointer-events: none; }
  [data-edge="left"] .ordinal { left: auto; right: 10%; }
  [data-edge="bottom"] .ordinal { top: 9%; bottom: auto; }
  @media (prefers-reduced-motion: reduce) { .sample-slot[data-edge] { transition: none; } }
  .sample-slot[data-edge="left"] { transform: translateX(-50%); }
  .sample-slot[data-edge="right"] { transform: translateX(50%); }
  .sample-slot[data-edge="top"] { transform: translateY(-50%); }
  .sample-slot[data-edge="bottom"] { transform: translateY(50%); }
  .sample-slot[data-edge]:is(:hover, :has(:focus-visible)) { transform: none; }
  .sample-slot[data-edge]:not(:hover, :has(:focus-visible)) .unstash { opacity: 0; pointer-events: none; }
  .unstash { transition: opacity var(--dur-fast) var(--ease-out), background-color var(--dur-fast); position: absolute; top: 0; right: 0; width: 40%; aspect-ratio: 1; padding: 0; border: 1.5px solid white; border-radius: 50%; color: white; background: #425267; font: 600 13px/1 Arial, sans-serif; display: grid; place-items: center; cursor: pointer; }
  .unstash:hover, .unstash:focus-visible { background: #25384c; }
  .sample { padding: 0; border: 0; background: none; width: var(--size); height: var(--size); border-radius: 28%; display: grid; place-items: center; touch-action: none; user-select: none; }
  .sample:not(.expanded) { position: relative; background: #fffefb; box-shadow: 0 3px 8px #18335640, 0 1px 2px #1e305329, inset 0 0 0 1px #0000000b; cursor: grab; }
  .sample:not(.expanded):hover { box-shadow: 0 4px 12px #1833564f, 0 0 0 3px #ffffff5c; }
  .sample.moving { cursor: grabbing; }
  .sample.moving .note, .sample.moving .note-icon { animation: none; }
  .sample:focus-visible { outline: 2px solid white; outline-offset: 3px; }
  .note-icon { width: 80%; height: 80%; animation: appear var(--dur-fast) var(--ease-out); }
  /* Match the native tile's 7% drag rim, including gaps in the artwork. */
  .tile-interior { position: absolute; inset: 7%; border-radius: 14%; }
  .note-icon { pointer-events: none; }
  .expanded { width: var(--w); height: var(--h); border-radius: 10px; }
  .note { width: 100%; height: 100%; background: var(--panel); border-radius: inherit; overflow: hidden; text-align: left; box-shadow: 0 7px 26px #122b4e42, 0 0 0 1px #0001; color: var(--ink); animation: appear var(--dur-base) var(--ease-out); }
  .using .note { outline: 2px solid var(--accent-soft); }
  .note-bar { display: flex; align-items: center; gap: 7px; padding: 10px 14px; font-size: 12px; color: var(--muted); background: var(--raised); cursor: move; }
  .note-bar i { width: 12px; height: 12px; background: linear-gradient(#ffbd41 32%, #ffe694 32%); border-radius: 3px; }
  .note-bar b { margin-left: auto; letter-spacing: 2px; }
  .note strong { display: block; padding: 18px 18px 9px; font-weight: 640; font-size: 16px; }
  .line { display: flex; align-items: center; font-size: 13px; line-height: 2; padding-inline: 18px; gap: 8px; }
  .line::before { content: ''; width: 11px; height: 11px; border-radius: 50%; border: 1px solid var(--muted); }
  .line.done { color: var(--muted); text-decoration: line-through; }
  .line.done::before { border-color: var(--accent); background: var(--accent); box-shadow: inset 0 0 0 2px var(--panel); }
  :global(.peek-demo.compact) .note-bar { padding: 5px 10px; }
  :global(.peek-demo.compact) .note strong { padding: 5px 10px 2px; font-size: 13px; }
  :global(.peek-demo.compact) .line { padding-inline: 10px; font-size: 11px; line-height: 1.75; }
  @keyframes appear { from { opacity: .55; transform: scale(.955); } to { opacity: 1; transform: scale(1); } }
  @media (prefers-reduced-motion: reduce) { .note, .note-icon { animation: none; } }
</style>
