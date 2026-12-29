<script lang="ts">
  import { changed } from './motion';
  import { onMount } from 'svelte';
  import { ConfigSync, syncError, type SyncConnection, type SyncResponse } from './config-sync';
  import Icon from './SettingsIcon.svelte';
  export let client: ConfigSync;
  export let english = false;
  const defaults: SyncConnection = {provider:'jianguo',url:'https://dav.jianguoyun.com/dav/',username:'',directory:'convenient-window',name:'default',automatic:false};
  let form={...defaults}, password='', busy=false, loading=true;
  let editing = false;
  let automaticDraft:boolean|null=null;
  let confirm:'sync'|'upload'|'download'|'restore'|null=null;
  let message: [string, string] | string = '';
  let status:SyncResponse=client.status;
  $: text=(zh:string,en:string)=>english?en:zh;
  $: changedAccount=!status.connection || form.provider!==status.connection.provider || form.url!==status.connection.url || form.username!==status.connection.username;
  $: changedTarget=changedAccount || !!password || form.directory!==status.connection?.directory || form.name!==status.connection?.name;
  $: automatic=automaticDraft ?? status.connection?.automatic ?? false;
  $: unsaved=changedTarget || automatic!==status.connection?.automatic;
  $: if(unsaved && confirm!=='restore') confirm=null;
  $: working=busy || loading;
  $: paused=!!status.connection && !!status.conditional && !status.connection.automatic;
  $: conflict=status.state==='conflict' || ['conflict','preconditionFailed'].includes(status.error?.code??'');
  $: issue=conflict ? status.error?.code??'conflict' : status.error?.code??(typeof message==='string'?message:'');
  $: lastSync=status.lastSync ? new Date(status.lastSync) : null;
  $: summary=issue ? (conflict?text('同步冲突','Sync conflict'):text('同步错误','Sync error'))
    : working ? text('正在处理…','Working…')
    : !status.connection ? text('未配置','Not configured')
    : paused ? text('自动同步暂停','Auto-sync paused')
    : status.conditional ? text('已连接','Connected') : text('已配置 · 手动模式','Configured · Manual mode');
  function loadSaved(){form={...(client.status.connection ?? defaults)};automaticDraft=null;}
  onMount(()=>{
    const stop=client.subscribe(()=>{busy=client.busy;status={...client.status};});
    void client.opened().catch(e=>{message=e instanceof Error?e.message:'unavailable';}).finally(()=>{loadSaved();loading=false;});
    return stop;
  });
  async function connection(action:'save'|'test'|'clear'){
    message='';confirm=null;
    try{
      const draft={...form,automatic:!changedTarget && automatic};
      const r=await client.connection(action,action==='clear'?undefined:draft,password||undefined);
      if(action==='clear'){loadSaved();password='';message=['连接配置已清除，本机配置与云端文件已保留。','Connection removed. Local settings and cloud files are retained.'];}
      if(action==='save'){password='';loadSaved();message=status.conditional?['连接已保存。','Connection saved.']:['连接已保存。请测试连接后按需开启自动同步。','Connection saved. Test it before enabling automatic sync.'];}
      if(action==='test'){
        if(!changedTarget && !status.conditional)automaticDraft=null;
        message=r.conditional?['连接和条件写入验证通过。','Connection and conditional writes verified.']:'manualOnly';
      }
    }catch(e){message=e instanceof Error?e.message:'unavailable';}
  }
  async function transfer(direction:'sync'|'upload'|'download'){
    message='';confirm=null;
    try{
      const r=await client.synchronize(direction);
      message=r.state==='initial'?['首次同步，请选择上传本机配置或下载云端配置。','Choose Upload or Download for the first sync.']:['同步完成。','Sync completed.'];
    }catch(e){message=e instanceof Error?e.message:'unavailable';}
  }
  async function restore(){
    message='';confirm=null;automaticDraft=null;
    try{
      await client.restore();
      message=['已恢复本机备份，未更改云端。自动同步暂停，重启后仍有效。','Local backup restored. The cloud copy was not changed. Automatic sync stays paused after restart.'];
    }catch(e){message=e instanceof Error?e.message:'storageFailed';}
  }
  function provider(){password='';automaticDraft=null;form={...form,url:form.provider==='jianguo'?defaults.url:''};}
</script>

