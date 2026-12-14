import { afterEach,describe,it,expect,vi } from 'vitest';
import { defaultSettings,normalizeSettings } from './settings-store';
import { project,mergePortable,normalizeSyncSettings,validatePortable,canonical,ConfigSync,SYNC_PROTOCOL,syncError,type SavedConfig,type SyncHost,type SyncResponse } from '../../../shared/config-sync';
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

const automaticConnection = {provider:'custom',url:'https://example.org/',username:'u',directory:'d',name:'n',automatic:true} as const;
const exchanges = (requests: Record<string,unknown>[]) => requests.filter(r => r.action==='exchange');
function deferred<T>() {
  let resolve!: (v:T)=>void;
  const promise=new Promise<T>(done=>{resolve=done;});
  return {promise,resolve};
}

describe('autoAvoid wire compatibility',()=>{
  it('omits the default without changing either kind of old payload',()=>{
    const saved=local();
    expect(project(saved).settings).not.toHaveProperty('floatingStash');
    saved.settings.floatingStash.hoverDelayMs=456;
    const legacy=project(saved);
    expect(legacy.settings.floatingStash).not.toHaveProperty('autoAvoid');
    expect(mergePortable(legacy,local()).settings.floatingStash.autoAvoid).toBe(true);
    expect(project({...saved,...mergePortable(legacy,local())})).toEqual(legacy);
  });
  it('roundtrips false and rejects invalid noncanonical encodings',()=>{
    const saved=local();
    const settings=normalizeSyncSettings({...saved.settings,floatingStash:{...saved.settings.floatingStash,autoAvoid:false}});
    const payload=project({...saved,settings});
    expect(payload.settings.floatingStash).toMatchObject({autoAvoid:false});
    expect(mergePortable(payload,local()).settings.floatingStash.autoAvoid).toBe(false);
    (payload.settings.floatingStash as Record<string,unknown>).autoAvoid='false';
    expect(()=>validatePortable(payload)).toThrow('invalidSnapshot');
  });
});

describe('automatic sync holds and restore',()=>{
  afterEach(()=>vi.useRealTimers());
  it('cancels a pending timer, nests holds, and sends the newest durable settings only once',async()=>{
    vi.useFakeTimers();
    const f=fixture();
    f.client.status.connection=automaticConnection;
    f.client.saved();
    await vi.advanceTimersByTimeAsync(1700);
    const first=f.client.hold(), second=f.client.hold();
    f.current().settings.hoverDelayMs=800;
    f.client.saved();
    await f.client.opened();
    first();first();
    await vi.advanceTimersByTimeAsync(8000);
    expect(exchanges(f.calls)).toHaveLength(0);
    f.current().settings.hoverDelayMs=700; // e.g. undo one edit, preserving the other
    f.current().settings.edgeSize=9;
    f.client.saved();
    second();second();
    await vi.advanceTimersByTimeAsync(1999);
    expect(exchanges(f.calls)).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(exchanges(f.calls)).toHaveLength(1);
    expect(exchanges(f.calls)[0].payload).toMatchObject({settings:{hoverDelayMs:700,edgeSize:9}});
  });
  it('rechecks a hold after a queued automatic snapshot read, even if released before that read returns',async()=>{
    vi.useFakeTimers();
    const f=fixture(), started=deferred<void>(), snapshot=deferred<SavedConfig>();
    f.client.status.connection=automaticConnection;
    vi.spyOn(f.host,'read').mockImplementationOnce(()=>{started.resolve();return snapshot.promise;});
    const opening=f.client.opened();
    await started.promise;
    const release=f.client.hold();
    f.current().settings.hoverDelayMs=700;
    f.client.saved();release();
    snapshot.resolve(local());
    await opening;
    expect(exchanges(f.calls)).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(2000);
    expect(exchanges(f.calls)[0].payload).toMatchObject({settings:{hoverDelayMs:700}});
  });
  it('does not apply an automatic download which arrives during a hold',async()=>{
    vi.useFakeTimers();
    const f=fixture(), sent=deferred<void>(), response=deferred<SyncResponse>();
    f.client.status.connection=automaticConnection;
    vi.mocked(f.host.request).mockImplementationOnce(async()=>ok()).mockImplementationOnce(()=>{sent.resolve();return response.promise;});
    const opening=f.client.opened();
    await sent.promise;
    const release=f.client.hold();
    response.resolve(ok({state:'download',payload:project(local()),token:'p'}));
    await opening;
    expect(f.host.commit).not.toHaveBeenCalled();
    expect(f.host.request).toHaveBeenCalledTimes(2);
    release();
    await vi.advanceTimersByTimeAsync(2000);
    expect(exchanges(f.calls)).toHaveLength(1);
  });
  it('leaves explicit transfers alone while held and never arms a disabled connection',async()=>{
    vi.useFakeTimers();
    const f=fixture();
    f.client.status.connection={...automaticConnection,automatic:false};
    const release=f.client.hold();
    f.client.saved();await f.client.opened();await f.client.synchronize('upload');
    release();
    await vi.advanceTimersByTimeAsync(8000);
    expect(exchanges(f.calls).map(r=>r.direction)).toEqual(['upload']);
  });
  it('does not touch the backup if a durable pause cannot be saved',async()=>{
    const f=fixture(), restore=vi.spyOn(f.host,'restore');
    vi.mocked(f.host.request).mockImplementation(async r=>r.action==='status'?ok({connection:automaticConnection}):ok({ok:false,error:{code:'storageFailed'}}));
    await expect(f.client.restore()).rejects.toThrow('storageFailed');
    expect(restore).not.toHaveBeenCalled();
  });
  it('notifies the App after restoring, while the connection is already paused',async()=>{
    const f=fixture();
    const order:string[]=[];
    vi.spyOn(f.host,'restore').mockImplementation(async()=>{order.push('restore');return local();});
    vi.mocked(f.host.request).mockImplementation(async r=>{order.push(String(r.action));return ok({connection:r.action==='save'?{...automaticConnection,automatic:false}:automaticConnection});});
    const client=new ConfigSync(f.host, saved=>{order.push('applied');expect(saved.preferences['convenient-window-theme']).toBe('dark');expect(client.status.connection?.automatic).toBe(false);});
    await client.restore();
    expect(order).toEqual(['status','save','restore','applied']);
  });
});
