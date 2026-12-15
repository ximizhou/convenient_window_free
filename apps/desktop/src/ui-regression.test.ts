import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import nodePath from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { build } from "vite";
import { expect, it } from "vitest";

it("preserves feature controls and exercises aligned runtime cards and settings permissions through the real App and host", async () => {
  const directory = mkdtempSync(nodePath.join(import.meta.dirname, ".ui-regression-test-"));
  try {
    const entry = nodePath.join(directory, "entry.ts");
    writeFileSync(entry, `
      import assert from 'node:assert/strict';
      import { mount, unmount, flushSync } from 'svelte';
      import App from '../App.svelte';
      import { installBackupDatabase } from '../../../../shared/test-config-db';
      const backups = installBackupDatabase();
      import NavigationComposer from '../NavigationComposer.svelte';
      import { HelperClient, SUPPORTED_HELPER_PROTOCOL } from '../helper-client';
      import { defaultSettings, normalizeSettings } from '../settings-store';
      import { defaultNavigationPreferences } from '../navigation-preferences';
      import { configureHostBridge } from '../host-bridge';

      let connectCalls = 0, stopCalls = 0, saves = 0, startCalls = 0;
      let failSaves = false;
      let deferStart = false, finishStart;
      let exportedJson = "";
      const sent = [];
      const receivers = [];
      const statusReceivers = [];
      const receive = message => { for (const handler of [...receivers]) handler(message); };
      const receiveStatus = status => { for (const handler of [...statusReceivers]) handler(status); };
      HelperClient.prototype.onMessage = function(handler) { receivers.push(handler); return () => { const index = receivers.indexOf(handler); if (index >= 0) receivers.splice(index, 1); }; };
      HelperClient.prototype.onStatus = function(handler) { statusReceivers.push(handler); return () => { const index = statusReceivers.indexOf(handler); if (index >= 0) statusReceivers.splice(index, 1); }; };
      HelperClient.prototype.connect = function() { connectCalls++; receiveStatus('connecting'); };
      HelperClient.prototype.disconnect = function() { receiveStatus('disconnected'); };
      HelperClient.prototype.stop = function() { stopCalls++; receiveStatus('disconnected'); };
      HelperClient.prototype.sendConfig = function(settings) { sent.push(structuredClone(settings)); return true; };
      let pingCalls = 0, pingAccepted = true;
      HelperClient.prototype.ping = function() { pingCalls++; return pingAccepted; };
      let stored = normalizeSettings(defaultSettings);
      delete stored.showHotzoneHint;
      stored.enabled = true;
      stored.hotzonesEnabled = true;
      stored.mouseGestures.enabled = true;
      stored.edgeHide.enabled = true;
      stored.windowDrag.enabled = false;
      stored.topmostPin = { enabled: false };
      stored.edgeHide.animationEnabled = false;
      stored.ocr.pinOffset = false;
      stored.taskbarAppearance = { enabled: true, mode: 'acrylic', opacity: 73, tint: '#EAF1FC', showBorder: true };
      let helperInstalled = true;
      const installState = () => ({ installed: helperInstalled, development: false, version: '0.6.4', bytes: 0 });
      let elevationResult = { ok: true, elevated: true };
      const elevationRequests = [];
      let startupState = { enabled: false };
      let loginEnabled = false, startupChanged;
      let finishStartup;
      const startupRequests = [];
      const startupReads = [], adminStartupReads = [];
      let startupReadCalls = 0, adminStartupReadCalls = 0;
      const deferred = () => {
        let resolve;
        const promise = new Promise(done => { resolve = done; });
        return { promise, resolve };
      };
      let setElevation = async elevated => { elevationRequests.push(elevated); return elevationResult; };
      configureHostBridge({
        kind: 'desktop', getInitialSettings: () => structuredClone(stored),
        exportSettings: async value => { exportedJson = JSON.stringify(value, null, 2); return true; },
        importSettings: async () => JSON.parse(exportedJson),
        getHelperToken: () => 'test-token', getHelperState: installState,
        getPrivilegeSupport: () => ({ supported: true }),
        getPrivilegeState: () => ({ supported: true, elevated: null }),
        startHelper: async () => { startCalls++; if (deferStart) return new Promise(resolve => { finishStart = resolve; }); return { ok: true }; },
        setHelperElevation: elevated => setElevation(elevated),
        getAdminStartup: async () => { adminStartupReadCalls++; return adminStartupReads.shift()?.promise ?? startupState; },
        getStartup: async () => { startupReadCalls++; return startupReads.shift()?.promise ?? { enabled: loginEnabled }; },
        setStartup: async enabled => { loginEnabled = enabled; if (!enabled) startupState = { enabled: false }; return { enabled }; },
        onStartupChanged: async handler => { startupChanged = handler; return () => {}; },
        setAdminStartup: enabled => { startupRequests.push(enabled); return new Promise(resolve => { finishStartup = resolve; }); },
        saveSettings: async value => { if (failSaves) throw new Error("settings-write-failure"); stored = structuredClone(value); saves++; }
      });
      const settle = async () => { for (let i = 0; i < 8; i++) { await Promise.resolve(); flushSync(); } };
      const open = index => { document.querySelectorAll('.mode-nav button')[index].click(); flushSync(); };
      const openSettings = () => { document.querySelector('.settings-toggle').click(); flushSync(); };
      const ready = elevated => { receiveStatus('connected'); receive({ type: 'helper.ready', data: { protocolVersion: SUPPORTED_HELPER_PROTOCOL, schemaVersion: 9, version: '0.6.4', elevated } }); flushSync(); };
      const pin = () => document.querySelector('.pin-offset-option button');
      const screenshot = () => {
        if (!document.querySelector('.gesture-catalog')) open(3);
        assert.ok(!document.querySelector('.gesture-capabilities'), 'redundant gesture overview cards must not be rendered');
        assert.ok(document.querySelector('.gesture-section-head button'), 'the library must keep its new-gesture entry');
        const capture = document.querySelector('.gesture-library button.screenshot');
        assert.ok(capture, 'screenshot selection must remain in the gesture library');
        capture.click(); flushSync();
      };
      let component = mount(App, { target: document.body });
      flushSync(); await settle();
      const topmostPin = () => {
        const inputs = document.querySelectorAll('input[aria-label="Enable pin indicator"]');
        assert.equal(inputs.length, 1, 'the topmost action must expose exactly one pin switch');
        const input = inputs[0];
        assert.equal(input.disabled, false, 'topmost pin must remain operable');
        assert.ok(input.closest('.topmost-pin-option'), 'the pin switch must be attached to the topmost action');
        return input;
      };
      const hotzoneHint = () => {
        const rows = document.querySelectorAll('.hotzone-hint-setting');
        assert.equal(rows.length, 1, 'the hotzone parameters must expose exactly one hint setting');
        const row = rows[0];
        assert.ok(row.classList.contains('setting-title'), 'hint setting must use the existing setting-title style');
        assert.ok(row.previousElementSibling.textContent.includes('Area settings') || row.previousElementSibling.textContent.includes('区域参数'), 'hint setting belongs under hotzone parameters');
        assert.ok(row.nextElementSibling.classList.contains('hotzone-geometry'), 'the per-area size editor follows the hint setting');
        const input = row.querySelector('.mini-switch input[type="checkbox"]');
        assert.ok(input, 'hint setting must use the existing mini-switch');
        return input;
      };
      const noTopmostPin = () => assert.equal(document.querySelectorAll('input[aria-label="Enable pin indicator"]').length, 0, 'pin switch must stay hidden without a topmost action');
      const chooseAction = async (label) => {
        const picker = document.querySelector('.action-editor .picker-trigger');
        assert.ok(picker, 'the action picker must be available');
        picker.click(); flushSync();
        const option = [...document.querySelectorAll('.picker-menu button')].find(button => button.textContent.trim() === label);
        assert.ok(option, 'the requested action must be available');
        option.click(); await settle(); await new Promise(resolve => setTimeout(resolve, 0)); await settle();
      };
      open(2);
      const assertFeatureIntro = title => {
        assert.equal(document.querySelector('.drawer-head .drawer-title').textContent, title, 'the feature title belongs in the drawer header');
        assert.equal([...document.querySelectorAll('.drawer h2')].filter(heading => heading.textContent === title).length, 1, 'the feature heading is only rendered once');
        assert.equal(document.querySelectorAll('.feature-intro-copy h2').length, 0, 'feature descriptions must not repeat the title');
        assert.equal(document.querySelectorAll('.feature-intro-copy .feature-summary').length, 1, 'keep the feature summary');
        assert.equal(document.querySelectorAll('.feature-intro-copy .feature-details > summary').length, 1, 'keep expandable feature information');
      };
      const windowTabs = () => [...document.querySelectorAll('.window-tabs button[role="tab"]')];
      const edgeSwitch = () => document.querySelector('.window-tab-item input[aria-label="Enable edge hide"]');
      const dragSwitch = () => document.querySelector('.window-tab-item input[aria-label="Enable dragging"]');
      const selectedWindowTab = () => windowTabs().findIndex(tab => tab.getAttribute('aria-selected') === 'true');
      assert.equal(windowTabs().length, 2);
      assert.equal(selectedWindowTab(), 0, 'Windows enhancement must initially show the edge tab');
      assertFeatureIntro('Windows');
      assert.equal(document.querySelectorAll('.window-tabs .mini-switch input').length, 2, 'both independent feature switches stay visible');
      for (const input of [edgeSwitch(), dragSwitch()]) {
        assert.ok(input, 'each window enhancement feature keeps its own switch');
        assert.equal(input.closest('button'), null, 'a switch must not be nested inside its tab button');
        assert.ok(input.closest('.window-tab-item').querySelector('button[role="tab"]'), 'the switch shares its row with the corresponding tab');
      }
      assert.equal(edgeSwitch().checked, true);
      assert.equal(dragSwitch().checked, false);
      for (const enabled of [true, false]) {
        dragSwitch().click(); await settle();
        assert.equal(stored.windowDrag.enabled, enabled, 'the unselected drag switch persists independently');
        assert.equal(stored.edgeHide.enabled, true, 'changing drag does not alter edge hide');
        assert.equal(selectedWindowTab(), 0, 'toggling an unselected feature must not navigate');
      }
      const settingsBeforeTabChanges = structuredClone(stored);
      const savesBeforeTabChanges = saves;
      for (const [index, key, selected] of [[0, 'ArrowRight', 1], [1, 'ArrowLeft', 0], [0, 'End', 1], [1, 'Home', 0]]) {
        const tab = windowTabs()[index];
        tab.focus();
        tab.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
        await settle();
        assert.equal(selectedWindowTab(), selected, key + ' changes the active window tab');
        assert.equal(document.activeElement, windowTabs()[selected], key + ' moves focus to the chosen tab');
      }
      for (const input of [edgeSwitch(), dragSwitch()]) {
        input.focus();
        for (const key of ['ArrowLeft', 'ArrowRight', 'Home', 'End']) {
          const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
          input.dispatchEvent(event); await settle();
          assert.equal(event.defaultPrevented, false, 'tab navigation must not consume keys from a switch');
          assert.equal(document.activeElement, input, 'arrow keys on a switch keep focus there');
          assert.equal(selectedWindowTab(), 0, 'arrow keys on a switch do not navigate');
        }
      }
      windowTabs()[1].click(); await settle();
      windowTabs()[0].click(); await settle();
      assert.deepEqual(stored, settingsBeforeTabChanges, 'tab navigation does not change saved configuration');
      assert.equal(saves, savesBeforeTabChanges, 'tab navigation must not save unchanged settings');
      edgeSwitch().click(); await settle();
      assert.equal(stored.edgeHide.enabled, false);
      const edgeBody = document.querySelector('.feature-settings-body');
      assert.ok(edgeBody.classList.contains('off'), 'disabled edge settings are dimmed');
      assert.equal(edgeBody.hasAttribute('inert'), false, 'disabled edge settings remain editable');
      const edgePreviewBefore = stored.edgeHide.showPreview;
      for (const preview of [!edgePreviewBefore, edgePreviewBefore]) {
        document.querySelector('.edge-preview-setting input').click(); await settle();
        assert.equal(stored.edgeHide.showPreview, preview, 'edits to a disabled edge feature persist');
        assert.equal(stored.edgeHide.enabled, false, 'editing a disabled feature does not enable it');
      }
      edgeSwitch().click(); await settle();
      noTopmostPin();
      windowTabs()[1].click(); await settle();
      assertFeatureIntro('Windows');
      for (const enabled of [false, true]) {
        edgeSwitch().click(); await settle();
        assert.equal(stored.edgeHide.enabled, enabled, 'the unselected edge switch persists independently');
        assert.equal(stored.windowDrag.enabled, false, 'changing edge hide does not enable dragging');
        assert.equal(selectedWindowTab(), 1, 'toggling the other feature preserves the selected drag tab');
      }
      assert.equal(document.querySelector('input[aria-label="Enable dragging"]').checked, false, 'window drag is disabled in this scenario');
      assert.equal(document.querySelector('.feature-settings-body').hasAttribute('inert'), false, 'paused drag settings must remain editable');
      assert.equal(document.querySelector('.feature-state-note'), null, 'paused drag must not add an explanatory banner');
      assert.ok(document.querySelector('.feature-settings-body').classList.contains('off'), 'paused drag must expose the dimmed visual state');
      const dragDetails = document.querySelector('.drag-update-settings').closest('details');
      dragDetails.open = true;
      const dragPreset = document.querySelectorAll('.drag-update-settings .motion-presets button')[2];
      assert.equal(dragPreset.closest('[inert]'), null);
      dragPreset.click(); await settle();
      assert.equal(stored.windowDrag.updateHz, 240, 'editing a paused drag setting must persist');
      assert.equal(stored.windowDrag.enabled, false, 'editing a setting must not enable dragging');
      assert.equal(document.querySelector('input[aria-label="Enable dragging"]').checked, false);
      noTopmostPin();
      open(1);
      assertFeatureIntro('Hot corners');
      assert.equal(document.querySelectorAll('.feature-header-toggle input[aria-label="Enable corners"]').length, 1, 'the corner switch is available in the header exactly once');
      receive({ type: 'runtime.status', data: { displays: [{ id: 'display:0:0:1920:1080', primary: true, bounds: { left: 0, top: 0, right: 1920, bottom: 1080 }, workArea: { left: 0, top: 0, right: 1920, bottom: 1040 } }] } });
      await settle();
      const keyboard = async (target, key) => {
        target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
        await settle();
      };
      const pickerTrigger = document.querySelector('.action-editor .picker-trigger');
      pickerTrigger.focus(); pickerTrigger.click(); await settle();
      assert.ok(document.querySelector('.picker-menu'), 'open the real action menu before cancelling it');
      await keyboard(pickerTrigger, 'Escape');
      assert.equal(document.querySelector('.picker-menu'), null, 'Escape closes the action menu');
      assert.ok(document.querySelector('.drawer'), 'cancelling an action menu must not also close the settings drawer');
      assert.equal(document.activeElement === pickerTrigger, true, 'cancelling the menu keeps focus on its trigger');

      document.querySelector('.zone-top-left').click(); await settle();
      const triggerTabs = () => [...document.querySelectorAll('.trigger-tabs [role="tab"]')];
      const enabledTabs = () => triggerTabs().filter(tab => !tab.disabled);
      assert.equal(triggerTabs().at(-1).disabled, true, 'corners cannot use the slide trigger');
      for (const [start, key, expected] of [[0, 'ArrowLeft', -1], [-1, 'ArrowRight', 0], [0, 'End', -1], [-1, 'Home', 0]]) {
        const source = enabledTabs().at(start);
        source.click(); source.focus(); await settle();
        await keyboard(source, key);
        const destination = enabledTabs().at(expected);
        assert.equal(document.activeElement === destination, true, key + ' skips disabled trigger tabs');
        assert.equal(destination.getAttribute('aria-selected'), 'true', key + ' activates the focused trigger');
      }
      await keyboard(document.activeElement, 'Escape');
      assert.equal(document.querySelector('.drawer'), null, 'Escape still closes the drawer when no child consumes it');
      localStorage.setItem('convenient-window-layouts', JSON.stringify([{ id: 'keyboard-layout', name: 'Keyboard test', capturedAt: 1, windows: [] }]));
      document.querySelector('.settings-toggle').click(); await settle();
      document.querySelector('.composer-bubble[data-feature-id="window-layouts"] button').click(); await settle();
      const layoutRecorder = document.querySelector('.layout-shortcut');
      layoutRecorder.focus(); layoutRecorder.click(); await settle();
      assert.equal(layoutRecorder.classList.contains('recording'), true, 'start the real layout shortcut recorder');
      await keyboard(layoutRecorder, 'Escape');
      assert.ok(document.querySelector('.window-layouts-panel'), 'Escape cancels layout recording without dismissing its drawer');
      assert.equal(layoutRecorder.classList.contains('recording'), false, 'the layout shortcut recorder must leave recording mode');
      localStorage.removeItem('convenient-window-layouts');
      open(1); await settle();
      document.querySelector('.zone-right').click(); await settle();
      const zoneSelect = document.querySelector('.geometry-zone-select');
      zoneSelect.focus(); await keyboard(zoneSelect, 'Escape');
      assert.ok(document.querySelector('.hotzone-geometry'), 'Escape in a native select must not dismiss its drawer');
      assert.equal(hotzoneHint().checked, true, 'missing/initial hint preference defaults on in the real App');
      assert.equal(hotzoneHint().getAttribute('aria-label'), 'Show translucent hint area');
      assert.equal(document.querySelector('.hotzone-hint-setting h2').textContent, 'Show translucent hint area');
      assert.equal(document.querySelector('.hotzone-hint-setting p').textContent, 'Hides only the visual hint; corner actions still work');
      const hotzonesBeforeHint = structuredClone(stored.hotzones);
      const profilesBeforeHint = structuredClone(stored.monitorProfiles);
      const edgeSizeBeforeHint = stored.edgeSize;
      const savesBeforeHint = saves;
      for (const showHotzoneHint of [false, true, false]) {
        hotzoneHint().click(); await settle();
        assert.equal(hotzoneHint().checked, showHotzoneHint);
        assert.equal(stored.showHotzoneHint, showHotzoneHint, 'hint off/on must persist through the actual host');
        assert.equal(stored.schemaVersion, 9, 'geometry settings use schema v9');
        assert.equal(stored.hotzonesEnabled, true, 'hiding the hint must not disable corner actions');
        assert.deepEqual(stored.hotzones, hotzonesBeforeHint, 'hint changes must preserve every trigger action');
        assert.deepEqual(stored.monitorProfiles, profilesBeforeHint, 'hint changes must preserve per-display settings');
        assert.equal(stored.edgeSize, edgeSizeBeforeHint, 'hint changes must not alter the hotzone size');
      }
      assert.equal(saves, savesBeforeHint + 3, 'each hint change must auto-save');
      document.querySelector('.feature-header-toggle input[aria-label="Enable corners"]').click(); await settle();
      assert.equal(stored.hotzonesEnabled, false);
      assert.equal(document.querySelector('.feature-settings-body').hasAttribute('inert'), false, 'paused corners must remain editable');
      assert.equal(document.querySelector('.feature-state-note'), null, 'paused corners must not add an explanatory banner');
      assert.ok(document.querySelector('.feature-settings-body').classList.contains('off'), 'paused corners must expose the dimmed visual state');
      assert.equal(hotzoneHint().checked, false);
      assert.equal(stored.showHotzoneHint, false, 'disabling corners must retain the hint choice');
      for (const hint of [true, false]) {
        hotzoneHint().click(); await settle();
        assert.equal(stored.showHotzoneHint, hint, 'hint edits while corners are off must persist');
        assert.equal(stored.hotzonesEnabled, false, 'editing a hint must not enable corner actions');
      }
      document.querySelector('.feature-header-toggle input[aria-label="Enable corners"]').click(); await settle();
      assert.equal(stored.hotzonesEnabled, true);
      assert.equal(hotzoneHint().checked, false, 're-enabling corners must not reset the hint choice');
      document.querySelector('.settings-toggle').click(); flushSync();
      document.querySelectorAll('.config-actions .quiet')[0].click(); await settle();
      assert.equal(JSON.parse(exportedJson).showHotzoneHint, false, 'the actual App export must preserve the disabled hint');
      assert.equal(JSON.parse(exportedJson).schemaVersion, 9);
      open(1); hotzoneHint().click(); await settle();
      assert.equal(stored.showHotzoneHint, true, 'prepare a different choice before importing the saved JSON');
      document.querySelector('.settings-toggle').click(); flushSync();
      document.querySelectorAll('.config-actions .quiet')[1].click(); await settle();
      assert.equal(stored.showHotzoneHint, true, 'selecting an import only previews it');
      assert.ok(document.querySelector('dialog[open] .changes'), document.querySelector('dialog')?.textContent);
      document.querySelector('dialog[open] .confirm').click(); await settle();
      await new Promise(resolve => setTimeout(resolve, 0)); await settle();
      assert.equal(backups()[0]?.operation, 'import');
      assert.equal(document.querySelector('dialog[open]')?.textContent, undefined, 'confirmation did not complete: ' + document.querySelector('dialog[open]')?.textContent);
      assert.equal(stored.showHotzoneHint, false, 'the actual App import must restore the exported disabled hint');
      assert.equal(sent.at(-1).showHotzoneHint, false, 'the imported hint choice must reach the helper configuration');
      open(1);
      assert.equal(hotzoneHint().checked, false, 'the imported choice must also update the real control');
      noTopmostPin();
      await chooseAction('Toggle always on top');
      assert.equal(topmostPin().checked, true, 'the pin switch must default to enabled when topmost is selected');
      topmostPin().click(); await settle();
      assert.equal(stored.topmostPin.enabled, false, 'the hotzone topmost pin choice must persist through the host');
      topmostPin().click(); await settle();
      assert.equal(stored.topmostPin.enabled, true, 'the hotzone topmost pin can be re-enabled');
      assert.equal(stored.enabled, true, 'pin changes must preserve the master switch');
      assert.equal(stored.mouseGestures.enabled, true, 'pin changes must preserve the gesture switch');
      assert.equal(stored.edgeHide.animationEnabled, false, 'pin changes must preserve unrelated edge preferences');
      assert.deepEqual(stored.taskbarAppearance, { enabled: true, mode: 'acrylic', opacity: 73, tint: '#EAF1FC', showBorder: true });
      open(3);
      noTopmostPin();
      assertFeatureIntro('Mouse gestures');
      assert.equal(document.querySelectorAll('.feature-header-toggle input[aria-label="Enable gestures"]').length, 1, 'the gesture switch is available in the header exactly once');
      document.querySelector('.feature-header-toggle input[aria-label="Enable gestures"]').click(); await settle();
      assert.equal(stored.mouseGestures.enabled, false);
      assert.equal(document.querySelector('.feature-state-note'), null, 'paused gestures must not add an explanatory banner');
      for (const selector of ['.gesture-workbench', '.gesture-advanced', '.gesture-paused-apps']) {
        const section = document.querySelector(selector);
        assert.ok(section.classList.contains('off'), selector + ' must expose the dimmed state');
        assert.equal(section.closest('[inert]'), null, selector + ' must remain editable');
      }
      const circle = [...document.querySelectorAll('.gesture-library button')].find(button => button.textContent.includes('Circle'));
      assert.ok(circle, 'the built-in circle gesture must be available');
      circle.click(); await settle();
      assert.equal(topmostPin().checked, true, 'the gesture topmost action must use the same default-enabled pin setting');
      topmostPin().click(); await settle();
      assert.equal(stored.topmostPin.enabled, false, 'the gesture topmost pin choice must persist through the same host setting');
      assert.equal(stored.mouseGestures.enabled, false, 'editing paused gesture settings must not enable gestures');
      document.querySelector('.feature-header-toggle input[aria-label="Enable gestures"]').click(); await settle();
      assert.equal(stored.mouseGestures.enabled, true);
      assert.equal(document.querySelector('.gesture-workbench').classList.contains('off'), false);

      await unmount(component); document.body.replaceChildren();
      component = mount(App, { target: document.body }); flushSync(); await settle();
      open(1);
      assert.equal(topmostPin().checked, false, 'an explicit pin-off choice must survive remount when topmost remains selected');
      assert.equal(hotzoneHint().checked, false, 'an explicit hint-off choice must survive App remount');
      assert.equal(stored.edgeHide.animationEnabled, false, 'the 0.6.3 animation preference must survive all new settings writes');
      assert.deepEqual(stored.taskbarAppearance, { enabled: true, mode: 'acrylic', opacity: 73, tint: '#EAF1FC', showBorder: true });
      screenshot();
      assert.ok(pin(), 'the actual App must expose the pin offset choice');
      assert.equal(pin().textContent.trim(), 'Offset pinned image');
      assert.equal(pin().getAttribute('aria-pressed'), 'false');
      pin().click(); await settle();
      assert.equal(stored.ocr.pinOffset, true, 'pin offset must persist through the actual host');
      document.querySelectorAll('.screenshot-panel .result-modes')[0].querySelectorAll('button')[1].click(); await settle();
      assert.equal(stored.ocr.screenshotResult, 'copy-text');
      assert.equal(pin().disabled, true, 'offset is irrelevant for copy-only output');
      assert.equal(stored.ocr.pinOffset, true, 'copy-only must not discard the last offset choice');
      assert.equal(stored.edgeHide.animationEnabled, false, 'the 0.6.3 animation preference must survive all new settings writes');
      assert.deepEqual(stored.taskbarAppearance, { enabled: true, mode: 'acrylic', opacity: 73, tint: '#EAF1FC', showBorder: true });
      await unmount(component); document.body.replaceChildren();
      component = mount(App, { target: document.body }); flushSync(); await settle(); screenshot();
      assert.equal(pin().getAttribute('aria-pressed'), 'true', 'pin offset must survive remount');
      document.querySelector('.gesture-library button:not(.screenshot)').click(); flushSync();
      assert.ok(document.querySelector('.gesture-library button.active:not(.screenshot)'), 'built-in action gestures remain selectable from the library');
      assert.ok(document.querySelector('.gesture-editor .action-editor'), 'built-in action controls remain reachable');
      const gestureCountBeforeNew = stored.mouseGestures.gestures.length;
      document.querySelector('.gesture-section-head button').click(); await settle();
      assert.equal(stored.mouseGestures.gestures.length, gestureCountBeforeNew + 1, 'the remaining library new button must still create a custom gesture');
      const createdGesture = stored.mouseGestures.gestures.at(-1);
      assert.equal(createdGesture.builtin, false, 'new gestures remain custom, not built-in replacements');
      assert.equal(createdGesture.mode, 'action', 'new gestures retain their action editor');
      assert.ok(document.querySelector('.gesture-library button.active'), 'the created gesture remains selectable');
      assert.ok(document.querySelector('.gesture-editor .action-editor'), 'the selected custom gesture keeps its action binding controls');
      screenshot();
      assert.equal(stored.mouseGestures.gestures.length, gestureCountBeforeNew + 1, 'selecting screenshot must not create or delete gestures');
      open(0); receiveStatus('connected'); flushSync();
      assert.equal(document.querySelector('.permission-settings'), null, 'runtime center must not contain startup or privilege settings');
      openSettings();
      assert.equal(document.querySelectorAll('.permission-settings input[role="switch"]').length, 3, 'settings must contain all three startup and privilege switches');
      const login = () => document.querySelector('.login-toggle input');
      assert.equal(login().checked, false);
      login().click(); await settle();
      assert.equal(login().checked, true, 'login switch reflects the persisted state');
      loginEnabled = false;
      startupChanged(); await settle();
      assert.equal(login().checked, false, 'tray changes refresh the open settings panel');
      const startup = () => document.querySelector('.permission-startup input');
      assert.equal(startup().checked, false);
      assert.ok(document.querySelector('#admin-startup-description').textContent.includes('UAC'), 'login authorization must be explained beside its switch');
      const beforeStartupConnections = connectCalls;
      startup().click(); await settle();
      assert.deepEqual(startupRequests, [true]);
      assert.equal(startup().disabled, true);
      assert.equal(login().disabled, true, 'login startup cannot race administrator preference update');
      assert.equal(startup().checked, false, 'preference update must not be optimistically enabled');
      startupChanged('busy-tray-error'); await settle();
      assert.ok(!document.querySelector('.permission-settings').textContent.includes('busy-tray-error'), 'tray errors during a UI write must not replace the pending write notice');
      startup().dispatchEvent(new Event('change')); await settle();
      assert.equal(startupRequests.length, 1, 'preference update cannot be requested twice while persistence is pending');
      finishStartup({ enabled: false, error: 'access denied' }); await settle();
      assert.equal(startup().checked, false);
      assert.equal(startup().disabled, false);
      startup().click(); await settle();
      loginEnabled = true;
      finishStartup({ enabled: true }); await settle();
      assert.equal(startup().checked, true);
      assert.equal(login().checked, true, 'administrator preference update refreshes ordinary startup');
      assert.equal(connectCalls, beforeStartupConnections, 'login preference does not replace the current helper');
      startup().click(); await settle();
      assert.equal(startupRequests.at(-1), false);
      finishStartup({ enabled: false }); await settle();
      assert.equal(startup().checked, false);
      startupState = { enabled: true };
      startupChanged(); await settle();
      login().click(); await settle();
      assert.equal(login().checked, false);
      assert.equal(startup().checked, false, 'disabling login refreshes the cleared administrator request');

      // Use the real focus listener and switches, not copies of App's refresh functions.
      const lateFocus = deferred();
      startupReads.push(lateFocus);
      window.dispatchEvent(new Event('focus')); await settle();
      startup().click(); await settle();
      loginEnabled = true; startupState = { enabled: true };
      finishStartup({ enabled: true }); await settle();
      assert.equal(login().checked, true);
      assert.equal(startup().checked, true);
      lateFocus.resolve({ enabled: false }); await settle();
      assert.equal(login().checked, true, 'old focus query must not overwrite a completed administrator-startup write');
      assert.equal(startup().checked, true);

      const lateFocusBeforeDisable = deferred();
      startupReads.push(lateFocusBeforeDisable);
      window.dispatchEvent(new Event('focus')); await settle();
      login().click(); await settle();
      assert.equal(login().checked, false);
      assert.equal(startup().checked, false);
      lateFocusBeforeDisable.resolve({ enabled: true }); await settle();
      assert.equal(login().checked, false, 'old focus query must not overwrite a completed ordinary-startup write');
      assert.equal(startup().checked, false);

      const olderLogin = deferred(), olderAdmin = deferred();
      const newerLogin = deferred(), newerAdmin = deferred();
      startupReads.push(olderLogin, newerLogin);
      adminStartupReads.push(olderAdmin, newerAdmin);
      window.dispatchEvent(new Event('focus')); await settle();
      window.dispatchEvent(new Event('focus')); await settle();
      newerLogin.resolve({ enabled: true }); await settle();
      assert.equal(login().checked, false, 'a refresh must wait for both startup fields before committing either');
      assert.equal(startup().checked, false);
      loginEnabled = true; startupState = { enabled: true };
      newerAdmin.resolve({ enabled: true }); await settle();
      assert.equal(login().checked, true, 'the newest complete refresh must update the ordinary-startup switch');
      assert.equal(startup().checked, true, 'the newest complete refresh must update the administrator-startup switch');
      olderLogin.resolve({ enabled: false }); await settle();
      assert.equal(login().checked, true);
      olderAdmin.resolve({ enabled: false }); await settle();
      assert.equal(login().checked, true, 'reverse-order focus responses must not replace the newest startup snapshot');
      assert.equal(startup().checked, true);

      const olderTrayLogin = deferred(), olderTrayAdmin = deferred();
      const focusedLogin = deferred(), focusedAdmin = deferred();
      startupReads.push(olderTrayLogin, focusedLogin);
      adminStartupReads.push(olderTrayAdmin, focusedAdmin);
      startupChanged('tray-startup-write-failure'); flushSync();
      assert.ok(document.querySelector('.permission-settings').textContent.includes('tray-startup-write-failure'), 'tray errors must be visible without waiting for the startup query');
      window.dispatchEvent(new Event('focus')); await settle();
      focusedLogin.resolve({ enabled: true }); focusedAdmin.resolve({ enabled: true }); await settle();
      assert.ok(document.querySelector('.permission-settings').textContent.includes('tray-startup-write-failure'), 'focus refresh must not discard the preceding tray error when it supersedes the tray query');
      olderTrayLogin.resolve({ enabled: false }); olderTrayAdmin.resolve({ enabled: false }); await settle();
      assert.equal(login().checked, true, 'late tray query must not replace the newer focus snapshot');
      assert.equal(startup().checked, true);
      assert.ok(document.querySelector('.permission-settings').textContent.includes('tray-startup-write-failure'), 'reverse-order tray and focus query results must retain the tray error');
      startupChanged(); await settle();
      assert.ok(!document.querySelector('.permission-settings').textContent.includes('tray-startup-write-failure'), 'a successful tray event clears the previous tray error');
      const lateTrayError = deferred();
      startupReads.push(lateTrayError);
      startupChanged('obsolete-tray-error'); await settle();
      login().click(); await settle();
      lateTrayError.resolve({ enabled: true }); await settle();
      assert.equal(login().checked, false);
      assert.equal(startup().checked, false);
      assert.ok(!document.querySelector('.permission-settings').textContent.includes('obsolete-tray-error'), 'an invalidated tray refresh must not resurrect its old error notice');
      const permission = () => document.querySelector('.permission-settings input[aria-label="Administrator access"], .permission-settings input[aria-label="管理员权限"]');
      assert.ok(permission(), 'both real Apps must expose the supported helper permission control');
      assert.equal(permission().getAttribute('aria-label'), 'Administrator access');
      assert.equal(permission().disabled, true, 'a socket without a ready permission report is still unknown');
      assert.equal(permission().checked, false);
      assert.ok(document.querySelector('.permission-settings').textContent.includes('Permission state unknown'));
      open(0);
      assert.equal(document.querySelector('.runtime-actions .apply').dataset.action, 'stop', 'unknown permission must not turn an active helper into a start action');
      assert.ok(document.querySelector('.runtime-permission-warning'), 'unknown remains visible without a permission setting in the runtime center');
      openSettings();
      ready(true);
      assert.equal(permission().checked, true);
      assert.equal(permission().disabled, false);
      receiveStatus('disconnected'); flushSync();
      assert.equal(permission().checked, false, 'disconnect must discard the old elevation flag');
      assert.equal(permission().disabled, true);
      assert.ok(document.querySelector('.permission-settings').textContent.includes('Permission state unknown'));
      ready(null);
      assert.equal(permission().disabled, true, 'null from ready is not a known false');
      ready(false);
      assert.equal(permission().checked, false);
      assert.equal(permission().disabled, false, 'actual false from ready is known ordinary mode');
      elevationResult = { ok: false, elevated: true, error: 'retained-helper-switch-failure' };
      const beforeRetainedFailure = connectCalls;
      permission().click(); await settle();
      assert.equal(connectCalls, beforeRetainedFailure + 1, 'a failed switch with known surviving helper state must reconnect');
      ready(true);
      assert.equal(permission().checked, true, 'the reconnected helper ready state remains authoritative');
      assert.equal(Boolean(document.querySelector('.permission-settings [role="alert"]')), false, 'fresh ready clears the switch error');
      ready(false);
      receive({ type: 'runtime.error', data: { code: 'input_monitor_failed' } }); flushSync();
      assert.equal(Boolean(document.querySelector('.permission-settings [role="alert"]')), true);
      elevationResult = { ok: true, elevated: false, warning: 'adminCancelled' };
      const beforeCancelledRequest = connectCalls;
      permission().click(); await settle();
      assert.equal(elevationRequests.at(-1), true, 'ordinary mode requests elevation, never guesses from unknown');
      assert.equal(connectCalls, beforeCancelledRequest + 1);
      assert.equal(Boolean(document.querySelector('.permission-settings [role="alert"]')), false, 'a successful cancellation fallback must not retain an old helper error');
      assert.ok(document.querySelector('.permission-settings').textContent.toLowerCase().includes('cancel'));
      ready(false);
      assert.equal(permission().checked, false);
      receive({ type: 'taskbar.status', data: { state: 'applied', available: true, materials: ['transparent', 'acrylic', 'solid'], backgrounds: 1 } }); flushSync();
      open(4);
      assert.ok(document.querySelector('.drawer').textContent.includes('Taskbar effect applied'), 'new taskbar status must render after permission reconnection');
      assert.deepEqual(sent.at(-1).taskbarAppearance, { enabled: true, mode: 'acrylic', opacity: 73, tint: '#EAF1FC', showBorder: true });
      openSettings(); ready(true);
      elevationResult = { ok: false, elevated: false, error: 'ordinary-start-failure' };
      permission().click(); await settle();
      assert.equal(permission().checked, false, 'a failed ordinary restart must never retain the old elevated=true UI');
      ready(false);
      elevationResult = { ok: false, elevated: null, error: 'permission-query-failure' };
      permission().click(); await settle();
      assert.equal(permission().checked, false);
      assert.equal(permission().disabled, true);
      assert.ok(document.querySelector('.permission-settings').textContent.includes('Permission state unknown'));
      receiveStatus('connected'); flushSync();
      const unknownRequests = elevationRequests.length;
      permission().dispatchEvent(new Event('change')); await settle();
      assert.equal(elevationRequests.length, unknownRequests, 'unknown must block even a programmatic change event');
      assert.equal(document.querySelector('.master input').disabled, false, 'the master switch remains available for explicit recovery');
      ready(true);
      setElevation = async () => { throw new Error('transport-switch-failure'); };
      permission().click(); await settle();
      assert.equal(permission().disabled, true);
      assert.ok(document.querySelector('.permission-settings').textContent.includes('Permission state unknown'));
      assert.equal(document.querySelector('.master input').disabled, false, 'exception cleanup must release the switching state');
      assert.ok(document.querySelector('.permission-settings [role="alert"]').textContent.includes('transport-switch-failure'));
      await unmount(component); document.body.replaceChildren();
      localStorage.setItem('convenient-window-language', 'zh-CN');
      component = mount(App, { target: document.body }); flushSync(); await settle(); open(1);
      assert.equal(hotzoneHint().checked, false, 'language changes must retain the saved hint preference');
      assert.equal(hotzoneHint().getAttribute('aria-label'), '显示边角提示区');
      assert.equal(document.querySelector('.hotzone-hint-setting h2').textContent, '显示边角提示区');
      assert.equal(document.querySelector('.hotzone-hint-setting p').textContent, '关闭只隐藏半透明提示，不影响触发');
      openSettings();
      assert.equal(permission().getAttribute('aria-label'), '管理员权限');
      assert.ok(document.querySelector('.permission-settings').textContent.includes('权限状态未知'));
      ready(false);
      let finishElevation;
      setElevation = elevated => { elevationRequests.push(elevated); return new Promise(resolve => { finishElevation = resolve; }); };
      permission().click(); await settle();
      assert.equal(document.querySelector('.master input').disabled, true, 'no lifecycle toggle is allowed while permission replacement is pending');
      open(0);
      const offButton = [...document.querySelectorAll('.power-actions button')].find(button => button.textContent.includes('关闭功能'));
      assert.equal(offButton.disabled, true);
      const deleteButton = document.querySelector('.power-actions .danger');
      if (deleteButton) assert.equal(deleteButton.disabled, true, 'the host must not delete helper files during a pending elevation request');
      openSettings();
      const pendingRequests = elevationRequests.length;
      permission().dispatchEvent(new Event('change')); await settle();
      assert.equal(elevationRequests.length, pendingRequests, 'permission replacement is not reentrant');
      finishElevation({ ok: true, elevated: false, warning: 'adminCancelled' }); await settle();
      assert.equal(document.querySelector('.master input').disabled, false, 'finally releases the lifecycle controls');
      ready(true);
      failSaves = true;
      const beforeFailedSaveRequests = elevationRequests.length;
      permission().click(); await settle();
      assert.equal(elevationRequests.length, beforeFailedSaveRequests, 'settings persistence failure must abort the privilege request');
      assert.equal(permission().checked, true, 'the connected helper remains the same if no switch was attempted');
      assert.equal(permission().disabled, false, 'a failed pre-switch save must not leave the controls stuck');
      failSaves = false;
      const beforeRecovery = startCalls;
      receiveStatus('disconnected'); flushSync();
      await new Promise(resolve => setTimeout(resolve, 1200)); await settle();
      assert.equal(startCalls, beforeRecovery + 1, 'failed pre-switch persistence must preserve eligibility for ordinary connection recovery');
      ready(true);
      await unmount(component);
      document.body.replaceChildren();
      localStorage.setItem('convenient-window-language', 'en-US');
      stored.enabled = true;
      component = mount(App, { target: document.body }); flushSync(); await settle(); open(0);
      assert.equal(document.querySelector('.power-summary').dataset.state, 'starting', 'an active connect reports starting');
      const displayStatus = document.querySelector('.display-picker');
      assert.equal(displayStatus.getAttribute('role'), 'status', 'display information is a read-only status');
      assert.equal(displayStatus.matches('button, a, [tabindex]'), false, 'display status must not enter keyboard navigation');
      assert.equal(displayStatus.querySelector('button, a, [tabindex], .display-action'), null, 'display status has no connection action');
      assert.equal(document.querySelector('.connection').textContent.trim(), 'Connecting');
      assert.equal(displayStatus.querySelector('.display-status').textContent, 'Preview');
      const pingsBeforeStatusClick = pingCalls;
      displayStatus.click(); flushSync();
      assert.equal(pingCalls, pingsBeforeStatusClick, 'clicking display status must not send a ping');
      const runtimeDetails = () => document.querySelector('.runtime-details:not(.install-details)');
      assert.equal(runtimeDetails().open, false, 'technical details start collapsed');
      assert.equal(document.querySelectorAll('.power-facts > .runtime-card').length, 2, 'the two grey cards are retained');
      assert.equal(document.querySelectorAll('.power-facts p').length, 2, 'each card has one short description');
      assert.equal(document.querySelector('.permission-settings'), null, 'permission controls only belong in Settings');
      assert.equal(document.querySelectorAll('.runtime-actions button').length, 2, 'one lifecycle action sits beside one connection test');
      assert.ok(document.querySelector('.runtime-actions > .connection-test'), 'connection testing remains a sibling action');
      assert.equal(document.querySelector('.runtime-actions .apply').dataset.action, 'stop');
      assert.equal(document.querySelector('.power-summary p'), null, 'healthy operation needs no explanatory paragraph');
      ready(false);
      receive({ type: 'helper.ready', data: { protocolVersion: SUPPORTED_HELPER_PROTOCOL, schemaVersion: 9, version: '0.6.4', elevated: false,
        platform: { system: 'windows', architecture: 'x86_64', session: 'Win32', capabilities: { globalInput: true, ocr: false } } } }); flushSync();
      assert.equal(document.querySelector('.power-summary').dataset.state, 'running');
      assert.ok(document.querySelector('.power-orb').classList.contains('on'));
      assert.equal(document.querySelector('.connection').textContent.trim(), 'Connected');
      assert.equal(displayStatus.querySelector('.display-status').textContent, 'Detecting displays');
      assert.ok(displayStatus.classList.contains('pending'));
      receive({ type: 'runtime.status', data: { displays: [{ id: 'display:0:0:1920:1080', primary: true, bounds: { left: 0, top: 0, right: 1920, bottom: 1080 }, workArea: { left: 0, top: 0, right: 1920, bottom: 1040 } }] } }); flushSync();
      assert.equal(displayStatus.querySelector('.display-status').textContent, '1 display', 'live display count remains visible');
      assert.ok(displayStatus.querySelector('i').classList.contains('ready'), 'only live display data marks the status ready');
      document.querySelector('.mode-nav [data-feature-id="floating-stash"]').click(); flushSync();
      assert.ok(document.querySelector('.scene .peek-demo'));
      assert.equal(document.querySelector('.scene-tools .display-picker'), displayStatus);
      assert.equal(document.querySelector('.scene-tools p'), null, 'the stash preview already has its own instructions');
      open(0);
      const connectionTest = document.querySelector('.runtime-actions > .connection-test');
      assert.equal(connectionTest.disabled, false);
      connectionTest.click(); flushSync();
      assert.equal(pingCalls, pingsBeforeStatusClick + 1, 'the runtime center remains the connection test entry');
      assert.equal(connectionTest.textContent.trim(), 'Testing');
      assert.equal(connectionTest.disabled, true, 'connection testing blocks a duplicate request');
      receive({ type: 'helper.pong', data: {} }); flushSync();
      assert.equal(connectionTest.textContent.trim(), 'Connected', 'a pong shows successful connection feedback');
      assert.ok(connectionTest.classList.contains('success'));
      assert.equal(connectionTest.disabled, false);
      pingAccepted = false;
      connectionTest.click(); flushSync();
      assert.equal(pingCalls, pingsBeforeStatusClick + 2);
      assert.equal(connectionTest.textContent.trim(), 'Test failed', 'an unsent request shows failure feedback');
      assert.ok(connectionTest.classList.contains('failed'));
      assert.equal(connectionTest.disabled, false);
      pingAccepted = true;
      connectionTest.click(); flushSync();
      receive({ type: 'helper.pong', data: {} }); flushSync();
      assert.ok(connectionTest.classList.contains('success'), 'a failed connection test can be retried successfully');
      openSettings();
      assert.equal(permission().checked, false);
      assert.equal(document.querySelector('.permission-state'), null, 'known permission uses only the switch state');
      open(0);
      assert.ok(runtimeDetails().querySelector('.runtime-platform').textContent.includes('x86_64'), 'platform information belongs inside details');
      runtimeDetails().querySelector('summary').click(); flushSync();
      assert.equal(runtimeDetails().open, true, 'the native disclosure remains operable');
      runtimeDetails().querySelector('summary').click(); flushSync();
      receive({ type: 'runtime.error', data: { code: 'input_monitor_failed' } }); flushSync();
      assert.equal(runtimeDetails().open, false);
      assert.equal(document.querySelector('.power-summary').dataset.state, 'error');
      assert.equal(document.querySelector('.runtime-actions .apply').dataset.action, 'stop', 'error does not imply the enabled helper should start again');
      const alert = document.querySelector('.runtime-notice[role="alert"]');
      assert.ok(alert && alert.textContent.trim(), 'critical errors remain visible with details closed');
      assert.equal(alert.closest('details'), null, 'critical error must never be folded');
      assert.equal(document.querySelector('.power-orb').classList.contains('on'), false, 'a connected socket cannot make an error green');

      ready(true);
      openSettings();
      assert.equal(permission().checked, true);
      assert.equal(document.querySelector('.permission-state'), null, 'known permission uses only the switch state');
      open(0);
      receiveStatus('disconnected'); flushSync();
      assert.equal(document.querySelector('.power-summary').dataset.state, 'error', 'a disconnect with a recovery error must not claim to be starting');
      assert.ok(document.querySelectorAll('.power-facts .runtime-card')[1].textContent.includes('Disconnected'), 'the connection state remains explicit even with an error');
      assert.ok(document.querySelector('.runtime-permission-warning').textContent.includes('Permission unknown'), 'disconnect clears known elevation');
      assert.ok(document.querySelector('.runtime-notice[role="alert"]'), 'the disconnect reason remains outside the disclosure');
      receiveStatus('connecting'); flushSync();
      assert.equal(document.querySelector('.power-summary').dataset.state, 'error', 'reconnecting does not silently clear a pending error');
      ready(false);
      assert.equal(document.querySelectorAll('.drawer input[role="switch"]').length, 0, 'permission settings are absent from the runtime center');
      assert.equal(document.querySelector('.login-toggle'), null);
      assert.equal(document.querySelector('.permission-startup'), null);
      const off = [...document.querySelectorAll('.runtime-actions button')].find(button => button.textContent.trim() === 'Turn off');
      assert.ok(off && !off.disabled, 'stop remains a primary visible action');
      off.click(); await settle(); await new Promise(resolve => setTimeout(resolve, 150)); await settle();
      assert.equal(stored.enabled, false, 'stop must still use the existing host persistence path');
      assert.equal(stored.showHotzoneHint, false, 'turning off all features must retain the hint choice');
      assert.equal(document.querySelector('.power-summary').dataset.state, 'off');
      assert.equal(document.querySelector('.connection').textContent.trim(), 'Off');
      assert.equal(displayStatus.querySelector('.display-status').textContent, 'Preview');
      assert.equal(displayStatus.classList.contains('pending'), false);
      assert.equal(document.querySelector('.runtime-actions .apply').dataset.action, 'start');
      assert.equal(document.querySelectorAll('.runtime-actions button').length, 2, 'the redundant disabled stop action is not rendered');
      assert.equal(document.querySelector('.power-orb').classList.contains('on'), false);
      const on = [...document.querySelectorAll('.runtime-actions button')].find(button => button.textContent.trim() === 'Turn on');
      assert.ok(on && !on.disabled, 'start remains available after stopping');
      deferStart = true;
      const beforeSlowStart = startCalls;
      on.click(); await settle();
      assert.equal(document.querySelector('.master').getAttribute('aria-busy'), 'true', 'the power switch exposes pending work before host startup');
      assert.ok(document.querySelector('.master-status').textContent.trim(), 'pending work is announced to screen readers');
      assert.equal(startCalls, beforeSlowStart, 'the visible UI gets a paint opportunity before starting native work');
      document.querySelector('.master input').dispatchEvent(new Event('change')); await settle();
      await new Promise(resolve => setTimeout(resolve, 150)); await settle();
      assert.equal(startCalls, beforeSlowStart + 1, 'repeated changes must never launch a second helper');
      assert.equal(document.querySelector('.master input').disabled, true, 'slow startup keeps the lifecycle guard active');
      open(3); await settle();
      assert.ok(document.querySelector('.gesture-catalog'), 'navigation remains usable during slow startup');
      open(0); await settle();
      assert.equal(document.querySelector('.power-summary').dataset.state, 'starting', 'pending native startup never claims success');
      finishStart({ ok: true }); await settle(); deferStart = false;
      assert.equal(stored.enabled, true);
      assert.equal(document.querySelector('.power-summary').dataset.state, 'starting', 'native launch alone is not an authenticated ready');
      ready(false);
      assert.equal(document.querySelector('.master').getAttribute('aria-busy'), 'false', 'ready clears pending feedback');
      open(3); await settle();
      const continuousRange = document.querySelector('.gesture-controls input[min="12"]');
      assert.ok(continuousRange, 'use the real continuous gesture setting');
      continuousRange.focus();
      const beforeContinuousSaves = saves;
      for (let index = 0; index < 60; index++) {
        continuousRange.value = String(20 + index);
        continuousRange.dispatchEvent(new Event('input', { bubbles: true }));
        flushSync();
      }
      assert.equal(saves, beforeContinuousSaves, 'continuous frames must not normalize and persist every intermediate value');
      assert.equal(continuousRange.value, '79', 'the live control updates before persistence');
      assert.equal(document.activeElement, continuousRange, 'rendering must preserve the active input');
      continuousRange.dispatchEvent(new Event('change', { bubbles: true })); await settle();
      assert.equal(saves, beforeContinuousSaves + 1, 'release flushes exactly the final input snapshot');
      assert.equal(stored.mouseGestures.minDistance, 79);
      for (const index of [4, 3, 4, 3]) { open(index); await settle(); }
      assert.equal(document.querySelector('.gesture-controls input[min="12"]').value, '79', 'rapid page switches retain the edited value');
      const finishingRange = document.querySelector('.gesture-controls input[min="12"]');
      finishingRange.value = '80'; finishingRange.dispatchEvent(new Event('input', { bubbles: true })); flushSync();
      open(0); await settle();
      assert.equal(stored.mouseGestures.minDistance, 80, 'switching pages flushes a pending final value');
      document.querySelector('.runtime-actions .apply').click(); await settle();
      await new Promise(resolve => setTimeout(resolve, 150)); await settle();
      assert.equal(stored.enabled, false);
      const startsBeforeSaveFailure = startCalls;
      failSaves = true;
      document.querySelector('.runtime-actions .apply').click(); await settle();
      await new Promise(resolve => setTimeout(resolve, 150)); await settle();
      assert.equal(startCalls, startsBeforeSaveFailure, 'a failed master-switch save never starts the helper');
      assert.equal(document.querySelector('.master input').checked, false, 'failed persistence rolls the switch back');
      assert.equal(document.querySelector('.master input').disabled, false, 'failed persistence releases the lifecycle guard');
      failSaves = false;
      document.querySelector('.runtime-actions .apply').click(); await settle();
      await new Promise(resolve => setTimeout(resolve, 150)); await settle(); ready(false);

      const unmountedLogin = deferred(), unmountedAdmin = deferred();
      startupReads.push(unmountedLogin); adminStartupReads.push(unmountedAdmin);
      window.dispatchEvent(new Event('focus')); await settle();
      const retiredStartupChanged = startupChanged;
      await unmount(component); document.body.replaceChildren();
      const readsAfterUnmount = [startupReadCalls, adminStartupReadCalls];
      retiredStartupChanged('late-unmounted-error');
      unmountedLogin.resolve({ enabled: true }); unmountedAdmin.resolve({ enabled: true }); await settle();
      assert.deepEqual([startupReadCalls, adminStartupReadCalls], readsAfterUnmount, 'unmount invalidates pending refreshes and ignores a queued old subscription callback');
      for (const language of ['en-US', 'zh-CN']) {
        stored.enabled = false;
        localStorage.setItem('convenient-window-language', language);
        helperInstalled = false;
        component = mount(App, { target: document.body }); flushSync(); await settle(); open(1);
        assert.equal(hotzoneHint().checked, false, 'remounting with all features off must retain the hint choice');
        assert.equal(stored.enabled, false);
        assert.equal(hotzoneHint().getAttribute('aria-label'), language === 'en-US' ? 'Show translucent hint area' : '显示边角提示区');
        open(0);
        assert.equal(document.querySelector('.power-summary').dataset.state, 'missing');
        assert.equal(document.querySelector('.power-orb').classList.contains('on'), false);
        assert.ok(document.querySelector('.helper-install-card'), 'missing files must expose recovery guidance');
        assert.equal(document.querySelector('.runtime-actions .apply').dataset.action, 'start');
        assert.equal(document.querySelector('.runtime-actions .apply').disabled, true, 'cannot start missing files');
        assert.equal(runtimeDetails().open, false);
        assert.equal(document.querySelector('.power-summary h2').textContent.trim(), language === 'en-US' ? 'Helper not installed' : '助手未安装');

        await unmount(component); document.body.replaceChildren();
      }
      localStorage.setItem('convenient-window-navigation', JSON.stringify({ order: ['power', 'hotzones', 'edge-hide', 'gestures', 'beautification', 'window-layouts'], visible: ['power', 'hotzones', 'edge-hide', 'gestures'] }));
      stored.enabled = false;
      helperInstalled = true;
      component = mount(App, { target: document.body }); flushSync(); await settle();
      document.querySelector('.settings-toggle').click(); flushSync();
      const composerHost = document.createElement('div');
      document.body.append(composerHost);
      const opened = [];
      const changes = [];
      const label = id => id;
      const description = id => id + ' description';
      const composerUi = key => String(key);
      const bubble = id => composerHost.querySelector('button[aria-describedby="navigation-composer-description-' + id + '"]')?.closest('.composer-bubble');
      const button = id => composerHost.querySelector('button[aria-describedby="navigation-composer-description-' + id + '"]');
      const dispatchPointer = (type, target, options = {}) => {
        const event = new PointerEvent(type, { bubbles: true, cancelable: true, pointerId: options.pointerId ?? 7, clientX: options.clientX ?? 0, clientY: options.clientY ?? 0, button: options.button ?? 0 });
        target.dispatchEvent(event); flushSync();
      };
      const mountComposer = async preferences => {
        composerHost.replaceChildren();
        const composer = mount(NavigationComposer, { target: composerHost, props: { preferences, label, description, ui: composerUi, onChange: value => changes.push(value), onOpen: id => opened.push(id) } });
        flushSync(); await settle(); await new Promise(resolve => setTimeout(resolve, 0)); flushSync();
        return composer;
      };
      const interactionPreferences = { order: [...defaultNavigationPreferences().order], visible: ['power', 'hotzones', 'edge-hide', 'gestures'] };
      let composer = await mountComposer(interactionPreferences);
      const sourceBubble = bubble('hotzones');
      const edgeBubble = bubble('edge-hide');
      assert.ok(sourceBubble && edgeBubble, 'navigation composer must expose stable pointer bubbles');
      const edgeInitialTransform = edgeBubble.style.transform;
      dispatchPointer('pointerdown', button('hotzones'), { clientX: 105, clientY: 27 });
      dispatchPointer('pointermove', window, { clientX: 300, clientY: 27 });
      assert.ok(sourceBubble.style.transform.split(' ').join('').includes('translate3d(277px,4px,0)'), 'dragging bubble must follow the pointer relative to the stage: ' + sourceBubble.style.transform);
      assert.notEqual(edgeBubble.style.transform, edgeInitialTransform, 'neighbor must animate out of the source slot during preview');
      assert.ok(composerHost.querySelector('.composer-placeholder'), 'drag preview must expose a visible insertion placeholder');
      dispatchPointer('pointerup', window, { clientX: 300, clientY: 27 });
      assert.equal(changes.length, 1, 'same-row pointer drop must commit exactly once');
      assert.deepEqual(changes[0].order.slice(0, 5), ['power', 'edge-hide', 'gestures', 'hotzones', 'beautification'], 'same-row pointer drop must persist the preview order');
      assert.equal(changes[0].visible.length, 4, 'same-row drop must retain the four configured feature slots');
      await unmount(composer); flushSync();

      composer = await mountComposer(changes[0]);
      dispatchPointer('pointerdown', button('window-layouts'), { clientX: 105, clientY: 120 });
      dispatchPointer('pointermove', window, { clientX: 105, clientY: 27 });
      dispatchPointer('pointerup', window, { clientX: 105, clientY: 27 });
      assert.equal(changes.length, 2, 'hidden-to-active pointer drop must commit exactly once');
      assert.equal(changes[1].visible.length, 5, 'hidden-to-active drop must add one configurable slot');
      assert.equal(changes[1].order.includes('window-layouts'), true, 'hidden-to-active drop must keep the moved feature in the order');
      await unmount(composer); flushSync();

      composer = await mountComposer({ ...changes[1], visible: [...changes[1].visible, 'floating-stash'] });
      const rejectedHiddenTransform = bubble('beautification').style.transform;
      dispatchPointer('pointerdown', button('beautification'), { clientX: 137, clientY: 120 });
      dispatchPointer('pointermove', window, { clientX: 160, clientY: 27 });
      assert.ok(composerHost.querySelector('.composer-tray-active.rejected'), 'a sixth entry over a full top row must flag the row');
      assert.equal(bubble('beautification').classList.contains('rejected'), true, 'the dragged bubble must expose the rejection state');
      assert.equal(composerHost.querySelector('.composer-placeholder'), null, 'a rejected preview must not open an insertion slot');
      dispatchPointer('pointerup', window, { clientX: 160, clientY: 27 });
      assert.equal(changes.length, 2, 'a rejected drop must not persist a sixth entry');
      assert.equal(bubble('beautification').style.transform, rejectedHiddenTransform, 'a rejected drop must return the bubble to its spare slot');
      await unmount(composer); flushSync();

      const rollbackBaseline = changes[1];
      composer = await mountComposer(rollbackBaseline);
      const rollbackSource = bubble('edge-hide');
      dispatchPointer('pointerdown', button('edge-hide'), { clientX: 105, clientY: 27 });
      dispatchPointer('pointermove', window, { clientX: 105, clientY: 120 });
      const draggingTransform = rollbackSource.style.transform;
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); flushSync();
      assert.equal(changes.length, 2, 'Escape cancellation must roll back without persistence');
      assert.notEqual(bubble('edge-hide').style.transform, draggingTransform, 'Escape cancellation must restore the settled bubble position');
      assert.equal(bubble('edge-hide').classList.contains('dragging'), false, 'Escape cancellation must clear the dragging state');
      assert.equal(composerHost.querySelector('.composer-placeholder'), null, 'Escape cancellation must remove the preview placeholder');
      await unmount(composer); flushSync();

      composer = await mountComposer(rollbackBaseline);
      const outsideButton = button('edge-hide');
      dispatchPointer('pointerdown', outsideButton, { clientX: 105, clientY: 27 });
      dispatchPointer('pointermove', window, { clientX: 700, clientY: 500 });
      dispatchPointer('pointerup', window, { clientX: 700, clientY: 500 });
      outsideButton.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); flushSync();
      assert.equal(changes.length, 2, 'dropping outside the composer must not persist a partial preview');
      assert.deepEqual(opened, [], 'a pointer drag ending outside must not be misinterpreted as a feature click');
      await new Promise(resolve => setTimeout(resolve, 0));
      outsideButton.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); flushSync();
      assert.deepEqual(opened, ['edge-hide'], 'a later intentional click must still open the feature');
      await unmount(composer); composerHost.remove(); document.body.replaceChildren();
      console.log('App UI host regression passed');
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
      Object.defineProperty(window.navigator, "userAgent", { value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)", configurable: true });
      class ResizeObserver {
        constructor(callback) { this.callback = callback; }
        observe(target) { this.callback([{ target, contentRect: target.getBoundingClientRect() }], this); }
        unobserve() {}
        disconnect() {}
      }
      window.ResizeObserver = ResizeObserver;
      for (const name of ['window', 'document', 'localStorage', 'Node', 'Text', 'Comment', 'Element', 'HTMLElement', 'HTMLInputElement', 'HTMLMediaElement', 'Event', 'PointerEvent', 'KeyboardEvent', 'MouseEvent', 'MutationObserver', 'getComputedStyle', 'requestAnimationFrame', 'cancelAnimationFrame']) {
        globalThis[name] = name === 'window' ? window : window[name];
      }
      globalThis.ResizeObserver = ResizeObserver;
      Object.defineProperty(globalThis, 'navigator', { value: window.navigator, configurable: true });
      const nativeRect = window.HTMLElement.prototype.getBoundingClientRect;
      const nativeClientWidth = Object.getOwnPropertyDescriptor(window.HTMLElement.prototype, 'clientWidth')?.get;
      window.HTMLElement.prototype.getBoundingClientRect = function() {
        if (this.classList?.contains('composer-stage')) return { x: 0, y: 0, left: 0, top: 0, right: 320, bottom: 148, width: 320, height: 148, toJSON() { return this; } };
        return nativeRect.call(this);
      };
      Object.defineProperty(window.HTMLElement.prototype, 'clientWidth', { configurable: true, get() { return this.classList?.contains('composer-stage') ? 320 : nativeClientWidth?.call(this) ?? 0; } });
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
    const output = execFileSync(process.execPath, [nodePath.join(directory, "run.mjs")], {
      encoding: "utf8", timeout: 30000, stdio: "pipe"
    });
    expect(output).toContain("App UI host regression passed");
  } finally {
    if (nodePath.dirname(nodePath.resolve(directory)) !== nodePath.resolve(import.meta.dirname)) throw new Error("Unexpected test directory");
    rmSync(directory, { recursive: true, force: true });
  }
}, 60000);
