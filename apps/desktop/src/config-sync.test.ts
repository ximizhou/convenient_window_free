import { describe,it,expect,vi } from 'vitest';
import { defaultSettings,normalizeSettings } from './settings-store';
import { project,mergePortable,validatePortable,canonical,ConfigSync,SYNC_PROTOCOL,syncError,type SavedConfig,type SyncHost,type SyncResponse } from '../../../shared/config-sync';
const local=():SavedConfig=>({settings:normalizeSettings(structuredClone(defaultSettings)),preferences:{'convenient-window-theme':'dark','convenient-window-language':'zh-CN'},revision:'1'});
const ok=(extra:Partial<SyncResponse>={}):SyncResponse=>({ok:true,version:1,capability:SYNC_PROTOCOL,...extra});
describe('portable configuration contract',()=>{
  it('localizes sync errors and never displays unknown helper codes',()=>{
    expect(syncError('invalidResponse')).toContain('同步助手返回异常');
    expect(syncError('invalidResponse',true)).toContain('invalid response');
    for(const code of ['unauthorized','manualOnly','private-message','constructor']) {
      expect(syncError(code,true)).not.toMatch(/[\u4e00-\u9fff]|private-message|constructor/);
    }
  });
  it('roundtrips normalized schema 9 without device controls or credentials',()=>{
    const saved=local();saved.settings.enabled=false;
    saved.settings.monitorProfiles=[{monitorId:'private-display',hotzones:[]}];
    saved.settings.edgeHide.monitorProfiles=[{monitorId:'private-display',edges:['left']}];
    (saved.settings as any).password='do-not-export';
    const payload=project(saved);expect(validatePortable(payload)).toEqual(payload);
    expect(JSON.stringify(payload)).not.toMatch(/private-display|do-not-export|monitorProfiles/);
    const merged=mergePortable(payload,saved);expect(merged.settings.enabled).toBe(false);expect(merged.settings.monitorProfiles).toEqual(saved.settings.monitorProfiles);
  });
  it('preserves unknown host action values through two hosts',()=>{
    const saved=local();saved.settings.hotzones[0].actions[0].action={kind:'future-host-action',value:'a command id'};
    const p=project(saved),result=mergePortable(p,local());expect(result.settings.hotzones[0].actions[0].action).toEqual({kind:'future-host-action',value:'a command id'});
  });
  it('rejects future schemas, corrupt fields and injected metadata',()=>{
    for(const mutate of [(p:any)=>p.settings.schemaVersion=10,(p:any)=>p.settings.hotzones='bad',(p:any)=>p.settings.edgeSize=-1,(p:any)=>p.settings.password='secret',(p:any)=>p.preferences.token='secret',(p:any)=>p.settings.edgeHide.monitorProfiles=[]]){
      const p=project(local());mutate(p);expect(()=>validatePortable(p)).toThrow();
    }
  });
  it('rejects an oversized body',()=>{const p=project(local());p.settings.pausedApps=['x'.repeat(901*1024)];expect(()=>validatePortable(p)).toThrow('tooLarge');});
  it('canonical comparisons ignore key order but retain values',()=>{expect(canonical({b:1,a:{y:2,x:3}})).toBe(canonical({a:{x:3,y:2},b:1}));expect(canonical([1,2])).not.toBe(canonical([2,1]));});
});
function fixture(){
  let stored=local();const calls:Record<string,unknown>[]=[];
  const host:SyncHost={request:vi.fn(async request=>{calls.push(request);return ok();}),read:async()=>structuredClone(stored),commit:vi.fn(async(value,expected)=>{if(stored.revision!==expected.revision)throw Error('localChanged');stored={...value,revision:'2'};return structuredClone(stored);}),restore:async()=>local()};
  const client=new ConfigSync(host);return {client,host,calls,change(){stored.revision='changed';},current:()=>stored};
}
describe('sync controller commit boundary',()=>{
  it('confirms only after a successful host commit',async()=>{const f=fixture();vi.mocked(f.host.request).mockImplementation(async r=>{f.calls.push(r);return r.action==='exchange'?ok({state:'download',payload:project(local()),token:'p'}):ok({state:'synced'});});await f.client.synchronize('download');expect(f.host.commit).toHaveBeenCalledOnce();expect(f.calls.map(c=>c.action)).toEqual(['exchange','confirm']);});
  it('does not confirm a failed save',async()=>{const f=fixture();vi.mocked(f.host.request).mockImplementation(async r=>{f.calls.push(r);return ok({state:'download',payload:project(local()),token:'p'});});vi.mocked(f.host.commit).mockRejectedValue(Error('storageFailed'));await expect(f.client.synchronize('download')).rejects.toThrow('storageFailed');expect(f.calls).toHaveLength(1);});
  it('rejects a download after a concurrent local revision change',async()=>{const f=fixture();vi.mocked(f.host.request).mockImplementation(async()=>{f.change();return ok({state:'download',payload:project(local()),token:'p'});});await expect(f.client.synchronize('download')).rejects.toThrow('localChanged');expect(f.host.commit).not.toHaveBeenCalled();});
  it('coalesces 100 commits into one operation and never polls while idle',async()=>{
    vi.useFakeTimers();try{const f=fixture();f.client.status.connection={provider:'custom',url:'https://example.org/',username:'u',directory:'d',name:'n',automatic:true};for(let i=0;i<100;i++){f.client.saved();await vi.advanceTimersByTimeAsync(10);}await vi.advanceTimersByTimeAsync(1999);expect(f.calls).toHaveLength(1);await vi.advanceTimersByTimeAsync(600000);expect(f.calls).toHaveLength(1);f.client.dispose();}finally{vi.useRealTimers();}
  });
  it('does not automatically upload while the option is off',async()=>{vi.useFakeTimers();try{const f=fixture();f.client.saved();await vi.advanceTimersByTimeAsync(600000);expect(f.calls).toHaveLength(0);}finally{vi.useRealTimers();}});
  it('surfaces conflicts without retrying or committing',async()=>{const f=fixture();vi.mocked(f.host.request).mockResolvedValue({...ok(),ok:false,error:{code:'preconditionFailed'}});await expect(f.client.synchronize('sync')).rejects.toThrow('preconditionFailed');expect(f.host.request).toHaveBeenCalledTimes(1);expect(f.host.commit).not.toHaveBeenCalled();});
  it('rejects old or malformed helper responses',async()=>{const f=fixture();vi.mocked(f.host.request).mockResolvedValue({...ok(),capability:'old'});await expect(f.client.synchronize('upload')).rejects.toThrow('invalidResponse');});
});
