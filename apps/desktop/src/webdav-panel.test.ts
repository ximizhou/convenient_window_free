import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { build } from 'vite';
import { expect, it } from 'vitest';

it('keeps a compact live summary, preserves drafts on toggle, and requires restore confirmation', async () => {
  // Build with client conditions, matching the other Svelte runtime tests in this app.
  const dir=mkdtempSync(path.join(import.meta.dirname,'.webdav-panel-test-'));
  try {
    const entry=path.join(dir,'entry.mjs');
    writeFileSync(entry, String.raw`
      import assert from 'node:assert/strict';
      import { flushSync } from 'svelte';
      import { createClassComponent } from 'svelte/legacy';
      import Panel from '../../../../shared/WebDavPanel.svelte';
      import { ConfigSync, SYNC_PROTOCOL } from '../../../../shared/config-sync';
      import { defaultSettings } from '../settings-store';
      const calls=[];
      const lastSync='2026-12-13T05:00:00Z';
      let connection=null, state='unconfigured', error, restored=0;
      const saved={settings:defaultSettings,preferences:{},revision:'r'};
      const client=new ConfigSync({
        async request(r){
          calls.push(r.action);
          if(r.action==='save')connection=r.connection;
          return {ok:!error,version:1,capability:SYNC_PROTOCOL,connection,state,error,conditional:!!connection,lastSync:connection?lastSync:null};
        },
        async restore(){restored++;return saved;},
        read:async()=>saved,commit:async()=>saved
      });
      const target=document.body;
      const panel=createClassComponent({component:Panel,target,props:{client,english:false}});
      const details=target.querySelector('details'), summary=details.querySelector('summary');
      const settle=async()=>{await new Promise(resolve=>setImmediate(resolve));flushSync();};
      const click=name=>{const button=[...target.querySelectorAll('button')].find(b=>b.textContent.trim()===name);assert.ok(button && !button.disabled,name);button.click();flushSync();};
      try {
        assert.equal(details.open,false);
        await settle();
        assert.match(summary.textContent,/未配置/);
        assert.doesNotMatch(summary.textContent,/0\.6\.13|测试版|Preview/);
        const input=target.querySelector('#sync-user'), password=target.querySelector('#sync-password');
        details.open=true;
        for (const [node,value] of [[input,'draft user'],[password,'draft password']]) {
          node.value=value;
          node.dispatchEvent(new Event('input',{bubbles:true}));
        }
        flushSync();
        const requestCount=calls.length;
        details.open=false;await settle();details.open=true;await settle();
        assert.equal(target.querySelector('#sync-user'),input);
        assert.equal(input.value,'draft user');
        assert.equal(password.value,'draft password');
        assert.equal(calls.length,requestCount);

        connection={provider:'jianguo',url:'https://dav.jianguoyun.com/dav/',username:'draft user',directory:'convenient-window',name:'default',automatic:true};
        state='ready';await client.initialize();await settle();
        assert.match(summary.textContent,/已连接/);
        assert.equal(target.querySelector('.sync-meta time').dateTime,new Date(lastSync).toISOString());
        assert.equal(target.querySelector('#sync-editor').hidden,true);
        click('连接设置');
        assert.equal(target.querySelector('#sync-editor').hidden,false);
        assert.equal(password.value,'draft password');
        click('收起设置');
        assert.equal(target.querySelector('#sync-editor').hidden,true);
        state='conflict';await client.initialize();await settle();
        assert.match(summary.textContent,/同步冲突/);
        state='ready';error={code:'unavailable'};await client.initialize().catch(()=>{});await settle();
        assert.match(summary.textContent,/同步错误/);
        error=undefined;await client.initialize();await settle();

        click('恢复本机备份');
        assert.equal(restored,0);
        panel.$set({english:true});await settle();
        assert.doesNotMatch(target.textContent,/[\u4e00-\u9fff]/);
        assert.match(target.querySelector('[role=group]').textContent,/paused after restart/);
        click('Cancel');
        assert.equal(restored,0);
        click('Restore local backup');click('Confirm restore');await settle();
        assert.match(summary.textContent,/Auto-sync paused/);
        assert.equal(restored,1);
        assert.equal(target.querySelector('#sync-auto').checked,false);
        assert.ok(!calls.includes('exchange'));
      } finally {panel.$destroy();client.dispose();}
      console.log('WebDAV panel runtime passed');
    `);
    await build({configFile:false,logLevel:'silent',plugins:[svelte()],build:{target:'esnext',outDir:path.join(dir,'bundle'),lib:{entry,formats:['es'],fileName:()=>'entry.mjs'},rollupOptions:{external:['node:assert/strict']}}});
    const run=path.join(dir,'run.mjs');
    writeFileSync(run,`
      import { Window } from 'happy-dom';
      const window=new Window();
      for(const name of ['window','document','Node','Text','Comment','Element','HTMLElement','HTMLInputElement','HTMLMediaElement','Event','MutationObserver']) globalThis[name]=name==='window'?window:window[name];
      try {await import('./bundle/entry.mjs');} finally {await window.happyDOM.close();}
    `);
    expect(execFileSync(process.execPath,[run],{encoding:'utf8',timeout:15000})).toContain('WebDAV panel runtime passed');
  } finally {
    const resolved=path.resolve(dir);
    if(path.dirname(resolved)!==path.resolve(import.meta.dirname)) throw Error('Unexpected test path');
    rmSync(resolved,{recursive:true,force:true});
  }
}, 60000);
