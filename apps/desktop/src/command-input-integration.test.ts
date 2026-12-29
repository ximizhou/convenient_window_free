import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import nodePath from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { build } from "vite";
import { expect, it } from "vitest";

it.each(["hotzone", "gesture", "gesture-modifier-select", "gesture-modifier-add", "gesture-modifier-remove"])("keeps command editing correct for %s through the real App DOM", async (scenario) => {
  const directory = mkdtempSync(nodePath.join(import.meta.dirname, ".command-input-test-"));
  try {
    const entry = nodePath.join(directory, "entry.ts");
    writeFileSync(entry, `
      import assert from 'node:assert/strict';
      import { mount, unmount, flushSync } from 'svelte';
      import App from '../App.svelte';
      import { configureHostBridge } from '../host-bridge';
      import { HelperClient } from '../helper-client';
      import { defaultSettings, normalizeSettings } from '../settings-store';
      const scenario = '${scenario}';
      const target = scenario === 'hotzone' ? 'hotzone' : 'gesture';
      const receivers = [];
      HelperClient.prototype.onMessage = function(handler) { receivers.push(handler); return () => receivers.splice(receivers.indexOf(handler), 1); };
      HelperClient.prototype.onStatus = function() { return () => {}; };
      const applies = [];
      HelperClient.prototype.sendConfig = function(value) { applies.push(structuredClone(value)); return false; };
      const display = { id: 'monitor:commands', primary: true,
        bounds: { left: 0, top: 0, right: 2560, bottom: 1440 }, workArea: { left: 0, top: 0, right: 2560, bottom: 1400 } };
      let stored = normalizeSettings(defaultSettings);
      stored.hotzonesEnabled = true;
      stored.monitorProfiles = [{ monitorId: display.id, hotzones: structuredClone(stored.hotzones) }];
      const action = settings => target === 'hotzone'
        ? settings.monitorProfiles[0].hotzones.find(zone => zone.id === 'right').actions.find(slot => slot.trigger === 'hover').action
        : settings.mouseGestures.gestures[0].action;
      action(stored).kind = 'open-command';
      action(stored).value = 'initial.exe';
      if (scenario.startsWith('gesture-modifier-')) {
        stored.mouseGestures.gestures[0].modifierActions = [
          { modifiers: ['ctrl'], action: { kind: 'open-command', value: 'modifier.exe' } },
          { modifiers: ['alt'], action: { kind: 'open-command', value: 'alternate.exe' } }
        ];
      }
      const saves = [];
      let failWrite = false;
      let pendingWrite = null;
      configureHostBridge({
        kind: 'desktop', getInitialSettings: () => structuredClone(stored),
        getHelperToken: () => null, getHelperState: () => ({ installed: false, development: true }),
        saveSettings: async value => {
          saves.push(structuredClone(value));
          if (failWrite) throw new Error('disk full');
          if (pendingWrite) await pendingWrite;
          stored = structuredClone(value);
        }
      });
      const settle = async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); flushSync(); };
      const type = (input, value) => { input.value = value; input.dispatchEvent(new Event('input')); flushSync(); };
      const key = (input, isComposing = false) => input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', isComposing, bubbles: true, cancelable: true }));
      const component = mount(App, { target: document.body });
      flushSync();
      for (const receive of receivers) receive({ type: 'runtime.status', data: { displays: [display] } });
      flushSync();
      document.querySelectorAll('.mode-nav button')[target === 'hotzone' ? 1 : 3].click();
      flushSync();
      if (scenario.startsWith('gesture-modifier-')) {
        const commandInput = () => document.querySelector('.gesture-action input[placeholder]');
        const variant = () => stored.mouseGestures.gestures[0].modifierActions;
        const clickModifier = async label => {
          const button = [...document.querySelectorAll('.gesture-variants > button')].find(item => item.textContent.trim() === label);
          assert.ok(button, 'actual modifier tab must render');
          button.click(); await settle();
        };
        assert.equal(commandInput()?.value, 'initial.exe');
        if (scenario === 'gesture-modifier-select') {
          await clickModifier('Ctrl');
          assert.equal(commandInput()?.value, 'modifier.exe', 'selecting a modifier must show its own command');
          key(commandInput()); await settle();
          assert.equal(saves.length, 0, 'Enter on the selected saved command must not duplicate a save');
          type(commandInput(), 'modifier-edited.exe'); key(commandInput()); await settle();
          assert.equal(variant().find(item => item.modifiers.includes('ctrl')).action.value, 'modifier-edited.exe');
          assert.equal(stored.mouseGestures.gestures[0].action.value, 'initial.exe');
          await clickModifier('Alt');
          assert.equal(commandInput()?.value, 'alternate.exe', 'switching between modifiers must synchronize command drafts');
          document.querySelector('.gesture-variants > button').click(); await settle();
          assert.equal(commandInput()?.value, 'initial.exe', 'switching back to direct must restore its command');
          await clickModifier('Ctrl');
          assert.equal(commandInput()?.value, 'modifier-edited.exe');
          assert.equal(saves.length, 1, 'tab selection must not persist or overwrite commands');
        } else if (scenario === 'gesture-modifier-add') {
          document.querySelector('.gesture-variants .variant-add').click(); await settle();
          const recorder = document.querySelector('.modifier-draft .modifier-recorder > button');
          assert.ok(recorder, 'actual modifier recorder must render');
          recorder.click(); await settle();
          recorder.dispatchEvent(new KeyboardEvent('keydown', { key: 'Shift', shiftKey: true, bubbles: true, cancelable: true }));
          recorder.dispatchEvent(new KeyboardEvent('keyup', { key: 'Shift', bubbles: true, cancelable: true }));
          await settle();
          assert.equal(variant().find(item => item.modifiers.includes('shift')).action.kind, 'none');
          assert.equal(commandInput() === null, true, 'new empty modifier action must not inherit the previous command draft');
          document.querySelector('.gesture-action .picker-trigger').click(); await settle();
          const commandOption = [...document.querySelectorAll('[role="option"]')].find(item => item.textContent.trim() === 'Run command');
          assert.ok(commandOption, 'actual command option must render');
          commandOption.click(); await settle();
          assert.equal(commandInput()?.value, '', 'new command must begin with its own empty value');
          type(commandInput(), 'added.exe'); key(commandInput()); await settle();
          assert.equal(variant().find(item => item.modifiers.includes('shift')).action.value, 'added.exe');
          assert.equal(stored.mouseGestures.gestures[0].action.value, 'initial.exe');
        } else {
          await clickModifier('Ctrl');
          type(commandInput(), 'modifier-edited.exe'); key(commandInput()); await settle();
          document.querySelector('.gesture-variants .variant-delete').click(); await settle();
          assert.equal(variant().some(item => item.modifiers.includes('ctrl')), false);
          assert.equal(commandInput()?.value, 'initial.exe', 'deleting the selected modifier must restore the direct command draft');
          key(commandInput()); await settle();
          assert.equal(stored.mouseGestures.gestures[0].action.value, 'initial.exe');
        }
        await unmount(component);
      } else {
      const input = document.querySelector('.action-editor input[placeholder]');
      assert.ok(input, 'actual command input must render');
      assert.equal(input.value, 'initial.exe');
      input.focus();
      for (const prefix of ['n', 'no', 'notepad.exe']) { type(input, prefix); await settle(); }
      assert.equal(saves.length, 0, 'typing command prefixes must not reach native save/confirmation');
      for (const receive of receivers) receive({ type: 'runtime.status', data: { foreground: 'draft-check.exe' } });
      await settle();
      assert.equal(input.value, 'notepad.exe', 'draft survives unrelated App updates');
      input.dispatchEvent(new Event('compositionstart'));
      type(input, 'notepad.exe 中文.txt');
      key(input, true);
      input.dispatchEvent(new Event('change'));
      await settle();
      assert.equal(saves.length, 0, 'IME Enter/change must not commit an unfinished composition');
      input.dispatchEvent(new Event('compositionend'));
      input.blur();
      await settle();
      assert.equal(saves.length, 1, 'blur commits the complete command once');
      assert.equal(action(saves[0]).value, 'notepad.exe 中文.txt');
      assert.ok(document.querySelector('.save-feedback'), 'existing saving feedback stays visible');
      input.focus();
      type(input, 'calc.exe');
      key(input);
      await settle();
      input.dispatchEvent(new Event('change'));
      input.blur();
      await settle();
      assert.equal(saves.length, 2, 'Enter followed by native change/blur must not duplicate confirmation');
      assert.equal(action(saves[1]).value, 'calc.exe');
      type(input, 'mspaint.exe');
      input.dispatchEvent(new Event('change'));
      await settle();
      assert.equal(saves.length, 3, 'change commits a complete command');
      assert.equal(action(stored).value, 'mspaint.exe');
      input.focus();
      input.dispatchEvent(new Event('compositionstart'));
      type(input, 'write.exe 中文.txt');
      input.blur(); await settle();
      assert.equal(saves.length, 3, 'blur during IME composition waits for the final value');
      input.dispatchEvent(new Event('compositionend')); await settle();
      assert.equal(saves.length, 4, 'composition finishing after blur commits once');
      assert.equal(action(stored).value, 'write.exe 中文.txt');
      failWrite = true;
      type(input, 'failed.exe'); key(input); await settle();
      assert.match(document.querySelector('.save-feedback.error')?.textContent ?? '', /failed|error/i, 'save errors remain visible');
      failWrite = false;
      let resolveWrite;
      pendingWrite = new Promise(resolve => { resolveWrite = resolve; });
      type(input, 'pending.exe'); key(input); await settle();
      await unmount(component);
      const appliedBeforeResolve = applies.length;
      resolveWrite(); await settle();
      await new Promise(resolve => setTimeout(resolve, 300));
      assert.equal(applies.length, appliedBeforeResolve, 'unmount while a save is pending must not send a later helper config');
      }
      assert.ok(saves.every(snapshot => snapshot.schemaVersion === 9));
      console.log('App complete command and disposal checks passed');
    `);
    await build({
      configFile: false, logLevel: "silent", plugins: [svelte()],
      build: {
        target: "esnext", minify: false, outDir: nodePath.join(directory, "bundle"),
        lib: { entry, formats: ["es"], fileName: () => "entry.mjs" },
        rollupOptions: { external: ["node:assert/strict"] }
      }
    });
    writeFileSync(nodePath.join(directory, "run.mjs"), `
      import { Window } from 'happy-dom';
      const window = new Window();
      for (const name of ['window', 'document', 'localStorage', 'Node', 'Text', 'Comment', 'Element', 'HTMLElement', 'HTMLInputElement', 'HTMLMediaElement', 'Event', 'CustomEvent', 'KeyboardEvent', 'MutationObserver', 'getComputedStyle', 'requestAnimationFrame', 'cancelAnimationFrame']) {
        globalThis[name] = name === 'window' ? window : window[name];
      }
      Object.defineProperty(globalThis, 'navigator', { value: window.navigator, configurable: true });
      const animate = window.Element.prototype.animate;
      window.Element.prototype.animate = function(...args) {
        const animation = animate.apply(this, args);
        animation.finished.catch(error => { if (error.name !== 'AbortError') throw error; });
        return animation;
      };
      localStorage.setItem('convenient-window-language', 'en-US');
      try { await import('./bundle/entry.mjs'); }
      finally { await window.happyDOM.close(); }
    `);
    const output = execFileSync(process.execPath, [nodePath.join(directory, "run.mjs")], { encoding: "utf8", timeout: 30000, stdio: "pipe" });
    expect(output).toContain("App complete command and disposal checks passed");
  } finally {
    if (nodePath.dirname(nodePath.resolve(directory)) !== nodePath.resolve(import.meta.dirname)) throw new Error("Unexpected test directory");
    rmSync(directory, { recursive: true, force: true });
  }
}, 60000);
