<script lang="ts">
  import { onMount } from 'svelte';
  import { ConfigSync, syncError, type SyncConnection, type SyncResponse } from './config-sync';
  export let client: ConfigSync;
  export let english = false;
  const defaults: SyncConnection = {provider:'jianguo',url:'https://dav.jianguoyun.com/dav/',username:'',directory:'convenient-window',name:'default',automatic:false};
  let form={...defaults}, password='', busy=false, confirm:'upload'|'download'|null=null;
  let message: [string, string] | string = '';
  let status:SyncResponse=client.status;
  $: text=(zh:string,en:string)=>english?en:zh;
  $: changedAccount=!status.connection || form.provider!==status.connection.provider || form.url!==status.connection.url || form.username!==status.connection.username;
  $: changedTarget=changedAccount || !!password || form.directory!==status.connection?.directory || form.name!==status.connection?.name;
  $: unsaved=changedTarget || form.automatic!==status.connection?.automatic;
  $: if(unsaved) confirm=null;
  function loadSaved(){if(client.status.connection)form={...client.status.connection};}
  onMount(()=>{
    const stop=client.subscribe(()=>{busy=client.busy;status={...client.status};});
    void client.opened().catch(e=>{message=e instanceof Error?e.message:'unavailable';}).finally(loadSaved);
    return stop;
  });
  async function connection(action:'save'|'test'|'clear'){
    message='';confirm=null;
    try{
      const draft={...form,automatic:!changedTarget && form.automatic};
      const r=await client.connection(action,action==='clear'?undefined:draft,password||undefined);
      if(action==='clear'){form={...defaults};password='';message=['连接配置已清除，本机配置与云端文件已保留。','Connection removed. Local settings and cloud files are retained.'];}
      if(action==='save'){password='';loadSaved();message=status.conditional?['连接已保存。','Connection saved.']:['连接已保存。请测试连接后按需开启自动同步。','Connection saved. Test it before enabling automatic sync.'];}
      if(action==='test'){
        if(!changedTarget && !status.conditional)form.automatic=false;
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
  async function restore(){message='';try{await client.restore();message=['已恢复上次下载前的本机配置。','Restored the local configuration saved before the last download.'];}catch(e){message=e instanceof Error?e.message:'storageFailed';}}
  function provider(){password='';form={...form,url:form.provider==='jianguo'?defaults.url:'',automatic:false};}
</script>

<section class="webdav-panel" aria-label={text('WebDAV 云同步','WebDAV cloud sync')}>
  <div class="sync-title"><h2>{text('WebDAV 云同步','WebDAV cloud sync')}</h2><span>0.6.13 · {text('测试版','Preview')}</span></div>
  <p class="sync-description">{text('同步功能配置、手势、主题和语言。显示器、窗口布局、总开关和启动权限保留在本机。','Sync features, gestures, theme and language. Displays, layouts, the master switch and startup permissions stay local.')}</p>
  <div class="sync-fields">
    <label for="sync-provider">{text('服务商','Provider')}</label><select id="sync-provider" bind:value={form.provider} on:change={provider} disabled={busy}><option value="jianguo">{text('坚果云','Nutstore')}</option><option value="custom">{text('自建 / 自定义 WebDAV','Self-hosted / custom WebDAV')}</option></select>
    <label for="sync-url">{text('服务器地址','Server URL')}</label><input id="sync-url" bind:value={form.url} spellcheck="false" placeholder="https://example.com/dav/" disabled={busy} />
    <label for="sync-user">{text('WebDAV 账户','Account')}</label><input id="sync-user" bind:value={form.username} autocomplete="off" disabled={busy} />
    <label for="sync-password">{text('应用密码','App password')}</label><input id="sync-password" type="password" bind:value={password} autocomplete="new-password" placeholder={status.hasPassword && !changedAccount?text('已保存；留空保持原密码','Saved; leave blank to keep'):text('填写 WebDAV 应用密码','Enter an app password')} disabled={busy} />
    <p class="sync-hint">{form.provider==='jianguo'?text('请在坚果云「账户信息 → 安全选项 → 第三方应用管理」生成应用密码。','Generate an app password in Nutstore account security settings.'):text('填写服务提供的 HTTPS WebDAV 地址；保留证书校验。','Use the server’s HTTPS WebDAV URL. Certificate verification stays enabled.')}</p>
    <label for="sync-directory">{text('远程根目录','Remote directory')}</label><input id="sync-directory" bind:value={form.directory} disabled={busy} />
    <label for="sync-name">{text('同步配置名','Configuration name')}</label><input id="sync-name" bind:value={form.name} disabled={busy} />
    <p class="sync-hint">{text('需要互通的设备使用相同目录和配置名。','Use the same directory and name on all devices.')}</p>
    <label for="sync-auto">{text('自动同步','Automatic sync')}</label><label class="sync-toggle"><input id="sync-auto" type="checkbox" checked={!changedTarget && form.automatic} on:change={e=>form.automatic=e.currentTarget.checked} disabled={busy || changedTarget || !status.conditional || !status.connection} /><span>{text('保存后同步；打开面板时检查','Sync after saving; check when opening this panel')}</span></label>
    <p class="sync-hint">{text('默认关闭。先保存并测试连接；修改开关后点击保存。两端都有修改时暂停。','Off by default. Save and test first; save again after changing this switch. Conflicting edits pause sync.')}</p>
  </div>
  <div class="sync-actions">
    <button type="button" disabled={busy} on:click={()=>connection('test')}>{text('测试连接','Test connection')}</button>
    <button type="button" disabled={busy} on:click={()=>connection('save')}>{text('保存配置','Save connection')}</button>
    <button type="button" disabled={busy} on:click={()=>connection('clear')}>{text('清除连接','Clear connection')}</button>
  </div>
  <div class="sync-state" aria-live="polite" data-state={status.error?.code??status.state}>
    <strong>{busy?text('正在处理…','Working…'):status.error?syncError(status.error.code,english):!status.connection?text('尚未配置','Not configured'):!status.conditional?text('手动备份模式','Manual backup mode'):text('连接已配置','Connection configured')}</strong>
    {#if status.lastSync}<small>{text('上次完成：','Last completed: ')}{new Date(status.lastSync).toLocaleString()}</small>{/if}
    {#if status.connection && unsaved}<small>{text('连接已修改，保存后才能传输。','Save the edited connection before transferring.')}</small>{/if}
    {#if message && message !== status.error?.code}<p role={status.ok?'status':'alert'}>{typeof message==='string'?syncError(message,english):text(...message)}</p>{/if}
  </div>
  {#if confirm}
    <div class="sync-confirm"><p>{confirm==='upload'?text('使用本机配置更新云端？覆盖前会保留云端副本。','Replace the cloud configuration with this device? A copy is saved first.'):text('使用云端配置更新本机？覆盖前会备份本机配置。','Apply the cloud configuration here? Local settings are backed up first.')}</p>
      {#if !status.conditional && confirm==='upload'}<p>{text('当前服务器未验证条件写入，请避免其他设备同时上传。','Conditional writes are unverified. Avoid simultaneous uploads.')}</p>{/if}
      <button type="button" disabled={busy} on:click={()=>transfer(confirm!)}>{text('确认继续','Continue')}</button><button type="button" on:click={()=>confirm=null}>{text('取消','Cancel')}</button>
    </div>
  {/if}
  <div class="sync-actions transfer">
    <button class="primary" type="button" disabled={busy || unsaved || !status.connection || !status.conditional} on:click={()=>transfer('sync')}>{text('立即同步','Sync now')}</button>
    <button type="button" disabled={busy || unsaved || !status.connection} on:click={()=>confirm='upload'}>{text('上传到云端','Upload')}</button>
    <button type="button" disabled={busy || unsaved || !status.connection} on:click={()=>confirm='download'}>{text('从云端下载','Download')}</button>
    <button type="button" disabled={busy} on:click={restore}>{text('恢复本机备份','Restore local backup')}</button>
  </div>
</section>

<style>
  .webdav-panel{margin-top:18px;padding:18px 0;border-top:1px solid var(--border,#8883);font-size:13px}
  .sync-title{display:flex;align-items:center;gap:12px;justify-content:space-between}.sync-title h2{margin:0;font-size:16px}.sync-title span{font-size:11px;opacity:.6}
  .sync-description,.sync-hint{opacity:.65;line-height:1.6}.sync-description{margin:10px 0 20px}
  .sync-fields{display:grid;grid-template-columns:112px minmax(0,1fr);gap:11px 16px;align-items:center;padding:18px;border:1px solid #8882;border-radius:12px;background:#88888808}
  input:not([type=checkbox]),select{min-width:0;width:100%;box-sizing:border-box;padding:9px 11px;background:var(--surface,#8881);color:inherit;border:1px solid #8884;border-radius:6px;font:inherit}
  .sync-hint{grid-column:2;margin:0;font-size:11px}.sync-toggle{display:flex;gap:8px;align-items:center;font-size:12px}.sync-toggle input{position:static;width:16px;height:16px;accent-color:#ee7d24}
  .sync-actions{display:flex;flex-wrap:wrap;gap:8px;margin-top:16px}button{background:transparent;border:1px solid #8884;color:inherit;border-radius:6px;padding:8px 12px;font:inherit;cursor:pointer}button:disabled{opacity:.4;cursor:default}button:hover:not(:disabled){background:#8882}button.primary{background:#ed7c24;color:white;border-color:#ed7c24}button:focus-visible,input:focus-visible,select:focus-visible{outline:2px solid #ed7c24;outline-offset:2px}
  .sync-state{margin-top:18px;display:flex;flex-direction:column;gap:6px;line-height:1.6}.sync-state small{opacity:.6}.sync-state p{margin:0;overflow-wrap:anywhere}.sync-confirm{padding:12px 16px;margin-top:12px;background:#e8a13b15;border:1px solid #e8a13b55;border-radius:8px;line-height:1.6}.sync-confirm p{margin:0 0 10px}.sync-confirm button{margin-right:8px}
  @media(max-width:650px){.sync-fields{grid-template-columns:1fr;gap:8px}.sync-hint{grid-column:1}.sync-fields>label:not(.sync-toggle){margin-top:6px}}
</style>
