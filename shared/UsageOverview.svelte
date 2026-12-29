<script lang="ts">
  import { changed } from './motion';
  import {
    canEstimateUsageAction, canPlotUsageTime, defaultUsageRates, legacyUsageCount, shiftUsageDate,
    usageActions, usageCount, usagePeriods, usageSavings, usageTrend,
    type UsageModel,
  } from "./usage";
  import { usageCopy, usageDateLabel, usageDuration, usageDurationParts } from "./usage-copy";

  export let model: UsageModel;
  export let english: boolean;

  type Point = { date: string; value: number | null };
  let width = 0;
  let height = 0;
  let active: number | null = null;
  let estimateDialog: HTMLDialogElement | undefined;
  let draft = { ...defaultUsageRates };

  $: t = usageCopy(english);
  $: format = (value: number) => value.toLocaleString(t.locale);
  $: history = $model.history;
  $: total = history ? usageCount(history.counts) : null;
  $: viewSeconds = history?.floatingViewMs == null ? null : history.floatingViewMs / 1000;
  $: estimated = history ? usageSavings(history.counts, $model.rates).seconds : null;
  $: draftResult = history ? usageSavings(history.counts, draft) : null;
  $: today = $model.today ? usageCount($model.today.counts) : null;
  $: timeEnabled = canPlotUsageTime($model.rates, $model.selected);
  $: metric = timeEnabled ? $model.metric : "count";
  $: series = history && total ? usageTrend(history, $model.period, $model.rates, $model.selected, metric) : null;
  $: chart = series && width && height ? chartGeometry(series, width, height, metric === "time") : null;
  $: selection = chart?.current[active ?? -1] ?? null;
  $: priorSelection = chart?.previous[active ?? -1] ?? null;

  $: syncEstimateDialog(estimateDialog, $model.showEstimate, $model.rates);

  function syncEstimateDialog(dialog: HTMLDialogElement | undefined, open: boolean, rates: typeof draft) {
    if (!dialog || dialog.open === open) return;
    if (open) {
      draft = { ...rates };
      dialog.showModal();
    } else {
      dialog.close();
    }
  }

  function chartGeometry(data: { current: Point[]; previous: Point[] }, width: number, height: number, time: boolean) {
    const left = width < 340 ? 38 : 53;
    const right = Math.max(left + 1, width - 24);
    const top = 22;
    const bottom = Math.max(top + 1, height - 24);
    const last = data.current.length - 1;
    const maximum = Math.max(1, ...data.current.map(p => p.value ?? 0), ...data.previous.map(p => p.value ?? 0));
    const factor = time && maximum >= 180 ? 60 : 1;
    const tickCount = height < 150 ? 3 : 4;
    const ideal = maximum / (tickCount * factor);
    const power = Math.pow(10, Math.floor(Math.log10(ideal)));
    const step = Math.max(1, ([1, 1.5, 2, 2.5, 3, 4, 5, 6, 7.5, 8, 10]
      .find(scale => scale * power >= ideal) ?? 10) * power);
    const x = (index: number) => left + (right - left) * index / last;
    const y = (value: number) => bottom - value * (bottom - top) / (step * tickCount * factor);
    const toCoordinates = (points: Point[]) => points.map((point, index) => ({
      ...point, x: x(index), y: point.value === null ? null : y(point.value),
    }));
    const current = toCoordinates(data.current);
    const previous = toCoordinates(data.previous);
    const solid = current.filter(point => point.value !== null);
    const first = solid[0];
    const end = solid[solid.length - 1];
    const dates = Math.min(last + 1, Math.max(3, Math.min(7, Math.floor(width / 66))));
    const path = (points: typeof current) => {
      let pathData = "";
      let previous: typeof points[number] | undefined;
      for (const point of points) {
        if (point.y === null) {
          previous = undefined;
          continue;
        }
        if (!previous) pathData += "M" + point.x + " " + point.y;
        else if (last === 6) {
          const offset = (point.x - previous.x) * 0.38;
          pathData += " C" + (previous.x + offset) + " " + previous.y + " "
            + (point.x - offset) + " " + point.y + " " + point.x + " " + point.y;
        } else pathData += " L" + point.x + " " + point.y;
        previous = point;
      }
      return pathData;
    };
    const currentPath = path(current);
    return {
      left, right, bottom, current, previous, time, factor,
      ticks: Array.from({ length: tickCount + 1 }, (_, i) => ({ value: i * step, y: y(i * step * factor), top: i === tickCount })),
      labels: Array.from({ length: dates }, (_, i) => Math.round(i * last / (dates - 1))),
      currentPath, previousPath: path(previous),
      area: first && end ? currentPath + " L" + end.x + " " + bottom + " H" + first.x + " Z" : "",
      peak: solid.reduce<typeof solid[number] | undefined>((highest, point) =>
        (point.value ?? 0) > (highest?.value ?? 0) ? point : highest, undefined),
    };
  }

  function focusPlot() {
    if (chart && active === null) {
      const peakIndex = chart.peak ? chart.current.indexOf(chart.peak) : -1;
      active = peakIndex < 0 ? chart.current.length - 1 : peakIndex;
    }
  }

  function pointAt(event: PointerEvent) {
    if (!chart) return;
    const area = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const fraction = (event.clientX - area.left - chart.left) / (chart.right - chart.left);
    active = Math.max(0, Math.min(chart.current.length - 1, Math.round(fraction * (chart.current.length - 1))));
  }

  function stepPlot(event: KeyboardEvent) {
    if (event.key === "Escape") {
      active = null;
      return;
    }
    if (!chart || !["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const last = chart.current.length - 1;
    if (event.key === "Home") active = 0;
    else if (event.key === "End") active = last;
    else active = Math.max(0, Math.min(last, (active ?? last) + (event.key === "ArrowRight" ? 1 : -1)));
  }

  function submitEstimate(event: SubmitEvent) {
    event.preventDefault();
    model.setRates(draft);
    model.setEstimateOpen(false);
  }
</script>

<div class="usage-overview" data-usage-overview>
  <div class="content">
    <header class="heading">
      <h1>{t.title}</h1>
      {#if total && history?.firstDay}
        <p>{t.since(usageDateLabel(history.firstDay, t.locale, true))}</p>
      {/if}
    </header>

    {#if $model.status !== "ready" && ($model.status !== "loading" || !history)}
      <div class="notice" role="status">
        <span>{t[$model.status]}</span>
        {#if history && $model.updatedAt}
          <span>{t.updated(new Intl.DateTimeFormat(t.locale, { dateStyle: "short", timeStyle: "short" }).format($model.updatedAt))}</span>
        {/if}
        {#if $model.status === "offline" || $model.status === "error"}
          <button class="link" type="button" on:click={model.retry}>{t.retry}</button>
        {/if}
      </div>
    {/if}

    <section class="hero" aria-label={t.estimatedTotal}>
      <button class="lead link" type="button" title={t.estimateMethod} on:click={() => model.setEstimateOpen(true)}>
        {t.estimatedTotal}
        <svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round">
          <circle cx="12" cy="12" r="9" /><path d="M9.6 9a2.5 2.5 0 1 1 4 2c-1 .7-1.6 1-1.6 2v.3M12 16.5h.01" />
        </svg>
      </button>
      <p class="hero-time" use:changed={estimated} class:unavailable={estimated === null}>
        {#if estimated !== null}
          {#each usageDurationParts(estimated, t) as part}
            <span>{format(part.value)}<small>{part.unit}</small></span>
          {/each}
        {:else}
          {t.noEstimate}
        {/if}
      </p>
      <dl class="facts">
        {#each [{ label: t.total, value: total }, { label: t.todayCount, value: today }] as fact}
          <div class="fact">
            <dt>{fact.label}</dt>
            <dd use:changed={fact.value}>{fact.value === null ? "—" : format(fact.value)}{#if fact.value !== null && t.countUnit}<small>{t.countUnit}</small>{/if}</dd>
          </div>
        {/each}
        <div class="fact view-time" title={t.viewTimeHint}>
          <dt>{t.floatingViewTime}</dt>
          <dd use:changed={viewSeconds}>
            {#if viewSeconds === null}
              —
            {:else}
              {#each usageDurationParts(viewSeconds, t) as part}
                <span>{format(part.value)}<small>{part.unit}</small></span>
              {/each}
            {/if}
          </dd>
          <dd class="view-caption">{t.viewTimeOnly}</dd>
        </div>
      </dl>
    <svg class="art" viewBox="0 0 346 228" fill="none" aria-hidden="true">
     <defs>
      <linearGradient id="usage-art-front" x1="0" y1="0" x2=".9" y2="1">
       <stop stop-color="var(--glass)"/><stop offset="1" stop-color="var(--glass2)"/>
      </linearGradient>
      <linearGradient id="usage-art-blue" x2=".5" y2="1"><stop stop-color="var(--glint)"/><stop offset="1" stop-color="var(--accent-strong)"/></linearGradient>
      <linearGradient id="usage-art-shine" x2="1" y2="1"><stop stop-color="white"/><stop offset=".45" stop-color="white" stop-opacity=".5"/><stop offset="1" stop-color="var(--accent)" stop-opacity=".3"/></linearGradient>
      <radialGradient id="usage-art-aura"><stop stop-color="var(--accent)" stop-opacity=".27"/><stop offset="1" stop-color="var(--accent)" stop-opacity="0"/></radialGradient>
      <filter id="usage-art-lift" x="-50%" y="-55%" width="200%" height="225%"><feDropShadow dx="0" dy="11" stdDeviation="9" flood-color="var(--shade)" flood-opacity=".21"/></filter>
     </defs>
     <ellipse cx="183" cy="147" rx="146" ry="78" fill="url(#usage-art-aura)"/>
     <g stroke="var(--accent)" opacity=".4" stroke-linecap="round" stroke-width="1.5">
      <path d="M42 77h12m-6-6v12M295 57h9m-4.5-4.5v9M126 194h9m-4.5-4.5v9"/>
      <path d="M57 144H8M84 153H37M232 22h37" opacity=".45"/>
      <circle cx="315" cy="144" r="3"/><circle cx="91" cy="35" r="2.4"/>
     </g>
     <path d="M26 126C-2 89 130 49 239 45C348 41 346 111 244 172" stroke="var(--accent)" stroke-dasharray="4 6" stroke-width="1.4" stroke-linecap="round" opacity=".55"/>
     <g filter="url(#usage-art-lift)">
      <g transform="translate(116 27) rotate(8 76 51)">
       <rect width="150" height="107" rx="13" fill="url(#usage-art-blue)" stroke="var(--accent)" stroke-width="1"/>
       <rect x="1" y="1" width="148" height="105" rx="12" stroke="url(#usage-art-shine)" opacity=".63"/>
       <path d="M0 22H150" stroke="white" opacity=".38"/>
       <g fill="white" opacity=".85"><circle r="2.2" cx="13" cy="11"/><circle r="2.2" cx="21" cy="11"/><circle r="2.2" cx="29" cy="11"/></g>
      </g>
      <g transform="translate(65 58) rotate(-8 85 58)">
       <rect width="171" height="117" rx="14" fill="url(#usage-art-front)" fill-opacity=".93" stroke="var(--accent)" stroke-opacity=".42"/>
       <rect x="1.25" y="1.25" width="168.5" height="114.5" rx="13" stroke="url(#usage-art-shine)" stroke-width="1.5"/>
       <path d="M0 24h171" stroke="var(--accent)" stroke-opacity=".28"/>
       <g fill="var(--accent)"><circle r="2.5" cx="14" cy="12.5"/><circle opacity=".68" r="2.5" cx="23" cy="12.5"/><circle opacity=".4" r="2.5" cx="32" cy="12.5"/></g>
       <rect x="14" y="37" width="40" height="66" rx="6" fill="var(--accent)" opacity=".16"/>
       <rect x="65" y="37" width="90" height="30" rx="6" fill="var(--accent)" opacity=".24"/>
       <g stroke="var(--accent)" stroke-width="5" stroke-linecap="round" opacity=".35"><path d="M68 80h44m-44 12h29"/></g>
      </g>
     </g>
     <g transform="translate(218 137)" filter="url(#usage-art-lift)">
      <circle cy="3" r="60" fill="var(--accent-strong)" opacity=".86"/>
      <circle r="60" fill="url(#usage-art-blue)" stroke="url(#usage-art-shine)" stroke-width="2"/>
      <circle r="53" fill="url(#usage-art-front)" stroke="var(--accent-strong)" stroke-opacity=".58"/>
      <circle r="51.5" stroke="url(#usage-art-shine)" stroke-width="1.8"/>
      <g stroke="var(--accent-soft)" stroke-linecap="round">
       <path transform="rotate(0)" d="M0 -45v6" stroke-width="2.6" opacity="0.97"/><path transform="rotate(30)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/><path transform="rotate(60)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/><path transform="rotate(90)" d="M0 -45v6" stroke-width="2.6" opacity="0.97"/><path transform="rotate(120)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/><path transform="rotate(150)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/><path transform="rotate(180)" d="M0 -45v6" stroke-width="2.6" opacity="0.97"/><path transform="rotate(210)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/><path transform="rotate(240)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/><path transform="rotate(270)" d="M0 -45v6" stroke-width="2.6" opacity="0.97"/><path transform="rotate(300)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/><path transform="rotate(330)" d="M0 -45v3" stroke-width="1.7" opacity="0.62"/>
      </g>
      <path d="M-19 -15L0 0l24 -25" stroke="var(--hand)" stroke-linecap="round" stroke-width="5.6" stroke-linejoin="round"/>
      <path d="M-6 -4L29 20" stroke="var(--accent)" stroke-width="2" stroke-linecap="round"/>
      <circle r="5.8" fill="var(--accent)"/><circle r="2" fill="var(--glass)"/>
     </g>
     <path d="M9 163C16 200 110 197 141 153" stroke="var(--accent)" stroke-width="1.8" stroke-dasharray="4 6" opacity=".7" stroke-linecap="round"/>
     <g transform="translate(121 117) rotate(-6)" filter="url(#usage-art-lift)"><path d="M0 2Q-1 -1 2 0L33 16Q36 18 32 19L20 21L13 34Q11 37 10 33Z" fill="url(#usage-art-blue)" stroke="white" stroke-width="2.4" stroke-linejoin="round"/></g>
    </svg>
    </section>

    <section class="trend" aria-label={t.trend}>
      <div class="trend-heading">
        <div class="trend-title">
          <h2>{t.trend}</h2>
          {#if $model.selected}
            <button class="filter" title={t.clearFilter} aria-label={t.clearFilter + " · " + t.actions[$model.selected]} type="button" on:click={() => model.clearFilter()}>
              {t.actions[$model.selected]} <span aria-hidden="true">×</span>
            </button>
          {/if}
        </div>
        <div class="trend-controls">
          <div class="group" role="group" aria-label={t.trendPeriod}>
            {#each usagePeriods as period}
              <button type="button" aria-pressed={$model.period === period} on:click={() => { active = null; model.setPeriod(period); }}>
                {t.recent(period)}
              </button>
            {/each}
          </div>
          <div class="group" role="group" aria-label={t.trendMetric}>
            <button type="button" aria-pressed={metric === "count"} on:click={() => model.setMetric("count")}>{t.count}</button>
            <button type="button" aria-pressed={metric === "time"} disabled={!timeEnabled} on:click={() => model.setMetric("time")}>{t.saved}</button>
          </div>
        </div>
      </div>
      {#if series}
        <div class="legend">
          <span>{t.recent($model.period)}</span>
          {#if series.previous.some(p => p.value !== null)}<span>{t.prior($model.period)}</span>{/if}
        </div>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions (The plot supports keyboard and pointer inspection of daily values.) -->
        <div class="plot" use:changed={[$model.period, metric, $model.selected].join("/")} role="group" aria-label={t.trendKeys} tabindex="0"
          bind:clientWidth={width} bind:clientHeight={height}
          on:pointermove={pointAt} on:pointerdown={pointAt} on:pointerleave={() => { active = null; }}
          on:focus={focusPlot} on:blur={() => { active = null; }} on:keydown={stepPlot}>
          {#if chart}
            <svg viewBox={"0 0 " + width + " " + height} aria-hidden="true">
              <defs>
                <linearGradient id="usage-plot-fill" x2="0" y2="1">
                  <stop stop-color="var(--accent)" stop-opacity=".20" />
                  <stop offset="1" stop-color="var(--accent)" stop-opacity=".015" />
                </linearGradient>
              </defs>
              {#each chart.ticks as tick}
                <path d={"M" + chart.left + " " + tick.y + "H" + chart.right} class="grid" stroke-dasharray={tick.value ? "3 4" : undefined} />
                <text x={chart.left - 7} y={tick.y + 4} text-anchor="end">{format(tick.value)}{tick.top ? " " + (chart.time ? chart.factor === 60 ? t.minuteUnit : t.secondUnit : t.countUnit) : ""}</text>
              {/each}
              {#each chart.labels as index}
                <text x={chart.current[index].x} y={height - 4} text-anchor="middle">
                  {index === $model.period - 1 ? t.today : usageDateLabel(chart.current[index].date, t.locale)}
                </text>
              {/each}
              <path d={chart.area} fill="url(#usage-plot-fill)" />
              <path d={chart.previousPath} class="comparison" />
              <path d={chart.currentPath} class="line" />
              {#each chart.current as point, index}
                {#if point.y !== null && ($model.period === 7 || index === $model.period - 1)}
                  <circle cx={point.x} cy={point.y} r="3.8" class="point" />
                {/if}
              {/each}
              {#if selection?.y != null}
                <path d={"M" + selection.x + " " + selection.y + "V" + chart.bottom} class="guide" />
                <circle cx={selection.x} cy={selection.y} r="9" class="halo" />
                <circle cx={selection.x} cy={selection.y} r="4.7" class="highlight" />
              {:else if !selection && chart.peak?.y != null && $model.period === 7 && width > 390}
                <path d={"M" + chart.peak.x + " " + chart.peak.y + "V" + chart.bottom} class="guide" />
                <circle cx={chart.peak.x} cy={chart.peak.y} r="8" class="halo" />
                <circle cx={chart.peak.x} cy={chart.peak.y} r="4.5" class="highlight" />
                <text class="peak" x={Math.max(chart.left + 15, Math.min(chart.right - 17, chart.peak.x))} y={chart.peak.y - 13} text-anchor="middle">
                  {chart.time ? usageDuration(chart.peak.value ?? 0, t) : format(chart.peak.value ?? 0) + " " + t.countUnit}
                </text>
              {/if}
            </svg>
            {#if selection}
              <div class="readout" role="status"
                style:left={selection.x <= width / 2 ? Math.min(selection.x + 13, width - 135) + "px" : undefined}
                style:right={selection.x > width / 2 ? Math.min(width - selection.x + 13, width - 135) + "px" : undefined}
                style:top={Math.max(0, Math.min(height - 64, (selection.y ?? chart.bottom) - 38)) + "px"}>
                <strong>{usageDateLabel(selection.date, t.locale)} · {selection.value === null ? t.noRecord : chart.time ? usageDuration(selection.value, t) : format(selection.value) + " " + t.countUnit}</strong>
                {#if priorSelection?.value != null}
                  <span>{usageDateLabel(priorSelection.date, t.locale)} · {chart.time ? usageDuration(priorSelection.value, t) : format(priorSelection.value) + " " + t.countUnit}</span>
                {/if}
              </div>
            {/if}
          {/if}
        </div>
      {:else}
        <p class="empty">{history ? t.startRecord : t[$model.status === "ready" ? "noRecord" : $model.status]}</p>
      {/if}
    </section>
  </div>
</div>

<dialog bind:this={estimateDialog} aria-labelledby="usage-estimate-title" on:close={() => model.setEstimateOpen(false)}>
  <form on:submit={submitEstimate}>
    <header class="dialog-heading">
      <h2 id="usage-estimate-title">{t.estimateTitle}</h2>
      <button type="button" class="close" aria-label={t.close} on:click={() => model.setEstimateOpen(false)}>×</button>
    </header>
    <p>{t.estimateExplanation}</p>
    <table>
      <thead><tr><th>{t.action}</th><th>{t.total}</th><th>{t.perAction}</th><th>{t.saved}</th></tr></thead>
      <tbody>
        {#each usageActions as action}
          {@const older = history ? legacyUsageCount(history.counts, action) : 0}
          <tr>
            <th scope="row">{t.actions[action]}</th>
            <td>
              {history ? format(history.counts[action]) : "—"}
              {#if older}<small class="older">{t.legacyCount(format(older))}</small>{/if}
            </td>
            <td>
              {#if canEstimateUsageAction(action)}
                <input type="number" min="0" max="60" step="0.1" aria-label={t.rateInput(t.actions[action])}
                  value={draft[action] ?? ""}
                  on:input={(event) => {
                    const input = event.currentTarget;
                    draft = { ...draft, [action]: input.validity.valid && input.valueAsNumber > 0 ? input.valueAsNumber : null };
                  }} />
              {:else}—{/if}
            </td>
            <td>{history && draft[action] ? usageDuration(history.counts[action] * (draft[action] ?? 0), t) : "—"}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="result" aria-live="polite">{draftResult?.seconds != null && total !== null
      ? t.covered(format(draftResult.covered), format(total), usageDuration(draftResult.seconds, t))
      : t.noEstimate}</p>
    <p>{t.editHint}</p>
    <footer class="dialog-heading">
      <button type="button" class="link" on:click={() => { draft = { ...defaultUsageRates }; }}>{t.reset}</button>
      <button type="submit" class="apply-rates">{t.apply}</button>
    </footer>
  </form>
</dialog>

<style>
  .usage-overview {
    min-width: 0;
    min-height: 0;
    height: 100%;
    overflow: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--scrollbar) transparent;
    container-type: inline-size;
    background: radial-gradient(ellipse at 72% 27%, var(--accent-bg), transparent 68%);
    font-variant-numeric: tabular-nums;
  }
  .content {
    display: flex;
    flex-direction: column;
    gap: clamp(8px, 1.5vh, 14px);
    min-height: 100%;
    max-width: 1050px;
    margin-inline: auto;
    padding: clamp(10px, 2.2vh, 24px) clamp(12px, 3.3cqw, 34px) 4px;
  }
  .heading, .trend-heading, .trend-title, .trend-controls, .dialog-heading {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .heading h1, h2, p, dl, dd { margin: 0; }
  .heading h1 { font-size: 20px; letter-spacing: -.02em; }
  .heading p, .notice { color: var(--muted); font-size: var(--fs-sm); }
  .notice { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 12px; min-height: 20px; }
  button { border: 0; background: transparent; padding: 0; }
  .link { font-size: var(--fs-sm); color: var(--accent-soft); }
  .link:hover { text-decoration: underline; text-underline-offset: 3px; }
  .hero {
    position: relative;
    isolation: isolate;
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-height: clamp(168px, 30vh, 310px);
    align-items: flex-start;
    padding: 12px 1.8cqw;
  }
  .hero::after {
    content: "";
    position: absolute;
    top: 0;
    right: 0;
    width: 49%;
    height: 100%;
    background: radial-gradient(var(--accent) .8px, transparent 1px) 0 0 / 16px 16px;
    opacity: .28;
    mask-image: radial-gradient(ellipse, black 30%, transparent 72%);
    z-index: -2;
    pointer-events: none;
  }
  .art {
    --glass: color-mix(in srgb, var(--panel) 92%, var(--accent));
    --glass2: color-mix(in srgb, var(--panel) 70%, var(--accent));
    --glint: color-mix(in srgb, var(--accent) 66%, white);
    --hand: var(--ink);
    --shade: var(--accent-strong);
    position: absolute;
    right: -1%;
    top: 0;
    z-index: -1;
    height: 100%;
    width: 46%;
    overflow: visible;
    pointer-events: none;
  }
  .lead { color: var(--muted); display: inline-flex; align-items: center; gap: 7px; font-size: var(--fs-md); }
  .lead:hover { color: var(--accent-soft); }
  .hero-time {
    display: flex;
    flex-wrap: wrap;
    gap: .18em;
    color: var(--accent-soft);
    font-size: clamp(32px, 7.9cqw, 70px);
    font-weight: 650;
    line-height: 1.15;
    letter-spacing: -.045em;
    margin: 3px 0 0 -2px;
  }
  .hero-time.unavailable { font-size: clamp(24px, 4.6cqw, 42px); line-height: 1.6; letter-spacing: -.025em; }
  .hero-time > span, .view-time dd > span { white-space: nowrap; }
  .hero-time small { font-size: .32em; letter-spacing: 0; margin-inline: .3em .4em; font-weight: 540; }
  .facts { display: grid; grid-template-columns: repeat(3, minmax(0, max-content)); align-items: stretch; margin-top: clamp(14px, 3.3vh, 38px); max-width: 100%; }
  .fact { min-width: 0; position: relative; padding-inline: clamp(9px, 2.7cqw, 29px); }
  .fact:first-child { padding-left: 0; }
  .fact + .fact::before { content: ""; position: absolute; left: 0; top: 10%; height: 79%; width: 1px; background: var(--line-strong); }
  .fact dt { color: var(--muted); font-size: var(--fs-sm); margin-bottom: 4px; }
  .fact dd { font-size: clamp(17px, 3.7cqw, 29px); font-weight: 640; color: var(--ink); line-height: 1.1; letter-spacing: -.03em; overflow-wrap: anywhere; }
  .fact small { color: var(--muted); font-size: var(--fs-sm); font-weight: 400; margin-left: 5px; }
  .view-time dd:not(.view-caption) { display: flex; align-items: baseline; flex-wrap: wrap; gap: 3px .25em; }
  .view-time .view-caption { color: var(--muted); font-size: var(--fs-xs); font-weight: 400; letter-spacing: 0; margin-top: 3px; }
  .trend {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: clamp(180px, 31vh, 320px);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    padding: clamp(11px, 1.8cqw, 20px) clamp(10px, 2.6cqw, 22px);
    background: var(--panel);
    box-shadow: var(--shadow-raise), var(--highlight);
  }
  .trend h2 { font-size: var(--fs-lg); font-weight: 640; }
  .trend-heading, .dialog-heading { justify-content: space-between; }
  .trend-controls { gap: 7px; }
  .group {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--ink) 5%, transparent);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .group button { color: var(--muted); font-size: var(--fs-sm); border-radius: var(--radius-sm); padding: 4px clamp(5px, 1.2cqw, 10px); }
  .group button:hover:not(:disabled) { color: var(--ink); background: var(--hover); }
  .group button[aria-pressed="true"] { color: var(--accent-soft); background: var(--panel); font-weight: 640; box-shadow: 0 1px 4px var(--line-strong), var(--highlight); }
  .group button:disabled { opacity: .52; cursor: default; }
  .filter { color: var(--accent-soft); background: var(--accent-bg); border-radius: var(--radius-sm); padding: 4px 8px; font-size: var(--fs-xs); }
  .legend { display: flex; flex-wrap: wrap; gap: 8px 16px; font-size: var(--fs-sm); color: var(--muted); margin-top: 8px; }
  .legend span { display: flex; align-items: center; gap: 6px; }
  .legend span::before { content: ""; width: 18px; border-top: 2px solid var(--accent); }
  .legend span + span::before { border-top: 2px dashed var(--faint); }
  .plot { position: relative; flex: 1; min-height: 126px; margin-top: 4px; touch-action: pan-y; }
  .plot:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: var(--radius-xs); }
  .plot svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
  .plot text { fill: var(--muted); font-size: var(--fs-xs); }
  .plot .peak { fill: var(--accent-soft); font-weight: 700; paint-order: stroke; stroke: var(--panel); stroke-width: 4px; }
  .grid { stroke: var(--line-strong); }
  .line, .comparison { fill: none; stroke-linecap: round; stroke-linejoin: round; }
  .line { stroke: var(--accent); stroke-width: 2.8; }
  .comparison { stroke: var(--faint); stroke-width: 1.7; stroke-dasharray: 5 5; opacity: .82; }
  .point { stroke: var(--accent); fill: var(--panel); stroke-width: 2.4; }
  .guide { stroke: var(--accent-line); stroke-dasharray: 4 3; }
  .halo { fill: var(--accent); opacity: .2; }
  .highlight { fill: var(--accent); stroke: var(--panel); stroke-width: 1.8; }
  .readout {
    position: absolute;
    z-index: 1;
    display: grid;
    gap: 3px;
    min-width: min(118px, 42%);
    max-width: 64%;
    padding: 7px 10px;
    pointer-events: none;
    color: var(--muted);
    background: var(--panel);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    box-shadow: var(--shadow-menu);
    font-size: var(--fs-xs);
  }
  .readout strong { color: var(--accent-soft); }
  .empty { flex: 1; display: grid; place-content: center; text-align: center; color: var(--muted); padding: 16px; }

  dialog {
    width: min(470px, calc(100% - 24px));
    max-height: calc(100% - 24px);
    overflow: auto;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--panel);
    color: var(--ink);
    padding: 19px clamp(12px, 3vw, 23px);
    box-shadow: var(--shadow-menu);
    font-variant-numeric: tabular-nums;
  }
  dialog::backdrop { background: rgba(5, 12, 34, .4); backdrop-filter: blur(2px); }
  dialog h2 { font-size: var(--fs-xl); }
  dialog p { color: var(--muted); font-size: var(--fs-sm); line-height: 1.65; margin-block: 10px; }
  dialog .result { color: var(--accent-soft); font-weight: 640; }
  .close { width: 30px; height: 30px; color: var(--muted); border-radius: var(--radius-sm); font-size: var(--fs-xl); }
  .close:hover { background: var(--hover); }
  table { width: 100%; border-collapse: collapse; }
  th, td { border-bottom: 1px solid var(--line); text-align: right; padding: 5px 0 5px 4px; font-size: var(--fs-sm); }
  th:first-child { text-align: left; padding-left: 0; }
  thead th { color: var(--muted); font-weight: 550; }
  tbody th { font-weight: 500; }
  .older { display: block; color: var(--muted); font-size: var(--fs-xs); line-height: 1.25; }
  input {
    max-width: 100%;
    width: 62px;
    text-align: right;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-xs);
    background: var(--surface);
    padding: 4px;
  }
  .apply-rates { background: var(--accent-strong); color: var(--button-text); border-radius: var(--radius-sm); padding: 7px 13px; }
  @container (max-width: 760px) {
    .art { height: 58%; width: 38%; }
    .hero::after { height: 68%; }
  }
  @container (max-width: 510px) {
    .art { height: 49%; width: 34%; }
    .hero { padding-inline: 0; }
    .fact { padding-inline: 10px; }
    .trend-heading { gap: 6px; }
  }
  @container (max-width: 360px) {
    .art { width: 28%; opacity: .72; }
    .facts { row-gap: 8px; }
    .fact { padding-right: 7px; }
    .fact dt { font-size: var(--fs-xs); }
    .group button { font-size: var(--fs-xs); }
  }
</style>