<details name="settings-group" class="webdav-panel">
  <summary aria-live="polite">
    <Icon name="cloud"/><b>{text('WebDAV 云同步','WebDAV cloud sync')}</b>
    <span class="group-value" class:issue={!!issue} class:connected={!issue && !working && status.conditional && status.connection?.automatic}>{summary}</span>
    <Icon name="chevron-down" size={15}/>
  </summary>
  <div class="sync-body">
    {#if status.connection}
      <div class="sync-meta">
        <div>
          <strong>{status.connection.provider === 'jianguo' ? text('坚果云','Nutstore') : text('自定义 WebDAV','Custom WebDAV')}</strong>
          {#if lastSync && !Number.isNaN(lastSync.getTime())}
            <div class="sync-hint">{text('上次同步　','Last sync ')}<time datetime={lastSync.toISOString()}>{lastSync.toLocaleString(english?'en-US':'zh-CN',{dateStyle:'short', timeStyle:'short'})}</time></div>
          {/if}
        </div>
        <button type="button" class="edit" aria-expanded={editing} aria-controls="sync-editor" on:click={()=>{editing=!editing;confirm=null;}}>
          <Icon name="settings-2" size={15}/>{editing?text('收起设置','Collapse'):text('连接设置','Connection')}
        </button>
      </div>
    {/if}
    <div id="sync-editor" hidden={!!status.connection && !editing}>
      <p class="sync-description">{text('同步功能配置、手势、主题和语言。显示器、窗口布局、总开关和启动权限保留在本机。','Sync features, gestures, theme and language. Displays, layouts, the master switch and startup permissions stay local.')}</p>
      <div class="sync-fields">
        <label for="sync-provider">{text('服务商','Provider')}</label><select id="sync-provider" bind:value={form.provider} on:change={provider} disabled={working}><option value="jianguo">{text('坚果云','Nutstore')}</option><option value="custom">{text('自建 / 自定义 WebDAV','Self-hosted / custom WebDAV')}</option></select>
        <label for="sync-url">{text('服务器地址','Server URL')}</label><input id="sync-url" bind:value={form.url} spellcheck="false" placeholder="https://example.com/dav/" disabled={working} />
        <label for="sync-user">{text('WebDAV 账户','Account')}</label><input id="sync-user" bind:value={form.username} autocomplete="off" disabled={working} />
        <label for="sync-password">{text('应用密码','App password')}</label><input id="sync-password" type="password" bind:value={password} autocomplete="new-password" placeholder={status.hasPassword && !changedAccount?text('已保存；留空保持原密码','Saved; leave blank to keep'):text('填写 WebDAV 应用密码','Enter an app password')} disabled={working} />
        <p class="sync-hint">{form.provider==='jianguo'?text('请在坚果云「账户信息 → 安全选项 → 第三方应用管理」生成应用密码。','Generate an app password in Nutstore account security settings.'):text('填写服务提供的 HTTPS WebDAV 地址；保留证书校验。','Use the server’s HTTPS WebDAV URL. Certificate verification stays enabled.')}</p>
        <label for="sync-directory">{text('远程根目录','Remote directory')}</label><input id="sync-directory" bind:value={form.directory} disabled={working} />
        <label for="sync-name">{text('同步配置名','Configuration name')}</label><input id="sync-name" bind:value={form.name} disabled={working} />
        <p class="sync-hint">{text('需要互通的设备使用相同目录和配置名。','Use the same directory and name on all devices.')}</p>
        <p class="sync-hint">{text('默认关闭。先保存并测试连接；修改开关后点击保存。两端都有修改时暂停。','Off by default. Save and test first; save again after changing this switch. Conflicting edits pause sync.')}</p>
      </div>
      <div class="sync-actions">
        <button type="button" disabled={working} on:click={()=>connection('test')}>{text('测试连接','Test connection')}</button>
        <button type="button" disabled={working} on:click={()=>connection('save')}>{text('保存配置','Save connection')}</button>
        <button type="button" disabled={working} on:click={()=>connection('clear')}>{text('清除连接','Clear connection')}</button>
      </div>
    </div>
    {#if paused}
      <p class="sync-notice">{text('自动同步不会自行开启。勾选「自动同步」并保存可继续自动同步；也可手动上传或下载，自动同步仍保持暂停。','Automatic sync will not start on its own. Select Automatic sync and save to resume, or Upload or Download manually without resuming it.')}</p>
    {/if}
    <label class="sync-toggle">
      <span>{text('自动同步','Automatic sync')}</span>
      <span class="mini-switch"><input id="sync-auto" type="checkbox" role="switch" checked={!changedTarget && automatic} on:change={e=>automaticDraft=e.currentTarget.checked} disabled={working || changedTarget || !status.conditional}/><span aria-hidden="true"></span></span>
    </label>
    {#if status.connection && unsaved && !editing}
      <div class="sync-actions">
        {#if changedTarget}
          <button type="button" on:click={()=>editing=true}>{text('编辑连接','Edit connection')}</button>
        {:else}
          <button type="button" disabled={working} on:click={()=>connection('save')}>{text('保存配置','Save connection')}</button>
        {/if}
      </div>
    {/if}
    <div class="sync-state" use:changed={status.error?.code ?? status.state} aria-live="polite" data-state={status.error?.code??status.state}>
      {#if issue}<p class="issue">{syncError(issue,english)}</p>{/if}
      {#if status.connection && unsaved}<small>{text('连接已修改，保存后才能传输。','Save the edited connection before transferring.')}</small>{/if}
      {#if Array.isArray(message)}<p>{text(...message)}</p>{/if}
    </div>
    <div class="sync-actions transfer">
      <button class="primary" type="button" disabled={working || unsaved || !status.connection || !status.conditional || conflict} on:click={()=>paused?confirm='sync':transfer('sync')}><Icon name="refresh-cw" size={15}/>{text('立即同步','Sync now')}</button>
      <button type="button" disabled={working || unsaved || !status.connection} on:click={()=>confirm='upload'}><Icon name="upload" size={15}/>{text('上传到云端','Upload')}</button>
      <button type="button" disabled={working || unsaved || !status.connection} on:click={()=>confirm='download'}><Icon name="download" size={15}/>{text('从云端下载','Download')}</button>
      <button class="restore" type="button" disabled={working} on:click={()=>confirm='restore'}><Icon name="history" size={15}/>{text('恢复本机备份','Restore local backup')}</button>
    </div>
  {#if confirm}
    <div class="sync-notice" role="group" aria-label={text('确认同步操作','Confirm sync action')}>
      {#if confirm==='restore'}
        <p>{text('将用上次下载前的备份替换本机配置。不会覆盖云端；自动同步将暂停，重启后仍有效。','Replace this device’s settings with the backup made before the last download? The cloud copy will not change. Automatic sync will stay paused after restart.')}</p>
      {:else if confirm==='sync'}
        <p>{text('继续本次同步？可能更新云端或本机配置，但不会重新开启自动同步。','Continue this sync? It may update the cloud or local settings, but it will not re-enable automatic sync.')}</p>
      {:else if confirm==='upload'}
        <p>{text('使用本机配置更新云端？覆盖前会保留云端副本。','Replace the cloud configuration with this device? A copy is saved first.')}</p>
        {#if !status.conditional}<p>{text('当前服务器未验证条件写入，请避免其他设备同时上传。','Conditional writes are unverified. Avoid simultaneous uploads.')}</p>{/if}
      {:else}
        <p>{text('使用云端配置更新本机？覆盖前会备份本机配置。','Apply the cloud configuration here? Local settings are backed up first.')}</p>
      {/if}
      <div class="sync-actions">
        <button type="button" disabled={working || (confirm!=='restore' && unsaved)} on:click={()=>confirm==='restore'?restore():confirm && transfer(confirm)}>{confirm==='restore'?text('确认恢复','Confirm restore'):text('确认继续','Continue')}</button>
        <button type="button" on:click={()=>confirm=null}>{text('取消','Cancel')}</button>
      </div>
    </div>
  {/if}
  </div>
</details>

<style>
  .sync-body { overflow-wrap: anywhere; font-size: var(--fs-md); }
  .issue { color: var(--danger); }
  .connected { color: var(--green); }
  .connected::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: currentColor; }
  .sync-meta, .sync-toggle { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .sync-meta { padding: 6px 0 9px; }
  .sync-meta strong { font-weight: 600; }
  .sync-toggle { min-height: 36px; cursor: pointer; }
  .mini-switch input:disabled + span { opacity: .45; cursor: default; }
  .sync-description, .sync-hint, .sync-state { color: var(--muted); font-size: var(--fs-sm); line-height: 1.55; }
  .sync-description { margin: 0 0 10px; }
  .sync-fields { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 7px 9px; font-size: var(--fs-sm); align-items: center; }
  .sync-fields input, .sync-fields select { min-width: 0; width: 100%; padding: 6px 7px; background: var(--panel); color: inherit; border: 1px solid var(--line-strong); border-radius: 6px; font: inherit; }
  .sync-hint { margin: 2px 0; grid-column: 1 / -1; }
  .sync-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 8px; }
  button { display: flex; align-items: center; justify-content: center; gap: 5px; background: transparent; border: 1px solid var(--line-strong); color: inherit; border-radius: 6px; min-height: 32px; padding: 5px 7px; font-size: var(--fs-sm); white-space: normal; }
  .sync-actions button { flex: 1; }
  .transfer { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .transfer .primary, .restore { grid-column: 1 / -1; }
  .edit, .restore { color: var(--muted); border-color: transparent; }
  .edit { color: var(--accent-soft); flex: none; }
  button:disabled { opacity: .5; cursor: default; }
  button:hover:not(:disabled) { background: var(--hover); }
  button.primary { background: var(--accent-strong); color: var(--button-text); border-color: transparent; }
  button.primary:hover:not(:disabled) { background: var(--accent); }
  input:focus-visible, select:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .sync-state p { margin: 8px 0 0; }
  .sync-notice { margin: 8px 0; padding: 8px 10px; border-inline-start: 2px solid var(--accent); border-radius: 4px; background: var(--surface); line-height: 1.55; font-size: var(--fs-sm); }
  .sync-notice p { margin: 0; }
  .sync-notice p+p { margin-top: 6px; }
</style>
