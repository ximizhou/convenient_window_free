<script lang="ts">
  import type { UiKey, Language } from '../apps/desktop/src/i18n';
  import { PALETTE_IDS, type PaletteId } from '../apps/desktop/src/color-palette';
  import type { ConfigSync } from './config-sync';
  import WebDavPanel from './WebDavPanel.svelte';
  import Icon from './SettingsIcon.svelte';

  export let ui: (key: UiKey) => string;
  export let english: boolean;
  export let language: Language;
  export let lightPalette: PaletteId;
  export let darkPalette: PaletteId;
  export let setLanguage: (event: Event) => void;
  export let setPalette: (kind: 'light' | 'dark', value: PaletteId) => void;
  export let configSync: ConfigSync | null;
  export let permission: string;
  export let offlineCount: number | null;
  export let backupCount: number | null;
  export let onExport: () => void;
  export let onImport: () => void;
  export let onReset: () => void;

  const palettes = ['light', 'dark'] as const;
  const names: Record<typeof palettes[number], Record<PaletteId, UiKey>> = {
    light: { classic: 'paletteOriginal', mist: 'paletteMist', silver: 'paletteSilver', warm: 'paletteWarm' },
    dark: { classic: 'paletteOriginal', mist: 'paletteNightMist', silver: 'paletteDeepTeal', warm: 'paletteDeepPlum' },
  };
  $: selected = { light: lightPalette, dark: darkPalette };
  $: t = (zh: string, en: string) => english ? en : zh;

  // Only move this drawer, keeping the feature area and the host page in place.
  function trackGroup(list: HTMLElement) {
    const drawer = list.closest('.drawer-body');
    function reveal(event: Event) {
      const section = event.target as HTMLDetailsElement;
      if (!drawer || section.parentNode !== list) return;
      const open = list.querySelector<HTMLElement>(':scope > details[open]');
      if (!open) {
        drawer.scrollTop = 0;
      } else if (open === section) {
        const { top, bottom } = drawer.getBoundingClientRect();
        const rect = open.getBoundingClientRect();
        // Reveal the form without scrolling a short section out from under the pointer.
        if (rect.top < top) drawer.scrollTop += rect.top - top;
        else if (rect.bottom > bottom) drawer.scrollTop += Math.min(rect.top - top, rect.bottom - bottom + 8);
      }
    }
    list.addEventListener('toggle', reveal, true);
    return { destroy: () => list.removeEventListener('toggle', reveal, true) };
  }
</script>

