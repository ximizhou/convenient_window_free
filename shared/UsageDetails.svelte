<script lang="ts">
  import { changed, reorder } from './motion';
  import { legacyUsageCount, usageActions, usageCount, usageSavings, type UsageModel } from "./usage";
  import { usageCopy, usageDuration } from "./usage-copy";

  export let model: UsageModel;
  export let english: boolean;
  let entries: HTMLElement;

  $: t = usageCopy(english);
  $: format = (value: number) => value.toLocaleString(t.locale);
  $: history = $model.history;
  $: rows = history ? usageActions.map(action => ({
    action,
    count: usageCount(history.counts, action),
    legacy: legacyUsageCount(history.counts, action),
    seconds: usageSavings(history.counts, $model.rates, action).seconds,
  })) : [];
  $: hasLegacyRecords = rows.some(row => row.legacy > 0);
  $: best = rows.reduce<typeof rows[number] | null>((maximum, row) =>
    (row.seconds ?? 0) > (maximum?.seconds ?? 0) ? row : maximum, null);
  $: overall = rows.reduce((total, row) => total + (row.seconds ?? 0), 0);
  $: sorted = [...rows].sort((a, b) => $model.sort === "count"
    ? b.count - a.count
    : (b.seconds ?? -1) - (a.seconds ?? -1));
  $: maximum = $model.sort === "count" ? sorted[0]?.count ?? 0 : sorted[0]?.seconds ?? 0;

  function sortBy(sort: "count" | "time") {
    if ($model.sort !== sort) reorder(entries, () => model.setSort(sort));
  }

  function selectAction(action: typeof usageActions[number]) {
    model.toggleAction(action);
    if (matchMedia("(max-width: 740px)").matches) {
      document.querySelector("[data-usage-overview] .trend")?.scrollIntoView({ block: "nearest" });
    }
  }
</script>

