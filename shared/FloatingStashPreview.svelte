<script lang="ts">
  import FloatingStashItem from './FloatingStashItem.svelte';
  import type { FloatingStashSettings } from './floating-stash';
  export let config: FloatingStashSettings;
  export let english = false;
  export let compact = false;
  let width = 0, height = 0;
  let current = 0;
  type State = 'icon' | 'peek' | 'active' | 'released';
  let states: State[] = ['icon', 'icon'];
  let positions = [0, 1].map(() => ({ x: 0, y: 0, released: false }));
  $: state = states[current];
  $: caption = state === 'active' ? (english ? 'Notes · Active' : '便签 · 操作中')
    : state === 'peek' ? (english ? 'Notes · Preview' : '便签 · 临时查看')
    : state === 'released' ? (english ? 'Notes · Unstashed' : '便签 · 已解除收纳')
    : config.hoverToOpen ? (english ? 'Notes · Open on hover' : '便签 · 悬停展开')
    : (english ? 'Notes · Click to open' : '便签 · 单击展开');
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
    {#if states.every(value => value === 'icon')}<span class="preview-label">{english ? 'Interactive preview' : '交互预览'}</span>{/if}
    {#each [0, 1] as index}
      <FloatingStashItem {config} {english} {compact} {width} {height} number={index+1}
        bind:state={states[index]} sibling={positions[1-index]}
        report={position => positions[index] = position}
        activate={() => current = index} />
    {/each}
  </div>
  <span class="caption">{caption}{#if states.includes('released')}<button class="again" type="button" on:click={() => states = states.map(s => s === 'released' ? 'icon' : s)}>{english ? 'Stash again' : '重新收纳'}</button>{/if}</span>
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
  .compact { padding: 0; gap: 8px; }
  .compact .landscape { aspect-ratio: auto; height: 142px; max-height: none; border-radius: 10px; box-shadow: none; }
  .compact .preview-label { top: 8px; right: 10px; }
  .compact .caption { font-size: 11px; }
</style>
