<script lang="ts">
  import type { UiKey } from '../apps/desktop/src/i18n';
  import type { HelperPlatformInfo, HelperStatus } from '../apps/desktop/src/types';
  import Icon from './SettingsIcon.svelte';

  export let ui: (key: UiKey) => string;
  export let state: string;
  export let title: string;
  export let enabled: boolean;
  export let helperStatus: HelperStatus;
  export let helperPlatform: HelperPlatformInfo | null;
  export let capabilities: string;
  export let version: string;
  export let directory: string;
  export let recentAction: string;
  export let current: string;
  export let error: string;
  export let permissionUnknown: boolean;
  export let notice: string;
  export let verifying = '';
  export let installHint = '';
  export let installError = '';
  export let powerActive: boolean;
  export let busy: boolean;
  export let connectionTestState: 'idle' | 'testing' | 'success' | 'failed';
  export let onPower: () => void;
  export let onTest: () => void;

  $: checking = state === 'checking';
  $: missing = state === 'missing';
  $: install = missing && !!installHint;
  $: pending = checking || state === 'starting' || state === 'switching' || state === 'stopping';
  $: helper = checking ? verifying : missing ? ui('runtimeHelperNotInstalled')
    : ui(helperStatus === 'connected' ? 'connected' : helperStatus === 'connecting' ? 'connecting' : 'disconnected');
  $: subtitle = missing ? installHint || ui('helperNotRunnable') : checking ? verifying
    : state === 'disconnected' ? ui('runtimeReconnectHint') : state === 'off' && !powerActive ? ui('runtimeOffDetail')
    : state === 'starting' ? ui('runtimeStartingDetail') : state === 'running' ? current : '';
  $: testing = connectionTestState === 'testing';
  $: success = connectionTestState === 'success';
  $: failed = connectionTestState === 'failed';

  // Keep the summary in view when the newly opened content exceeds the remaining space.
  function reveal(event: Event) {
    const section = event.currentTarget as HTMLDetailsElement;
    const body = section.closest('.drawer-body');
    if (!section.open || !body) return;
    const rect = section.getBoundingClientRect();
    const viewport = body.getBoundingClientRect();
    body.scrollTop += Math.max(0, Math.min(rect.top - viewport.top, rect.bottom - viewport.bottom + 8));
  }
</script>

