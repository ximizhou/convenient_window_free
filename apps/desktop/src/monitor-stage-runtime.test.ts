import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { build } from "vite";
import { expect, it } from "vitest";

it("updates seam controls when displays change without repeating the topology scan", async () => {
  const directory = mkdtempSync(join(import.meta.dirname, ".monitor-stage-runtime-"));
  try {
    const entry = join(directory, "entry.ts");
    writeFileSync(entry, `
      import assert from 'node:assert/strict';
      import { flushSync } from 'svelte';
      import { createClassComponent } from 'svelte/legacy';
      import MonitorStage from '../MonitorStage.svelte';
      const settle = async () => { for (let i = 0; i < 8; i++) { await Promise.resolve(); flushSync(); } };
      const display = (id, left, top, right, bottom) => ({ id, primary: id === 'primary', bounds: {left, top, right, bottom}, workArea: {left, top, right, bottom} });
      const primary = display('primary', 0, 0, 1920, 1080);
      const right = display('right', 1920, 0, 3840, 1080);
      const toggles = [];
      globalThis.__topologyCalls = 0;
      const component = createClassComponent({ component: MonitorStage, target: document.body, props: {
        displays: [primary, right], selectedDisplayId: primary.id, mode: 'edge-hide', english: false,
        selectedZone: 'top-left', hotzonesEnabled: false, hotzones: [], edgeHideEnabled: true, edgeHideEdges: ['left', 'right'],
        onSelectDisplay() {}, onSelectZone() {}, onToggleEdge: edge => toggles.push(edge)
      } });
      const edge = name => document.querySelector('.active-monitor .window-demo .edge-' + name);
      await settle();
      const initialScans = globalThis.__topologyCalls;
      assert.equal(edge('right').disabled, true, 'a fully covered seam cannot be selected');
      assert.equal(edge('left').disabled, false);
      edge('left').click();
      assert.deepEqual(toggles, ['left']);
      component.$set({ selectedDisplayId: right.id });
      await settle();
      assert.equal(edge('left').disabled, true, 'switching displays recalculates the seam');
      assert.equal(edge('right').disabled, false);
      component.$set({ displays: [right] });
      await settle();
      assert.equal(edge('left').disabled, false, 'disconnecting a neighbor releases the edge');
      component.$set({ displays: [primary, {...right, bounds: {...right.bounds, top: 300}}], selectedDisplayId: primary.id });
      await settle();
      assert.equal(edge('right').disabled, false, 'a partially exposed edge remains available');
      component.$set({ displays: [primary, right] });
      await settle();
      assert.equal(edge('right').disabled, true, 'full coverage is reapplied immediately');
      const scansBeforeLanguage = globalThis.__topologyCalls;
      component.$set({ english: true });
      await settle();
      assert.doesNotMatch(document.body.textContent, /[\\u4e00-\\u9fff]/);
      assert.match(edge('right').getAttribute('title'), /seam|edge|display/i);
      assert.equal(globalThis.__topologyCalls, scansBeforeLanguage, 'language changes must not recalculate topology');
      console.log('monitor stage scans: ' + JSON.stringify({initialScans, topologyChanges: 4, totalScans: globalThis.__topologyCalls}));
      assert.equal(initialScans, 1, 'one selected display needs one topology scan');
      assert.equal(globalThis.__topologyCalls, 5, 'one scan per actual topology/selection update');
      const third = display('third', 3840, 0, 5760, 1080);
      component.$set({ displays: [primary, right, third], selectedDisplayId: third.id });
      await settle();
      const slots = () => [...document.querySelectorAll('.companion-monitor')].map(node => node.style.getPropertyValue('--slot'));
      assert.deepEqual(slots(), ['0', '1'], 'companion monitors have separate stack slots');
      component.$set({ selectedDisplayId: primary.id });
      await settle();
      assert.deepEqual(slots(), ['0', '1'], 'switching the selected monitor reassigns companion slots');
      assert.equal(document.querySelector('.active-monitor').style.getPropertyValue('--slot'), '0');
      component.$destroy();
      assert.equal(document.body.children.length, 0);
      console.log('monitor stage runtime passed');
    `);
    await build({
      root: dirname(import.meta.dirname), configFile: false, logLevel: "silent",
      plugins: [{ name: "count-topology-scans", enforce: "pre", transform(code, id) {
        if (!id.replaceAll("\\", "/").endsWith("/monitor-topology.ts")) return;
        return code.replace("return edges.filter", "globalThis.__topologyCalls = (globalThis.__topologyCalls ?? 0) + 1; return edges.filter");
      } }, svelte()],
      build: { target: "esnext", minify: false, outDir: join(directory, "bundle"),
        lib: { entry, formats: ["es"], fileName: () => "entry.mjs" }, rollupOptions: { external: ["node:assert/strict"] } }
    });
    const run = join(directory, "run.mjs");
    writeFileSync(run, `
      import { Window } from 'happy-dom';
      const window = new Window();
      for (const name of ['window', 'document', 'Node', 'Element', 'Text', 'Comment', 'HTMLElement', 'HTMLInputElement', 'HTMLMediaElement', 'KeyboardEvent']) globalThis[name] = name === 'window' ? window : window[name];
      try { await import('./bundle/entry.mjs'); } finally { await window.happyDOM.close(); }
    `);
    const output = execFileSync(process.execPath, [run], { encoding: "utf8", timeout: 30000 });
    console.log(output.trim());
    expect(output).toContain("monitor stage runtime passed");
  } finally {
    if (dirname(resolve(directory)) !== resolve(import.meta.dirname)) throw new Error("Unexpected monitor test directory");
    rmSync(directory, { recursive: true, force: true });
  }
}, 60000);
