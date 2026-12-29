import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { build } from "vite";
import { expect, it } from "vitest";

it("reviews a conflict in place, switches language, and undoes edits independently of the drawer", async () => {
  const directory = mkdtempSync(join(import.meta.dirname, ".layout-runtime-test-"));
  try {
    const entry = join(directory, "entry.ts");
    writeFileSync(entry, `
      import assert from 'node:assert/strict';
      import { flushSync } from 'svelte';
      import { createClassComponent } from 'svelte/legacy';
      import WindowLayouts from '../WindowLayouts.svelte';
      import { loadWindowLayouts, saveWindowLayouts } from '../window-layout-store';
      import { initLayoutHotkeys, syncLayoutHotkeys, disposeLayoutHotkeys } from '../layout-hotkeys';
      import { listenUndo, performUndo } from '../../../../shared/undo';

      const settle = async () => { for (let i = 0; i < 20; i++) { await Promise.resolve(); flushSync(); } };
      const click = (selector) => { const element = document.querySelector(selector); assert.ok(element, selector); element.click(); };
      const shortcut = (key, options) => window.dispatchEvent(new KeyboardEvent('keydown', { key, ...options }));
      const layouts = () => loadWindowLayouts().map(({ id, shortcut }) => [id, shortcut]);
      const findReview = () => document.querySelector('#layout-shortcut-b').closest('article').querySelector('.layout-review');
      const target = document.body;
      const helper = {
        syncShortcutHotkeys: async (entries) => ({ accepted: entries.length, rejected: [] }),
        onMessage: () => () => {}, onStatus: () => () => {}
      };
      let notice;
      let holds = 0;
      const unsubscribe = listenUndo(value => { notice = value; }, () => { holds++; return () => { holds--; }; });
      saveWindowLayouts([
        { id: 'a', name: 'Alpha', capturedAt: 1, shortcut: 'Ctrl+1', windows: [] },
        { id: 'b', name: 'Beta', capturedAt: 2, shortcut: 'Ctrl+2', windows: [] }
      ]);
      await initLayoutHotkeys(helper, () => {});
      const original = [['a', 'Ctrl+1'], ['b', 'Ctrl+2']];
      const mount = (english = false) => createClassComponent({ component: WindowLayouts, target,
        props: { helper, english, connected: true, supported: true } });
      let component = mount();
      await settle();
      const record = async () => { click('#layout-shortcut-b'); await settle(); shortcut('1', { ctrlKey: true, code: 'Digit1' }); await settle(); };

      await record();
      assert.match(findReview().textContent, /已分配给/);
      assert.equal(findReview().querySelector('a').textContent, 'Alpha');
      assert.deepEqual(layouts(), original, 'recording did not steal the binding');
      component.$set({ english: true });
      await settle();
      assert.match(findReview().textContent, /Already assigned to/);
      assert.doesNotMatch(target.textContent, /[\u4e00-\u9fff]/);
      click('#layout-shortcut-b ~ .layout-review a');
      assert.equal(document.activeElement.id, 'layout-shortcut-a');
      click('#layout-review-cancel-b');
      await settle();
      assert.equal(findReview(), null);
      assert.equal(notice, undefined);
      assert.deepEqual(layouts(), original);

      await record();
      click('.layout-review-actions .apply');
      await settle();
      assert.deepEqual(layouts(), [['a', undefined], ['b', 'Ctrl+1']]);
      assert.equal(notice.en, 'Replaced shortcut Ctrl+1');
      assert.equal(holds, 1);
      component.$destroy();
      await performUndo();
      assert.deepEqual(layouts(), original);
      assert.equal(holds, 0);

      component = mount(true);
      await settle();
      click('#layout-shortcut-b');
      await settle();
      shortcut('F4', { altKey: true });
      await settle();
      assert.match(findReview().textContent, /Windows commonly uses/);
      assert.deepEqual(layouts(), original);
      click('.layout-review-actions .apply');
      await settle();
      assert.deepEqual(layouts(), [['a', 'Ctrl+1'], ['b', 'Alt+F4']]);

      click('article .danger-icon');
      await settle();
      assert.deepEqual(layouts(), [['b', 'Alt+F4']]);
      assert.equal(notice.en, 'Deleted layout “Alpha”');
      assert.equal(holds, 1, 'a replaced undo slot releases its hold');
      await performUndo();
      await settle();
      assert.equal(document.querySelector('#layout-shortcut-a').textContent.trim(), 'Ctrl+1');
      assert.deepEqual(layouts(), [['a', 'Ctrl+1'], ['b', 'Alt+F4']]);
      assert.equal(holds, 0);

      helper.syncShortcutHotkeys = async () => { throw new Error('Helper is not ready'); };
      await syncLayoutHotkeys(); await settle();
      assert.match(target.textContent, /Helper is offline/);
      helper.syncShortcutHotkeys = async () => ({ accepted: 1, rejected: [{ id: 'a', reason: '助手拒绝' }] });
      await syncLayoutHotkeys(); await settle();
      assert.match(target.textContent, /Helper rejected the shortcut for:\\s*Alpha/);
      assert.doesNotMatch(target.textContent, /[\u4e00-\u9fff]/);
      component.$destroy();
      unsubscribe();
      disposeLayoutHotkeys();
      console.log('layout conflict runtime passed');
    `);
    await build({
      configFile: false, logLevel: "silent", plugins: [svelte()],
      build: {
        target: "esnext", minify: false, outDir: join(directory, "bundle"),
        lib: { entry, formats: ["es"], fileName: () => "entry.mjs" },
        rollupOptions: { external: ["node:assert/strict"] }
      }
    });
    const runFile = join(directory, "run.mjs");
    writeFileSync(runFile, `
      import { Window } from 'happy-dom';
      const window = new Window();
      for (const name of ['window', 'document', 'localStorage', 'Node', 'Element', 'Text', 'Comment', 'HTMLElement', 'HTMLMediaElement', 'CustomEvent', 'KeyboardEvent']) {
        globalThis[name] = name === 'window' ? window : window[name];
      }
      try { await import('./bundle/entry.mjs'); }
      finally { await window.happyDOM.close(); }
    `);
    expect(execFileSync(process.execPath, [runFile], { encoding: "utf8", timeout: 30000 })).toContain("layout conflict runtime passed");
  } finally {
    const target = resolve(directory);
    if (dirname(target) !== resolve(import.meta.dirname)) throw new Error("Unexpected layout test directory");
    rmSync(target, { recursive: true, force: true });
  }
}, 60000);