<div class="runtime-center" class:install>
  <div class="power-summary" data-state={state} class:helper-install-card={missing || checking}
    aria-busy={checking} role={checking ? 'status' : undefined}>
    <div class="power-orb" class:on={state === 'running'} class:pending
      class:warning={state === 'disconnected'} class:error={state === 'error' || (missing && !install)} aria-hidden="true">
      <Icon size={24} name={pending ? 'loader-circle' : state === 'running' ? 'activity'
        : state === 'disconnected' ? 'unplug' : install ? 'download' : state === 'off' ? 'power' : 'circle-alert'} />
    </div>
    <div>
      <h2 aria-live="polite">{state === 'disconnected' ? ui('statusConnectionLost') : title}</h2>
      {#if subtitle}<p>{subtitle}</p>{/if}
      {#if missing && installError}<div class="runtime-notice error" role="alert">{installError}</div>{/if}
      {#if error && (!missing || error !== installError)}<div class="runtime-notice error" role="alert">{error}</div>{/if}
    </div>
  </div>
  {#if permissionUnknown}
    <p class="runtime-notice warning runtime-permission-warning" role="status"><Icon name="triangle-alert" size={15} />{ui('runtimePermissionUnknownHint')}</p>
  {/if}
  {#if notice}<p class="runtime-notice" role="status">{notice}</p>{/if}
  {#if install}<slot name="install" />{/if}

  <div class="runtime-overview">
    <div class="power-actions runtime-actions">
      <button type="button" class="apply" data-action={powerActive ? 'stop' : 'start'}
        disabled={busy || checking || (!powerActive && missing)} on:click={onPower}>
        <Icon name="power" size={15} />{powerActive ? ui('closeFeature') : ui('openFeature')}
      </button>
      <button type="button" class="quiet connection-test" class:testing class:success class:failed
        aria-live="polite" disabled={helperStatus !== 'connected' || testing} on:click={onTest}>
        <Icon name={testing ? 'loader-circle' : success ? 'circle-check' : failed ? 'circle-alert' : 'cable'} size={15} />
        <span>{ui(testing ? 'connectionTesting' : success ? 'connectionOk' : failed ? 'connectionFailed' : 'connectionTest')}</span>
      </button>
    </div>

    <dl class="power-facts" aria-label={ui('currentState')}>
      <div class="runtime-card" title={ui('runtimeRulesBrief')}>
        <dt><Icon name="power" />{ui('masterState')}</dt>
        <dd class:on={enabled}>{ui(enabled ? 'masterOn' : 'masterOffState')}</dd>
      </div>
      <div class="runtime-card" title={ui('runtimeHelperBrief')}>
        <dt><Icon name="cpu" />{ui('helperSection')}</dt>
        <dd class:on={!checking && !missing && helperStatus === 'connected'}
          class:warning={missing || (!checking && enabled && helperStatus === 'disconnected')}>{helper}</dd>
      </div>
      {#if !missing}
        <div class="runtime-recent"><dt><Icon name="history" />{ui('recentAction')}</dt><dd>{recentAction}</dd></div>
      {/if}
    </dl>
  </div>

  <details class="runtime-details" on:toggle={reveal}>
    <summary>
      <Icon name="monitor-cog" /><b>{ui('runtimeDetails')}</b>
      <span>{missing ? ui('runtimeRequiredVersion') : ui('helperSection')} {version}</span>
      <Icon name="chevron-down" size={15} />
    </summary>
    <div class="runtime-details-body">
      {#if helperPlatform}
        <div class="runtime-platform">
          <span>{ui('runtimePlatform')}</span>
          <div>{helperPlatform.system} · {helperPlatform.architecture}{helperPlatform.session ? ' · ' + helperPlatform.session : ''}<br />{capabilities}</div>
        </div>
      {/if}
      {#if missing}<div class="runtime-recent"><span>{ui('recentAction')}</span><span>{recentAction}</span></div>{/if}
      <div class="status-rail" class:error={Boolean(error)}><span>{ui('currentState')}</span><strong aria-live="polite">{current}</strong></div>
      <code>{directory}</code>
      <div class="runtime-tools"><slot name="tools" /></div>
    </div>
  </details>
  <slot />
</div>

<style>
  :global(.drawer.runtime-drawer) { grid-template-rows: auto minmax(0, 1fr); }
  :global(.runtime-drawer .drawer-head) { min-height: 43px; background: var(--panel); padding: 0 12px 0 17px; }
  :global(.runtime-drawer .drawer-heading) { display: flex; align-items: center; flex-wrap: wrap; gap: 0 12px; }
  :global(.runtime-drawer .drawer-body) { padding: 0 17px calc(10px + env(safe-area-inset-bottom)); scrollbar-gutter: auto; }
  .runtime-center {
    --ok: var(--green);
    --caution: var(--amber);
    --issue: var(--danger);
    --row-height: 48px;
    overflow-wrap: anywhere;
  }
  :global([data-theme="light"]) .runtime-center {
    --ok: color-mix(in srgb, var(--green) 78%, var(--ink));
    --caution: color-mix(in srgb, var(--amber) 80%, var(--ink));
    --issue: color-mix(in srgb, var(--danger) 87%, var(--ink));
  }
  .power-summary { display: flex; gap: 14px; align-items: center; padding: 24px 2px 20px; min-height: 98px; }
  .power-summary > div:last-child { min-width: 0; }
  .power-summary h2 { margin: 0; font-size: var(--fs-xl); line-height: 1.45; font-weight: 650; }
  .power-summary p { color: var(--muted); font-size: var(--fs-sm); margin: 4px 0 0; line-height: 1.55; }
  .power-orb {
    flex: none; display: grid; place-items: center; width: 46px; height: 46px;
    border-radius: 50%; background: var(--surface); color: var(--muted);
    border: 1px solid color-mix(in srgb, currentColor 18%, transparent);
  }
  .power-orb.on { color: var(--ok); background: var(--green-bg); }
  .power-orb.warning { color: var(--caution); background: var(--amber-bg); }
  .power-orb.error { color: var(--issue); background: var(--danger-bg); }
  .install .power-orb, .pending { color: var(--accent-soft); background: var(--accent-bg); }
  .power-summary .runtime-notice.error { padding: 0; margin: 4px 0 0; border: none; color: var(--issue); background: none; }
  .runtime-permission-warning { display: flex; align-items: center; gap: 7px; padding: 8px; border-radius: var(--radius-xs); background: var(--amber-bg); color: var(--caution); }
  .runtime-actions { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 9px; }
  .runtime-center :global(.power-actions button) {
    display: flex; align-items: center; justify-content: center; gap: 6px;
    overflow-wrap: anywhere; white-space: normal; min-width: 0; min-height: 35px; margin: 0;
    border-radius: var(--radius-xs); padding: 5px 7px; line-height: 1.4; font-size: var(--fs-md); font-weight: 500;
    border: 1px solid var(--line-strong); background: var(--panel); color: var(--ink); box-shadow: none;
  }
  .runtime-center :global(.power-actions button:hover:enabled) { background: var(--surface); border-color: var(--faint); }
  .runtime-center :global(.power-actions .apply:not([data-action="stop"]):enabled) { border-color: transparent; background: var(--accent-strong); color: var(--button-text); }
  .runtime-center :global(.power-actions .apply:not([data-action="stop"]):hover:enabled) { border-color: transparent; background: var(--accent); }
  .runtime-center .runtime-actions .connection-test:enabled { color: var(--accent-soft); border-color: var(--accent-line); background: color-mix(in srgb, var(--accent-bg) 52%, transparent); }
  .runtime-center .runtime-actions .connection-test:hover:enabled { border-color: var(--accent-line); background: var(--accent-bg); }
  .runtime-center .runtime-actions .connection-test.success { color: var(--ok); }
  .runtime-center .runtime-actions .connection-test.failed { color: var(--issue); }
  .runtime-center :global(.power-actions button:disabled) { cursor: not-allowed; color: var(--muted); border-color: var(--line); background: var(--surface); opacity: .65; }
  @media (max-width: 700px) {
    :global(.runtime-drawer .drawer-body) { padding-inline: 12px; }
    .runtime-center :global(.power-actions button) { font-size: var(--fs-sm); gap: 4px; padding-inline: 3px; }
    .power-summary { gap: 10px; }
    .runtime-details-body { padding-left: 0; }
  }
  @media (prefers-reduced-motion: no-preference) {
    .pending :global(svg), .testing :global(svg) { animation: spin calc(3 * var(--dur-slow)) linear infinite; }
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  .power-facts { margin: 21px 0 13px; border-top: 1px solid var(--line-strong); }
  .power-facts > div, dt, summary { display: flex; align-items: center; gap: 10px; }
  .power-facts > div, summary { position: relative; min-height: var(--row-height); }
  .power-facts > div + div::before { content: ''; position: absolute; inset: 0 0 auto 27px; border-top: 1px solid var(--line); }
  dt, summary b { flex: none; font-weight: 500; }
  dt :global(svg), summary :global(svg) { color: var(--muted); }
  dd, summary span { margin: 0 0 0 auto; padding: 4px 0; color: var(--muted); text-align: right; font-size: var(--fs-sm); line-height: 1.55; }
  .runtime-card dd { display: flex; align-items: center; gap: 7px; }
  .runtime-card dd::before { content: ''; flex: none; height: 6px; width: 6px; background: currentColor; border-radius: 50%; }
  dd.on { color: var(--ok); }
  dd.warning { color: var(--caution); }
  .install, .runtime-center:has(> .runtime-notice) { --row-height: 40px; }
  .runtime-overview { display: grid; grid-template-columns: minmax(0, 1fr); }
  .install .power-facts { grid-row: 1; margin: 0 0 10px; }
  .install .runtime-actions { margin-bottom: 10px; }
  .runtime-center:has(> .runtime-notice) .power-facts { margin: 13px 0 6px; }
  .runtime-center:has(> .runtime-notice) .power-summary { padding-block: 16px; min-height: 78px; }
  .runtime-details { border-top: 1px solid var(--line-strong); }
  summary { cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary::before { position: absolute; content: ''; inset: 4px -6px; border-radius: var(--radius-xs); pointer-events: none; }
  summary:hover::before { background: var(--hover); }
  summary:focus-visible { outline: 2px solid var(--accent-soft); outline-offset: 2px; }
  details[open] summary :global(svg:last-child) { transform: rotate(180deg); }
  details[open] summary b, details[open] summary :global(svg:first-child) { color: var(--accent-soft); font-weight: 600; }
  .runtime-details-body { padding: 0 0 12px 27px; font-size: var(--fs-sm); line-height: 1.5; }
  .runtime-details-body > div { display: flex; justify-content: space-between; align-items: baseline; text-align: right; gap: 8px; min-height: 28px; }
  .runtime-platform { padding-bottom: 8px; }
  .runtime-details-body > div > span:first-child { flex: none; color: var(--muted); }
  strong { font-weight: 500; }
  .status-rail.error strong { color: var(--issue); }
  code { display: block; color: var(--muted); background: var(--surface); padding: 7px 9px; margin: 4px 0 8px; border-radius: var(--radius-xs); user-select: text; }
  .runtime-tools { flex-wrap: wrap; }
  .runtime-tools :global(button) { display: flex; align-items: center; gap: 4px; border: 0; min-height: 28px; padding: 0; background: none; color: var(--accent-soft); font-size: inherit; }
  .runtime-tools :global(button.danger) { color: var(--issue); }
  .runtime-tools :global(button:hover) { text-decoration: underline; text-underline-offset: 3px; }
  .runtime-tools :global(button:disabled) { opacity: .5; cursor: not-allowed; }
</style>
