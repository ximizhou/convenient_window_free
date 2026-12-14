<script lang="ts">
  import { onMount } from 'svelte';
  import { ConfigSync, syncError, type SyncConnection, type SyncResponse } from './config-sync';
  export let client: ConfigSync;
  export let english = false;
  const defaults: SyncConnection = {provider:'jianguo',url:'https://dav.jianguoyun.com/dav/',username:'',directory:'convenient-window',name:'default',automatic:false};
  let form={...defaults}, password='', busy=false, loading=true;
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

<details class="webdav-panel">
  <summary aria-live="polite">
    <span class="sync-title">{text('WebDAV 云同步','WebDAV cloud sync')}</span>
    <span class="sync-summary" class:issue={!!issue}>
      <strong>{summary}</strong>
      {#if lastSync && !Number.isNaN(lastSync.getTime())}
        <span>{text('上次完成：','Last completed: ')}<time datetime={lastSync.toISOString()}>{lastSync.toLocaleString(english?'en-US':'zh-CN')}</time></span>
      {/if}
    </span>
  </summary>
  <div class="sync-body">
  <p class="sync-description">{text('同步功能配置、手势、主题和语言。显示器、窗口布局、总开关和启动权限保留在本机。','Sync features, gestures, theme and language. Displays, layouts, the master switch and startup permissions stay local.')}</p>
  {#if paused}
    <p class="sync-notice">{text('自动同步不会自行开启。勾选「自动同步」并保存可继续自动同步；也可手动上传或下载，自动同步仍保持暂停。','Automatic sync will not start on its own. Select Automatic sync and save to resume, or Upload or Download manually without resuming it.')}</p>
  {/if}
  <div class="sync-fields">
    <label for="sync-provider">{text('服务商','Provider')}</label><select id="sync-provider" bind:value={form.provider} on:change={provider} disabled={working}><option value="jianguo">{text('坚果云','Nutstore')}</option><option value="custom">{text('自建 / 自定义 WebDAV','Self-hosted / custom WebDAV')}</option></select>
    <label for="sync-url">{text('服务器地址','Server URL')}</label><input id="sync-url" bind:value={form.url} spellcheck="false" placeholder="https://example.com/dav/" disabled={working} />
    <label for="sync-user">{text('WebDAV 账户','Account')}</label><input id="sync-user" bind:value={form.username} autocomplete="off" disabled={working} />
    <label for="sync-password">{text('应用密码','App password')}</label><input id="sync-password" type="password" bind:value={password} autocomplete="new-password" placeholder={status.hasPassword && !changedAccount?text('已保存；留空保持原密码','Saved; leave blank to keep'):text('填写 WebDAV 应用密码','Enter an app password')} disabled={working} />
    <p class="sync-hint">{form.provider==='jianguo'?text('请在坚果云「账户信息 → 安全选项 → 第三方应用管理」生成应用密码。','Generate an app password in Nutstore account security settings.'):text('填写服务提供的 HTTPS WebDAV 地址；保留证书校验。','Use the server’s HTTPS WebDAV URL. Certificate verification stays enabled.')}</p>
    <label for="sync-directory">{text('远程根目录','Remote directory')}</label><input id="sync-directory" bind:value={form.directory} disabled={working} />
    <label for="sync-name">{text('同步配置名','Configuration name')}</label><input id="sync-name" bind:value={form.name} disabled={working} />
    <p class="sync-hint">{text('需要互通的设备使用相同目录和配置名。','Use the same directory and name on all devices.')}</p>
    <label class="sync-toggle"><input id="sync-auto" type="checkbox" checked={!changedTarget && automatic} on:change={e=>automaticDraft=e.currentTarget.checked} disabled={working || changedTarget || !status.conditional} /><span>{text('自动同步','Automatic sync')}</span></label>
    <p class="sync-hint">{text('默认关闭。先保存并测试连接；修改开关后点击保存。两端都有修改时暂停。','Off by default. Save and test first; save again after changing this switch. Conflicting edits pause sync.')}</p>
  </div>
  <div class="sync-actions">
    <button type="button" disabled={working} on:click={()=>connection('test')}>{text('测试连接','Test connection')}</button>
    <button type="button" disabled={working} on:click={()=>connection('save')}>{text('保存配置','Save connection')}</button>
    <button type="button" disabled={working} on:click={()=>connection('clear')}>{text('清除连接','Clear connection')}</button>
  </div>
  <div class="sync-state" aria-live="polite" data-state={status.error?.code??status.state}>
    {#if issue}<p class="issue">{syncError(issue,english)}</p>{/if}
    {#if status.connection && unsaved}<small>{text('连接已修改，保存后才能传输。','Save the edited connection before transferring.')}</small>{/if}
    {#if Array.isArray(message)}<p>{text(...message)}</p>{/if}
  </div>
  <div class="sync-actions transfer">
    <button class="primary" type="button" disabled={working || unsaved || !status.connection || !status.conditional || conflict} on:click={()=>paused?confirm='sync':transfer('sync')}>{text('立即同步','Sync now')}</button>
    <button type="button" disabled={working || unsaved || !status.connection} on:click={()=>confirm='upload'}>{text('上传到云端','Upload')}</button>
    <button type="button" disabled={working || unsaved || !status.connection} on:click={()=>confirm='download'}>{text('从云端下载','Download')}</button>
    <button type="button" disabled={working} on:click={()=>confirm='restore'}>{text('恢复本机备份','Restore local backup')}</button>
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
  .webdav-panel{container-type:inline-size;min-width:0;margin-top:18px;padding:8px 0;border-top:1px solid var(--line,#8884);font-size:13px}
  summary{cursor:pointer;padding:7px 4px;border-radius:6px;overflow-wrap:anywhere}
  .sync-title{font-size:15px;font-weight:650;margin-inline-end:10px}
  .sync-summary{display:inline-flex;flex-wrap:wrap;gap:2px 8px;max-width:100%;color:var(--muted,inherit);font-size:12px}
  .sync-summary strong{font-weight:600}.issue{color:var(--danger,inherit)}
  .sync-body{padding-top:8px;overflow-wrap:anywhere}
  .sync-description,.sync-hint,.sync-state{color:var(--muted,inherit);line-height:1.55}
  .sync-description{margin:0 0 12px}
  .sync-fields{display:grid;grid-template-columns:minmax(0,1fr);gap:6px;align-items:center;padding:12px;border:1px solid var(--line,#8884);border-radius:8px;background:var(--surface,#8881)}
  .sync-fields>label:not(.sync-toggle):not(:first-child){margin-top:4px}
  input:not([type=checkbox]),select{min-width:0;width:100%;box-sizing:border-box;padding:7px 9px;background:var(--surface,#8881);color:inherit;border:1px solid #8886;border-radius:6px;font:inherit}
  .sync-hint{margin:0;font-size:12px}.sync-toggle{display:flex;gap:8px;align-items:center}.sync-toggle input{position:static;width:16px;height:16px;flex:none;accent-color:var(--accent,#6b8dff)}
  .sync-actions{display:flex;flex-wrap:wrap;gap:6px;margin-top:10px}
  button{max-width:100%;background:transparent;border:1px solid #8886;color:inherit;border-radius:6px;padding:6px 9px;font:inherit;cursor:pointer;white-space:normal}
  button:disabled{opacity:.5;cursor:default}button:hover:not(:disabled){background:#8882}button.primary{border-color:var(--accent,#6b8dff);font-weight:650}
  summary:focus-visible,button:focus-visible,input:focus-visible,select:focus-visible{outline:2px solid var(--accent,#6b8dff);outline-offset:2px}
  .sync-state p{margin:8px 0 0}.sync-notice{margin:10px 0;padding:9px 11px;border-inline-start:2px solid var(--accent,#6b8dff);border-radius:4px;background:#8882;line-height:1.55}.sync-notice p{margin:0}.sync-notice p+p{margin-top:6px}
  @container (min-width:480px){
    .sync-fields{grid-template-columns:minmax(0,124px) minmax(0,1fr);gap:8px 12px}
    .sync-hint,.sync-toggle{grid-column:2}.sync-fields>label:not(.sync-toggle):not(:first-child){margin-top:0}
  }
</style>