<div class="usage-details" data-usage-details>
  {#if history}
    <div class="group" role="group" aria-label={t.sort}>
      <button type="button" aria-pressed={$model.sort === "count"} on:click={() => sortBy("count")}>{t.countSort}</button>
      <button type="button" aria-pressed={$model.sort === "time"} on:click={() => sortBy("time")}>{t.timeSort}</button>
    </div>
    <div class="entries" bind:this={entries}>
      {#each sorted as row (row.action)}
        {@const share = maximum ? 100 * (($model.sort === "count" ? row.count : row.seconds) ?? 0) / maximum : 0}
        {@const countLabel = t.countUnit ? format(row.count) + " " + t.countUnit : format(row.count)}
        {@const timeLabel = row.seconds === null ? t.noRate : usageDuration(row.seconds, t)}
        <button type="button" class="entry" aria-pressed={$model.selected === row.action} on:click={() => selectAction(row.action)}>
          <span class="tile">
            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round">
              {#if row.action === "window-drag.commit"}
                <path d="M12 2v20m3-3-3 3-3-3m10-10 3 3-3 3M2 12h20m-17-3-3 3 3 3m4-10 3-3 3 3" />
              {:else if row.action === "floating-stash.view"}
                <path d="M21 9V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10c0 1.1.9 2 2 2h4" />
                <rect width="10" height="7" x="12" y="13" rx="2" />
              {:else if row.action === "toggle-window-topmost"}
                <path d="m16 3 5 5-2 1-4 6-.5 4L5 9.5l4-.5 6-4zM9.5 14.5 3 21" />
              {:else if row.action === "edge-hide.view"}
                <rect width="18" height="18" x="3" y="3" rx="2" />
                <path d="M15 3v18m-4-12-3 3 3 3" />
              {:else if row.action === "mouse-gesture"}
                <circle cx="6" cy="5" r="2.5" />
                <path d="M8.5 5h9a3.5 3.5 0 0 1 0 7h-11a3.5 3.5 0 0 0 0 7H21m-3-3 3 3-3 3" />
              {:else if row.action === "shortcut"}
                <rect x="2" y="5" width="20" height="14" rx="2" />
                <path d="M6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M9 15.5h6" />
              {:else}
                <rect x="3" y="4" width="18" height="16" rx="2" />
                <path d="M3 9h18m-8 0v11m0-6h8" />
              {/if}
            </svg>
          </span>
          <span class="action">
            <strong>{t.actions[row.action]}</strong>
            <span class="track" aria-hidden="true"><i style:transform={"scaleX(" + share / 100 + ")"}></i></span>
          </span>
          <span class="value" use:changed={$model.sort === "count" ? countLabel : timeLabel}>
            <b>{$model.sort === "count" ? countLabel : timeLabel}</b>
            <small>{$model.sort === "count" ? timeLabel : countLabel}</small>
          </span>
        </button>
      {/each}
    </div>
    {#if hasLegacyRecords}
      <p class="legacy-note">{t.legacyViewNote}</p>
    {/if}
    <section class="insight">
      <h3>
        <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linejoin="round" stroke-linecap="round">
          <path d="M14 2 4 14h7l-1 8 10-12h-7l1-8Z" />
        </svg>
        {best ? t.mostSaved : t.noEstimate}
      </h3>
      {#if best?.seconds && overall}
        <p><b>{t.actions[best.action]}</b> · {t.savedShare(usageDuration(best.seconds, t), new Intl.NumberFormat(t.locale, { style: "percent" }).format(best.seconds / overall))}</p>
      {:else if rows.some(row => row.count)}
        <p>{t.noRanking}</p>
      {:else}
        <p>{t.startRecord}</p>
      {/if}
    </section>
  {:else}
    <p class="empty">{t[$model.status === "ready" ? "noRecord" : $model.status]}</p>
  {/if}
  <footer>
    <span>
      <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linejoin="round" stroke-linecap="round">
        <path d="M12 2q4 3 8 3v6q0 7-8 11Q4 18 4 11V5q4 0 8-3zM9 12l2 2 4-4" />
      </svg>
      {t.localOnly}
    </span>
    <button class="link" type="button" on:click={() => model.setEstimateOpen(true)}>
      {t.estimateMethod}
      <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linejoin="round" stroke-linecap="round">
        <path d="m9 6 6 6-6 6" />
      </svg>
    </button>
  </footer>
</div>

<style>
  .usage-details {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    font-variant-numeric: tabular-nums;
    container-type: inline-size;
  }
  button { background: transparent; border: 0; padding: 0; }
  .group {
    display: flex;
    gap: 2px;
    padding: 3px;
    background: color-mix(in srgb, var(--ink) 5%, transparent);
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .group button { flex: 1; color: var(--muted); border-radius: var(--radius-sm); padding: 7px 4px; font-size: var(--fs-sm); }
  .group button:hover { color: var(--ink); background: var(--hover); }
  .group button[aria-pressed="true"] { color: var(--accent-soft); background: var(--panel); font-weight: 650; box-shadow: 0 1px 4px var(--line-strong), var(--highlight); }
  .entries {
    display: grid;
    grid-auto-rows: minmax(43px, 1fr);
    flex: 1;
    margin-block: clamp(8px, 1.7vh, 16px);
    max-height: 520px;
  }
  .entry {
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    text-align: left;
    border-radius: var(--radius);
    margin-inline: -6px;
    padding: 4px 6px;
  }
  .entry:hover, .entry[aria-pressed="true"] { background: var(--hover); }
  .entry[aria-pressed="true"] { box-shadow: var(--ring-accent); }
  .tile { width: 34px; height: 34px; border-radius: var(--radius); color: var(--accent-soft); background: var(--accent-bg); display: grid; place-items: center; }
  .action strong { font-size: var(--fs-md); font-weight: 590; line-height: 1.2; overflow-wrap: anywhere; }
  .value { text-align: right; min-width: 63px; overflow-wrap: anywhere; }
  .value b { font-weight: 650; font-size: var(--fs-md); }
  .value small { display: block; color: var(--muted); font-size: var(--fs-xs); line-height: 1.3; margin-top: 3px; }
  .track { display: block; height: 5px; margin-top: 7px; background: var(--track); border-radius: var(--radius-pill); overflow: hidden; }
  .track i { display: block; height: 100%; transform-origin: left; transition: transform var(--dur-base) var(--ease-out); background: linear-gradient(90deg, var(--accent), color-mix(in srgb, var(--accent) 83%, white)); border-radius: inherit; }
  .insight { padding: 12px 14px; border-radius: var(--radius); background: var(--accent-bg); }
  .insight h3, footer, footer span, .link { display: flex; align-items: center; gap: 6px; }
  .insight h3 { font-size: var(--fs-md); font-weight: 640; color: var(--accent-soft); margin: 0; }
  .insight p { margin: 4px 0 0; color: var(--muted); font-size: var(--fs-sm); line-height: 1.55; text-wrap: balance; }
  .insight b { font-weight: 640; color: var(--ink); }
  .legacy-note { margin: 0 0 7px; font-size: var(--fs-xs); line-height: 1.35; color: var(--muted); }
  .empty { color: var(--muted); margin: 0; flex: 1; display: grid; place-content: center; }
  footer { justify-content: space-between; flex-wrap: wrap; margin-top: clamp(12px, 2.4vh, 20px); color: var(--muted); font-size: var(--fs-sm); }
  footer svg { flex: none; }
  .link { font-size: var(--fs-sm); color: var(--accent-soft); }
  .link:hover { text-decoration: underline; text-underline-offset: 3px; }
  @media (max-height: 610px) {
    .group button { padding-block: 4px; }
    .entries { grid-auto-rows: minmax(38px, 1fr); margin-block: 4px; }
    .entry { padding-block: 2px; }
    .insight { padding: 8px 10px; }
    .insight p { margin-top: 2px; line-height: 1.35; }
    footer { margin-top: 8px; }
  }
  @container (max-width: 250px) {
    .entry { gap: 7px; grid-template-columns: 28px minmax(0, 1fr) auto; }
    .tile { width: 28px; height: 28px; border-radius: var(--radius-sm); }
    .value { min-width: 43px; }
    .action strong, .value b { font-size: var(--fs-sm); }
  }
</style>
