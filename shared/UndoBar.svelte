<script lang="ts">
  import { onMount } from 'svelte';
  import { changed, surface } from './motion';
  import { dismissUndo, listenUndo, performUndo, type Notice } from './undo';
  export let english: boolean;
  export let hold: () => (() => void) | undefined;
  let notice: Notice | null = null;
  onMount(() => listenUndo(value => notice = value, hold));
</script>

{#if notice}
  <div class="undo-bar" role="status" transition:surface={'undo'}>
    <span use:changed={notice.en}>{english ? notice.en : notice.zh}</span>
    {#if !notice.failed}<button type="button" disabled={notice.busy} on:click={performUndo}>{english ? 'Undo' : '撤销'}</button>{/if}
    <button class="dismiss" type="button" aria-label={english ? 'Dismiss' : '关闭提示'} on:click={dismissUndo}>×</button>
  </div>
{/if}

<style>
  .undo-bar { position: fixed; z-index: 120; left: 50%; transform: translateX(-50%); bottom: 64px; width: max-content; max-width: calc(100% - 24px); display: flex; align-items: center; gap: 10px; padding: 6px 8px 6px 14px; border-radius: 10px; border: 1px solid var(--line); background: var(--panel); color: var(--ink); box-shadow: 0 6px 24px #0002; font-size: var(--fs-sm); }
  span { overflow-wrap: anywhere; }
  button { flex-shrink: 0; color: var(--accent-soft); border: 0; background: none; padding: 6px; font: inherit; font-weight: 600; }
  button:hover { background: var(--raised); }
  .dismiss { color: var(--muted); font-size: 18px; line-height: 1; }
</style>
