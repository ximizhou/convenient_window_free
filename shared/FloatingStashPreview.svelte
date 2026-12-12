<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { FloatingStashSettings } from './floating-stash';

  export let config: FloatingStashSettings;
  export let english = false;
  export let compact = false;

  let state: 'icon' | 'peek' | 'active' | 'released' = 'icon';
  let timer: ReturnType<typeof setTimeout> | undefined;
  let inside = false;
  let width = 0, height = 0;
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
  $: ix = anchor ? anchor.x * (width - icon) : homeLeft + 12;
  $: iy = anchor ? anchor.y * (height - icon) : homeTop + 12;
  $: nearHome = state === 'released' || (ix + icon / 2 >= homeLeft && ix + icon / 2 < homeLeft + w
    && iy + icon / 2 >= homeTop && iy + icon / 2 < homeTop + h);
  $: left = nearHome ? homeLeft : clamp(ix + (icon - w) / 2, width - w);
  $: top = nearHome ? homeTop : clamp(iy - icon / 2, height - h);
  $: caption = state === 'active' ? (english ? 'Notes · Active' : '便签 · 操作中')
    : state === 'peek' ? (english ? 'Notes · Preview' : '便签 · 临时查看')
    : state === 'released' ? (english ? 'Notes · Unstashed' : '便签 · 已解除收纳')
    : config.hoverToOpen ? (english ? 'Notes · Open on hover' : '便签 · 悬停展开')
    : (english ? 'Notes · Click to open' : '便签 · 单击展开');
  $: if (!config.hoverToOpen && state === 'icon') clear();

  function clear() { clearTimeout(timer); timer = undefined; }
  onDestroy(clear);
  function opensHere(target: EventTarget | null) {
    return !config.centerOnly || (target instanceof Element && target.matches('.note-icon path'));
  }
  function enter(e: PointerEvent) {
    inside = true;
    if (state !== 'icon' || !config.hoverToOpen || drag || !opensHere(e.target)) {
      clear();
      return;
    }
    if (timer === undefined) timer = setTimeout(() => {
      timer = undefined;
      if (inside && config.hoverToOpen && !drag && state === 'icon') state = 'peek';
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
    if (state !== 'released') state = 'active';
  }
  function release() {
    clear(); inside = false; state = 'released';
    anchor = null; edge = null;
  }
  function blur() {
    if (state !== 'active') return;
    state = 'peek';
    if (!inside) leave();
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    clear(); ignoreClick = false;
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
    ignoreClick ||= drag.moved; drag = null;
  }
</script>

<div class="peek-demo" class:compact>
  <div class="landscape" bind:clientWidth={width} bind:clientHeight={height}>
    <svg class="scenery" aria-hidden="true" viewBox="0 0 640 420" preserveAspectRatio="xMidYMid slice">
      <circle cx="176" cy="125" r="39" fill="var(--sun)" />
      <path fill="var(--far)" d="M0 207Q56 199 91 174T165 173Q212 205 242 188T352 145Q403 119 455 145T561 149Q608 133 640 113V420H0Z"/>
      <path fill="var(--ridge)" d="M0 198Q67 162 142 209T263 233Q308 211 359 194T481 205Q534 230 640 165V420H0Z"/>
      <path fill="var(--lake)" d="M0 253Q125 235 248 252T461 249T640 245V420H0Z"/>
      <path fill="none" stroke="var(--sun)" stroke-width="3" stroke-linecap="round" opacity=".5" d="M136 263h86m-64 11h46m-60 14h32m-10 17h36m-83-23h8m92-3h12" />
      <path fill="var(--hill)" d="M0 219Q64 235 104 274T230 334Q288 347 349 343T499 298Q580 267 640 271V420H0Z"/>
      <path fill="var(--near)" d="M0 293Q95 297 169 343T312 375Q377 370 453 341T640 324V420H0Z"/>
      <path d="m225 91q7-1 11 4 2-6 9-7m10-15q4-1 8 3 1-4 6-5" stroke="var(--ridge)" stroke-width="2.5" stroke-linecap="round" fill="none"/>
    </svg>
    {#if state === 'icon'}<span class="preview-label">{english ? 'Interactive preview' : '交互预览'}</span>{/if}
    <div class="sample-slot" data-edge={state === 'icon' ? edge : null}
      style:opacity={(state === 'released' ? 100 : state !== 'icon' ? config.windowOpacity : edge ? config.dockedOpacity : config.iconOpacity) / 100}
      style:--size={`${icon}px`} style:--w={`${w}px`} style:--h={`${h}px`}
      style:left={`${state === 'icon' ? ix : left}px`} style:top={`${state === 'icon' ? iy : top}px`}>
    <button type="button" class="sample" class:expanded={state !== 'icon'} class:using={state === 'active'} class:moving={drag?.moved}
      aria-label={english ? 'Preview floating note' : '体验便签收纳'} aria-expanded={state !== 'icon'}
      on:pointerenter={enter} on:pointerleave={leave} on:pointerdown={down} on:pointermove={move}
      on:pointerup={up} on:pointercancel={up} on:click={click} on:blur={blur}
      on:keydown={(e) => { if (e.key === 'Escape' && state !== 'released') { e.stopPropagation(); clear(); state = 'icon'; } else ignoreClick = false; }}>
      {#if state === 'icon'}
        <svg viewBox="0 0 36 36" aria-hidden="true" class="note-icon"><path fill="#ffbf49" d="M4 8a4 4 0 0 1 4-4h20a4 4 0 0 1 4 4v14L22 32H8a4 4 0 0 1-4-4Z"/><path fill="#fff6cf" d="M4 12h28v10L22 32H8a4 4 0 0 1-4-4Z"/><path fill="#ef9d25" d="M22 32v-6a4 4 0 0 1 4-4h6Z"/><path d="M10 17h16m-16 5h8" stroke="#c68f40" stroke-width="1.8" stroke-linecap="round"/></svg>
      {:else}
        <span class="note" style:transform-origin={`${ix + icon / 2 - left}px ${iy + icon / 2 - top}px`}>
          <span class="note-bar"><i></i>{english ? 'Notes' : '便签'}<b>···</b></span>
          <strong>{english ? 'A weekend by the lake' : '周末去湖边'}</strong>
          <span class="line done">{english ? 'Plan a walking route' : '选好徒步路线'}</span>
          <span class="line">{english ? 'Pack the camera and coffee' : '带上相机和咖啡'}</span>
        </span>
      {/if}
    </button>
    {#if state === 'icon'}
      <button class="unstash" type="button" aria-label={english ? 'Unstash note' : '解除便签收纳'}
        title={english ? 'Unstash note' : '解除收纳，不关闭便签'} on:pointerenter={clear} on:click={release}>×</button>
    {/if}
    </div>
  </div>
  <span class="caption">{caption}{#if state === 'released'}<button class="again" type="button" on:click={() => state = 'icon'}>{english ? 'Stash again' : '重新收纳'}</button>{/if}</span>
</div>
<style>
  .peek-demo { display: grid; align-content: center; justify-items: center; gap: 20px; min-height: 0; min-width: 0; padding: 0 5%; }
  .landscape {
    --sky: #a9d1ed; --mist: #ffdfbd; --sun: #fff8dd; --far: #abbacf; --ridge: #839bb5;
    --lake: #c9dfe2; --hill: #588494; --near: #386577;
    width: min(100%, 680px); aspect-ratio: 1.72; position: relative; max-height: 48vh;
    overflow: hidden; border-radius: 16px; background: linear-gradient(179deg, var(--sky), var(--mist) 53%);
    box-shadow: 0 16px 44px -20px #152e4e60, 0 0 0 1px var(--line);
  }
  :global(:root:not([data-theme="light"])) .landscape {
    --sky: #162348; --mist: #957eab; --sun: #f7e3be; --far: #6a6e9e; --ridge: #4c5b87;
    --lake: #687da5; --hill: #304769; --near: #1c3451;
  }
  .scenery { width: 100%; height: 100%; position: absolute; inset: 0; pointer-events: none; }
  .preview-label { position: absolute; top: 14px; right: 16px; font-size: var(--fs-xs); color: #203e5c; font-weight: 600; pointer-events: none; }
  :global(:root:not([data-theme="light"])) .preview-label { color: #dbe3ff; }
  .caption { color: var(--muted); font-size: var(--fs-sm); text-align: center; }
  .again { color: var(--accent-soft); background: none; border: 0; padding: 0 0 0 10px; font: inherit; }
  .sample-slot { position: absolute; }
  .sample-slot[data-edge="left"] { transform: translateX(-50%); }
  .sample-slot[data-edge="right"] { transform: translateX(50%); }
  .sample-slot[data-edge="top"] { transform: translateY(-50%); }
  .sample-slot[data-edge="bottom"] { transform: translateY(50%); }
  .sample-slot[data-edge]:is(:hover, :has(:focus-visible)) { transform: none; }
  .sample-slot[data-edge]:not(:hover, :has(:focus-visible)) .unstash { opacity: 0; pointer-events: none; }
  .unstash { position: absolute; top: 0; right: 0; width: 40%; aspect-ratio: 1; padding: 0; border: 1.5px solid white; border-radius: 50%; color: white; background: #425267; font: 600 13px/1 Arial, sans-serif; display: grid; place-items: center; cursor: pointer; }
  .unstash:hover, .unstash:focus-visible { background: #25384c; }
  .sample { padding: 0; border: 0; background: none; width: var(--size); height: var(--size); border-radius: 28%; display: grid; place-items: center; touch-action: none; user-select: none; }
  .sample:not(.expanded) { background: #fffefb; box-shadow: 0 3px 8px #18335640, 0 1px 2px #1e305329, inset 0 0 0 1px #0000000b; cursor: grab; }
  .sample:not(.expanded):hover { box-shadow: 0 4px 12px #1833564f, 0 0 0 3px #ffffff5c; }
  .sample.moving { cursor: grabbing; }
  .sample:focus-visible { outline: 2px solid white; outline-offset: 3px; }
  .note-icon { width: 80%; height: 80%; animation: appear .11s ease-out; }
  .note-icon path { pointer-events: visiblePainted; }
  .expanded { width: var(--w); height: var(--h); border-radius: 10px; }
  .note { width: 100%; height: 100%; background: var(--panel); border-radius: inherit; overflow: hidden; text-align: left; box-shadow: 0 7px 26px #122b4e42, 0 0 0 1px #0001; color: var(--ink); animation: appear .125s cubic-bezier(.15,.8,.25,1); }
  .using .note { outline: 2px solid var(--accent-soft); }
  .note-bar { display: flex; align-items: center; gap: 7px; padding: 10px 14px; font-size: 12px; color: var(--muted); background: var(--raised); cursor: move; }
  .note-bar i { width: 12px; height: 12px; background: linear-gradient(#ffbd41 32%, #ffe694 32%); border-radius: 3px; }
  .note-bar b { margin-left: auto; letter-spacing: 2px; }
  .note strong { display: block; padding: 18px 18px 9px; font-weight: 640; font-size: 16px; }
  .line { display: flex; align-items: center; font-size: 13px; line-height: 2; padding-inline: 18px; gap: 8px; }
  .line::before { content: ''; width: 11px; height: 11px; border-radius: 50%; border: 1px solid var(--muted); }
  .line.done { color: var(--muted); text-decoration: line-through; }
  .line.done::before { border-color: var(--accent); background: var(--accent); box-shadow: inset 0 0 0 2px var(--panel); }
  .compact { padding: 0; gap: 8px; }
  .compact .landscape { aspect-ratio: auto; height: 142px; max-height: none; border-radius: 10px; box-shadow: none; }
  .compact .note-bar { padding: 5px 10px; }
  .compact .note strong { padding: 5px 10px 2px; font-size: 13px; }
  .compact .line { padding-inline: 10px; font-size: 11px; line-height: 1.75; }
  .compact .preview-label { top: 8px; right: 10px; }
  .compact .caption { font-size: 11px; }
  @keyframes appear { from { opacity: .55; transform: scale(.955); } to { opacity: 1; transform: scale(1); } }
  @media (prefers-reduced-motion: reduce) { .note, .note-icon { animation: none; } }
</style>