<div class="settings-groups" use:trackGroup>
  <details name="settings-group" class="appearance-settings">
    <summary>
      <Icon name="palette"/><b>{t('外观与语言','Appearance & language')}</b>
      <span class="group-value">
        <span class="pair" title={ui(names.light[lightPalette]) + ' / ' + ui(names.dark[darkPalette])}>
          <i class={'swatch light ' + lightPalette}></i><i class={'swatch dark ' + darkPalette}></i>
        </span>
        {english ? ui('english') : ui('chinese')}
      </span>
      <Icon name="chevron-down" size={15}/>
    </summary>
    <div class="language-setting">
      <label for="appearance-language">{ui('language')}</label>
      <select id="appearance-language" value={language} on:change={setLanguage}>
        <option value="zh-CN">{ui('chinese')}</option>
        <option value="en-US">{ui('english')}</option>
      </select>
    </div>
    {#each palettes as kind}
      <fieldset>
        <legend><span><Icon name={kind === 'light' ? 'sun' : 'moon'} size={15}/>{ui(kind === 'light' ? 'dayPalette' : 'nightPalette')}</span></legend>
        <div class="palette-options">
          {#each PALETTE_IDS as id}
            <button type="button" aria-pressed={selected[kind] === id} on:click={() => setPalette(kind, id)}>
              <span class={'swatch patch ' + kind + ' ' + id}>
                <i></i><em></em>
                {#if selected[kind] === id}<Icon name="check" size={14}/>{/if}
              </span>
              {ui(names[kind][id])}
            </button>
          {/each}
        </div>
      </fieldset>
    {/each}
  </details>
  {#if configSync}
    <WebDavPanel client={configSync} {english} />
  {:else}
    <details name="settings-group" class="webdav-panel">
      <summary><Icon name="cloud"/><b>{t('WebDAV 云同步','WebDAV cloud sync')}</b><span class="group-value">{ui('runtimeUnavailable')}</span><Icon name="chevron-down" size={15}/></summary>
      <p>{t('当前环境未提供同步服务。','Sync is unavailable in this host.')}</p>
    </details>
  {/if}
  <details name="settings-group" class="config-section">
    <summary>
      <Icon name="folder-clock"/><b>{t('配置与备份','Settings & backups')}</b>
      <span class="group-value">{backupCount === null ? t('本地备份','Local backups') : t(backupCount + ' 份备份', backupCount + (backupCount === 1 ? ' backup' : ' backups'))}</span>
      <Icon name="chevron-down" size={15}/>
    </summary>
    <div class="config-actions">
      <button class="quiet" on:click={onExport} type="button"><Icon name="file-output" size={15}/>{ui('export')}</button>
      <button class="quiet" on:click={onImport} type="button"><Icon name="file-input" size={15}/>{ui('import')}</button>
    </div>
    <slot name="history" />
    <button class="reset-config" on:click={onReset} type="button"><Icon name="rotate-ccw" size={15}/>{ui('reset')}</button>
  </details>
  <details name="settings-group" class="display-settings">
    <summary>
      <Icon name="monitor"/><b>{t('离线显示器','Offline displays')}</b>
      <span class="group-value">{offlineCount === null ? t('等待连接','Waiting') : t(offlineCount + ' 台', String(offlineCount))}</span>
      <Icon name="chevron-down" size={15}/>
    </summary>
    <slot name="profiles" />
  </details>
  <details name="settings-group" class="access-settings">
    <summary>
      <Icon name="shield-check"/><b>{t('权限与高级设置','Permissions & advanced')}</b>
      <span class="group-value">{permission}</span><Icon name="chevron-down" size={15}/>
    </summary>
    <slot />
  </details>
</div>

<style>
  :global(.drawer.settings-drawer) {
    --settings-inset: 14px;
    --settings-icon: 26px;
    --settings-row: clamp(39px, 8vh - 4px, 52px);
    --settings-gap: 16px;
    grid-template-rows: 52px minmax(0, 1fr);
    background: color-mix(in srgb, var(--surface) 60%, var(--bg));
  }
  :global(.settings-drawer .drawer-head) { padding: 0 16px 0 20px; border: 0; background: transparent; }
  :global(.settings-drawer .drawer-heading) { display: flex; align-items: center; flex-wrap: wrap; gap: 0 12px; }
  :global(.settings-drawer .drawer-head .drawer-title) { font-size: var(--fs-xl); }
  :global(.settings-drawer .close-drawer) {
    width: 28px; height: 28px; border: 0; border-radius: 50%; background: var(--hover);
  }
  :global(.settings-drawer .close-drawer:hover) { background: var(--hover-strong); }
  :global(.settings-drawer .drawer-body) {
    padding: 2px 6px calc(var(--settings-gap) + env(safe-area-inset-bottom, 0px));
    scrollbar-gutter: stable both-edges; overflow-anchor: none; container-type: inline-size;
  }
  @media (max-height: 639px) {
    :global(.drawer.settings-drawer) {
      --settings-inset: 11px;
      --settings-icon: 23px;
      --settings-gap: 8px;
      grid-template-rows: 42px minmax(0, 1fr);
    }
    :global(.settings-drawer .drawer-head .drawer-title) { font-size: var(--fs-lg); }
  }

  .settings-groups { --icon-gap: 10px; }
  .settings-groups:lang(en) { --icon-gap: 6px; --summary-size: var(--fs-md); }
  @container (max-width: 305px) {
    .settings-groups:lang(en) {
      --settings-inset: 9px;
      --settings-icon: 22px;
      --icon-gap: 5px;
      --summary-size: var(--fs-sm);
      --value-size: var(--fs-xs);
    }
  }
  .settings-groups > :global(details) {
    position: relative; margin: 0; border: 0; padding: 0 var(--settings-inset); background: var(--panel);
  }
  .settings-groups > :global(details:first-child) { border-radius: var(--radius-lg) var(--radius-lg) 0 0; }
  .settings-groups > :global(details:last-child) { border-radius: 0 0 var(--radius-lg) var(--radius-lg); }
  .settings-groups > :global(details[open]) { padding-bottom: var(--settings-inset); }
  .settings-groups > :global(details[open]:last-child > summary) { border-radius: 0; }
  .settings-groups > :global(details + details)::before {
    content: ""; position: absolute; inset: 0 0 auto calc(var(--settings-inset) + var(--settings-icon) + var(--icon-gap));
    height: 1px; background: var(--line); pointer-events: none;
  }
  .settings-groups > :global(details > summary) {
    display: flex; align-items: center; gap: var(--icon-gap); min-height: var(--settings-row);
    margin-inline: calc(-1 * var(--settings-inset)); padding: 6px var(--settings-inset);
    border-radius: inherit; font-size: var(--summary-size, calc(var(--fs-md) + 1px)); line-height: 1.35;
    cursor: pointer; color: var(--muted); list-style: none;
  }
  .settings-groups > :global(details > summary::-webkit-details-marker) { display: none; }
  .settings-groups > :global(details > summary:hover) { background: var(--hover); }
  .settings-groups :global(:is(summary,button,select):focus-visible) { outline: 2px solid var(--accent); outline-offset: 2px; }
  .settings-groups > :global(details > summary > b) { font-weight: 500; color: var(--ink); text-wrap: balance; }
  .settings-groups > :global(details > summary > svg:first-child) {
    width: var(--settings-icon); height: var(--settings-icon); padding: 4px; border-radius: var(--radius-sm);
    color: var(--button-text); background: var(--tile, var(--accent)); stroke-width: 2;
  }
  .appearance-settings { --tile: color-mix(in srgb, var(--accent) 68%, var(--danger)); }
  .config-section { --tile: var(--amber); }
  .display-settings { --tile: color-mix(in srgb, var(--green) 63%, var(--accent)); }
  .access-settings { --tile: var(--faint); }
  :global(:root[data-theme="dark"]) .settings-groups > :global(details > summary > svg:first-child) {
    background: color-mix(in srgb, var(--tile, var(--accent)) 72%, var(--bg));
  }
  .settings-groups > :global(details > summary > svg:last-child) {
    color: var(--faint); transform: rotate(-90deg); transition: transform var(--dur-base) var(--ease-out);
  }
  .settings-groups > :global(details[open] > summary > svg:last-child) { transform: rotate(0deg); }
  .settings-groups > :global(details[open] > summary > b) { color: var(--accent-soft); }
  @media (prefers-reduced-motion: reduce) {
    .settings-groups > :global(details > summary > svg:last-child) { transition: none; }
  }
  .settings-groups :global(.group-value) {
    display: flex; gap: 6px; align-items: center; margin-left: auto; font-size: var(--value-size, var(--fs-sm));
    font-variant-numeric: tabular-nums; text-align: right; text-wrap: balance;
  }
  .settings-groups :global(.sync-fields :is(input,select)), .settings-groups :global(.sync-actions button) {
    border-radius: var(--radius-sm); min-height: 32px;
  }
  .language-setting { display: flex; align-items: center; justify-content: space-between; min-height: 38px; }
  .language-setting select {
    width: 116px; height: 32px; padding: 0 9px; border: 0; border-radius: var(--radius);
    background: var(--surface); color: var(--ink);
  }
  fieldset { min-width: 0; border: 0; margin: 12px 0 0; padding: 0; }
  legend { padding: 0 0 7px; }
  legend span { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: var(--fs-sm); line-height: 18px; }
  .palette-options { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
  .palette-options button { display: grid; align-content: start; gap: 5px; min-width: 0; padding: 0; color: var(--muted); font-size: var(--fs-sm); background: none; border: 0; line-height: 1.5; overflow-wrap: anywhere; }
  .swatch.light { --tone: #3f6ee4; --paper: #fff; }
  .light.mist { --tone: #4f7ea8; }
  .light.silver { --tone: #368e91; }
  .light.warm { --tone: #9a715c; }
  .swatch.dark { --tone: #6b8dff; --paper: #191c25; }
  .dark.mist { --tone: #7fa9d7; --paper: #1c2632; }
  .dark.silver { --tone: #64b5b2; --paper: #1a292b; }
  .dark.warm { --tone: #c39bc6; --paper: #2a2432; }
  .pair { display: flex; }
  .pair i { width: 13px; height: 13px; border-radius: 50%; background: var(--tone); border: 1px solid var(--panel); box-shadow: 0 0 0 1px var(--line); }
  .pair .dark { margin-left: -2px; background: var(--paper); }
  .patch { display: grid; grid-template-columns: 26% 1fr; height: 36px; position: relative; background: var(--paper); border: 1px solid var(--line-strong); border-radius: var(--radius-sm); overflow: hidden; }
  .patch i { background: color-mix(in srgb, var(--tone) 19%, var(--paper)); }
  .patch i::before { content: ""; display: block; margin: 6px auto; width: 7px; height: 7px; border-radius: 50%; background: var(--tone); }
  .patch em { padding: 7px 6px; }
  .patch em::before, .patch em::after { content: ""; display: block; width: 70%; height: 3px; border-radius: 2px; background: var(--tone); }
  .patch em::after { width: 48%; background: #8992a2; opacity: .55; margin-top: 4px; }
  .patch :global(svg) { position: absolute; right: 3px; bottom: 3px; background: var(--accent-strong); color: white; border-radius: 50%; padding: 2px; stroke-width: 3; }
  button:hover .patch { outline: 1px solid var(--faint-text); outline-offset: 1px; }
  button[aria-pressed=true] { color: var(--accent-soft); font-weight: 600; }
  button[aria-pressed=true] .patch { outline: 2px solid var(--accent); outline-offset: 1px; }
  .config-actions { display: flex; gap: 8px; margin: 6px 0 10px; }
  .config-actions button, .reset-config { display: flex; align-items: center; justify-content: center; gap: 5px; min-height: 34px; font-size: var(--fs-md); border-radius: var(--radius); padding: 4px 8px; }
  .config-actions button { flex: 1; color: var(--accent-soft); background: var(--accent-bg); border: 0; }
  .config-actions button:hover { background: var(--hover-strong); }
  .reset-config { color: var(--danger); border: 0; background: none; }
  .reset-config:hover { background: var(--danger-bg); }
  .display-settings :global(.offline-profiles p) { margin-top: 0; font-size: var(--fs-sm); }
  .access-settings :global(.permission-settings) { border: 0; margin: 0; padding: 0; }
  .access-settings :global(.permission-heading), .access-settings :global(.permission-toggle) { min-height: 32px; }
  .access-settings :global(.permission-toggle), .access-settings :global(h2) { color: var(--ink); font-size: var(--fs-md); font-weight: 500; }
  .access-settings :global(.permission-settings > p), p { color: var(--muted); font-size: var(--fs-sm); line-height: 1.5; margin: 2px 0 8px; }
  .access-settings :global(.timing) { border-top: 1px solid var(--line); margin-top: 12px; padding: 12px 0 0; }
  .access-settings :global(.timing label) { display: flex; align-items: center; justify-content: space-between; }
  .access-settings :global(.timing label > div) { width: 104px; }
</style>
