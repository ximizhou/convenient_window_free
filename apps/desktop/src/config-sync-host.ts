import { invoke } from '@tauri-apps/api/core';
import { PREFERENCE_KEYS, validatePreferences, normalizeSyncSettings, type Preferences, type SavedConfig, type SyncHost } from '../../../shared/config-sync';
function preferences(): Preferences {return Object.fromEntries(PREFERENCE_KEYS.map(k=>[k,localStorage.getItem(k)]));}
function applyPreferences(p:Preferences){for(const k of PREFERENCE_KEYS){const v=p[k];if(v==null)localStorage.removeItem(k);else localStorage.setItem(k,v);}}
interface NativeSnapshot {settings:unknown;revision:string;preferences?:Preferences}
export function createDesktopSyncHost(afterWrite:()=>Promise<void>):SyncHost {
  return {
    request:request=>invoke('config_sync',{request}),
    async read(){await afterWrite();const s=await invoke<NativeSnapshot>('sync_read');return {settings:normalizeSyncSettings(s.settings),revision:s.revision,preferences:preferences()};},
    async commit(value,expected){
      await afterWrite();
      if(JSON.stringify(preferences())!==JSON.stringify(expected.preferences))throw Error('localChanged');
      const result=await invoke<NativeSnapshot>('sync_commit',{settings:value.settings,expected:expected.revision,preferences:expected.preferences,fallback:expected.settings});
      try{applyPreferences(validatePreferences(value.preferences));}
      catch{await invoke('sync_restore',{expected:result.revision});applyPreferences(expected.preferences);throw Error('storageFailed');}
      return {settings:value.settings,preferences:value.preferences,revision:result.revision};
    },
    async restore(){
      await afterWrite();const s=await invoke<NativeSnapshot>('sync_read');
      const r=await invoke<NativeSnapshot>('sync_restore',{expected:s.revision});
      applyPreferences(validatePreferences(r.preferences??{}));
      return {settings:normalizeSyncSettings(r.settings),revision:r.revision,preferences:r.preferences??{}} satisfies SavedConfig;
    }
  };
}
