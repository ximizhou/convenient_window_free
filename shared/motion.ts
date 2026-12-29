// Read once per host document. Minifiers may serialize 200ms as .2s.
function readMotion(doc: Document) {
  const css = doc.defaultView?.getComputedStyle(doc.documentElement);
  const millis = (name: string) => {
    const value = css?.getPropertyValue('--dur-' + name).trim() || '';
    return (parseFloat(value) || 0) * (value.endsWith('ms') ? 1 : 1000);
  };
  return {
    media: doc.defaultView?.matchMedia?.('(prefers-reduced-motion: reduce)'),
    easing: css?.getPropertyValue('--ease-out').trim() || 'ease-out',
    fast: millis('fast'), base: millis('base'), mid: millis('mid'),
  };
}

const preferences = new WeakMap<Document, ReturnType<typeof readMotion>>();
const surfaces = new WeakSet<Element>();
const moves = new WeakMap<Element, Animation>();
const stages = new WeakMap<HTMLElement, Animation>();
const easeOut = (t: number) => 1 - (1 - t) ** 3;

function duration(node: HTMLElement, token: 'fast' | 'base' | 'mid') {
  const motion = preferences.get(node.ownerDocument);
  return !motion || motion.media?.matches ? 0 : motion[token];
}

// Svelte reverses from the presented value and makes a departing element inert.
// Only the outer surface travels. The scroll container never moves or scales.
export function surface(node: HTMLElement, kind: 'drawer' | 'pane' | 'menu' | 'undo' | 'dialog') {
  surfaces.add(node);
  return {
    get duration() { return duration(node, kind === 'drawer' ? 'mid' : kind === 'pane' ? 'fast' : 'base'); },
    easing: easeOut,
    css: (t: number, u: number) => {
      if (kind === 'pane') return 'opacity:' + (1 - .4 * u);
      const opacity = 'opacity:' + t + ';';
      if (kind === 'drawer') {
        // Svelte can reuse the outro after a reversal. Read this departure's
        // inline offset while generating keyframes, without a layout read.
        const offset = parseFloat(node.style.translate) || 0;
        return 'translate:calc(' + (offset * t) + 'px + ' + (100 * u) + '%) 0';
      }
      if (kind === 'menu') return opacity + 'translate:0 calc(var(--menu-origin, -5px) * ' + u + ')';
      if (kind === 'undo') return opacity + 'translate:0 ' + 7 * u + 'px';
      return opacity + 'scale:' + (1 - .025 * u);
    },
  };
}

export function motionRoot(node: HTMLElement) {
  const doc = node.ownerDocument;
  const motion = readMotion(doc);
  preferences.set(doc, motion);
  const { media } = motion;
  const detachDisclosures = followDisclosure(node);
  // CSS follows media changes directly. Only finish our own scripted effects,
  // including Svelte's reversible transitions on portalled menus.
  const settle = () => {
    if (!media?.matches) return;
    for (const animation of doc.getAnimations?.() ?? []) {
      if (animation.playState !== 'running') continue;
      const effect = animation.effect as KeyframeEffect | null;
      const svelte = effect?.target && surfaces.has(effect.target) &&
        effect.getTiming().fill === 'forwards' && animation.onfinish;
      if (svelte || animation.id === 'cw-move' || animation.id === 'cw-change') animation.finish();
    }
  };
  media?.addEventListener('change', settle);
  return { destroy() {
    detachDisclosures();
    media?.removeEventListener('change', settle);
    preferences.delete(doc);
  } };
}

// Discrete values only. A burst of updates shares one short fade and always
// exposes the newest value to layout, keyboard users and screen readers.
export function changed(node: HTMLElement, value: unknown) {
  let animation: Animation | undefined;
  return {
    update(next: unknown) {
      if (Object.is(value, next)) return;
      value = next;
      if (animation?.playState === 'running') return;
      const ms = duration(node, 'fast');
      if (ms) animation = node.animate([{ opacity: .62 }, { opacity: 1 }], {
        id: 'cw-change', duration: ms, easing: preferences.get(node.ownerDocument)?.easing,
      });
    },
    destroy() { animation?.cancel(); },
  };
}

function play(node: Element, frames: Keyframe[], ms: number) {
  const animation = node.animate(frames, {
    id: 'cw-move', duration: ms, easing: preferences.get(node.ownerDocument)?.easing,
  });
  moves.set(node, animation);
  return animation;
}

const sceneTargets = '.physical-monitor, .mode-nav';
const contents = '.screen-labels, .screen > small, .nav-label';
const captions = '.nav-label > svg, .nav-label > b';

export function stopScene(root: HTMLElement | null) {
  if (!root) return;
  root.querySelectorAll<HTMLElement>(sceneTargets + ', ' + contents + ', ' + captions).forEach(node => moves.get(node)?.cancel());
  const drawer = root.querySelector<HTMLElement>('.drawer');
  if (drawer) moves.get(drawer)?.cancel();
  for (const animation of drawer?.getAnimations?.() ?? []) {
    if (animation.playState === 'running' && animation.effect?.getTiming().fill === 'forwards' && animation.onfinish) {
      animation.finish();
    }
  }
}

// The drawer has a single moving edge. Capture it before Svelte updates the
// pane width. An interrupted entrance, width change or exit resumes at that
// exact edge rather than adding a second translation on top of the first.
export function moveDrawer(root: HTMLElement | null, mode: string | null) {
  if (!root) return;
  const previous = root.querySelector<HTMLElement>('.drawer');
  const ms = duration(root, 'mid');
  if (!ms) {
    if (previous) previous.style.removeProperty('translate');
    return;
  }
  const rect = previous?.getBoundingClientRect();
  if (previous) moves.get(previous)?.cancel();
  if (mode === null) {
    if (previous && rect) {
      // Hold the presented position until the native Svelte outro takes
      // over. Keep the old size when the parent drops its mode-specific CSS.
      const offset = rect.right - root.getBoundingClientRect().right;
      previous.style.setProperty('--exit-width', rect.width + 'px');
      previous.style.setProperty('--exit-height', rect.height + 'px');
      previous.style.translate = offset + 'px';
    }
    return;
  }
  queueMicrotask(() => {
    const drawer = root.querySelector<HTMLElement>('.drawer');
    if (!drawer || drawer.inert) return;
    drawer.style.removeProperty('translate');
    delete drawer.dataset.adjusting;
    if (!duration(root, 'mid') || root.classList.contains('resizing')) return;
    const end = drawer.getBoundingClientRect();
    const dx = (rect?.left ?? end.right) - end.left;
    if (Math.abs(dx) < 1 || !end.width) return;
    drawer.dataset.adjusting = dx < 0 ? 'in' : 'out';
    if (dx < 0) drawer.style.setProperty('--tail', Math.ceil(-dx / 2) + 'px');
    const motion = play(drawer, [{ translate: dx + 'px' }, { translate: '0px' }], ms);
    motion.oncancel = motion.onfinish = () => {
      if (moves.get(drawer) === motion && !drawer.inert) delete drawer.dataset.adjusting;
    };
  });
}

// Capture both sets of bounds in batches. The browser interpolates the result;
// no per-frame JS, style reads or layout writes. Interruptions start at the
// currently presented rectangle, including partial scale and translation.
function positions(nodes: HTMLElement[]) {
  const before = nodes.map(node => node.getBoundingClientRect());
  return () => {
    for (const node of nodes) {
      moves.get(node)?.cancel();
      node.querySelectorAll(contents + ', ' + captions).forEach(child => moves.get(child)?.cancel());
    }
    const anchor = nodes.find(node => node.isConnected);
    if (!anchor) return;
    const ms = duration(anchor, 'mid');
    if (!ms) return;
    const after = nodes.map(node => node.getBoundingClientRect());
    // When the bar grows past a responsive breakpoint, preserve the icons at
    // the centre of each cell until it can accommodate the enlarged caption.
    const navIndex = nodes.findIndex(node => node.classList.contains('mode-nav'));
    const nav = nodes[navIndex];
    const offsets = nav && before[navIndex].width < after[navIndex].width * .85 ? Array.from(nav.querySelectorAll<HTMLElement>('.nav-label'), label => {
      const icon = label.querySelector('svg')!;
      const text = label.querySelector('b')!;
      const cell = label.parentElement!.getBoundingClientRect();
      const r = icon.getBoundingClientRect();
      return { icon, text, x: cell.x - r.x + (cell.width - r.width) / 2,
        y: cell.y - r.y + (cell.height - r.height) / 2 };
    }) : [];
    nodes.forEach((node, index) => {
      const a = before[index], b = after[index];
      if (!a.width || !b.width || !a.height || !b.height || !node.isConnected) return;
      const dx = a.left - b.left + (a.width - b.width) / 2;
      const dy = a.top - b.top + (a.height - b.height) / 2;
      const monitor = node.classList.contains('physical-monitor');
      if (Math.abs(dx) + Math.abs(dy) < 1 && a.width === b.width && a.height === b.height) return;
      const labels = node.querySelectorAll<HTMLElement>(contents);
      const sx = a.width / b.width;
      const sy = a.height / b.height;
      // Use one transform track. Independent scale + translate tracks can
      // rerasterize the full preview at every intermediate scale in WebView.
      const from = { transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})` };
      const motion = play(node, [from, { transform: 'none' }], ms);
      if (monitor && node.classList.contains('active-monitor')) {
        const stage = node.parentElement!;
        // The workspace clips at the window edge. During travel, only the
        // moving sheet should mask the preview, not its final, smaller stage.
        stages.set(stage, motion);
        stage.classList.add('shifting');
        const done = () => {
          if (stages.get(stage) === motion) stage.classList.remove('shifting');
        };
        motion.onfinish = motion.oncancel = done;
      }
      // Counter horizontal stretch once for the whole label, including icons.
      if (labels.length && Math.abs(sx - sy) > .01) {
        const inverse = Array.from({ length: 17 }, (_, i) => {
          const t = i / 16;
          const scale = (sy + (1 - sy) * t) / (sx + (1 - sx) * t);
          return { transform: 'scaleX(' + scale + ')' };
        });
        labels.forEach(label => play(label, inverse, ms));
        if (node === nav && sx < .85) {
          for (const {icon, text, x, y} of offsets) {
            if (Math.abs(x) + Math.abs(y) < 1) continue;
            play(icon, [{ translate: x + 'px ' + y + 'px' }, { translate: '0px 0px' }], ms);
            play(text, [{ opacity: 0 }, { opacity: 0, offset: .8 }, { opacity: 1 }], ms);
          }
        }
      }
    });
  };
}

// Keep adjacent content attached to native disclosures, including nested
// feature introductions. Only visit the rows that can cross the viewport.
function followDisclosure(root: HTMLElement) {
  let commit: (() => void) | undefined;
  const observer = new MutationObserver(() => {
    observer.disconnect();
    commit?.();
    commit = undefined;
  });
  function prepare(event: MouseEvent) {
    if (event.defaultPrevented || !(event.target instanceof Element)) return;
    const details = event.target.closest('summary')?.parentElement;
    if (details?.tagName !== 'DETAILS' || details.getAttribute('name') === 'settings-group' || !duration(root, 'base')) return;
    const pane = details.closest('.drawer-body');
    if (!pane) return;
    const block = details.closest<HTMLElement>('.feature-intro, .gesture-intro, .startup-item') ?? details;
    const rows = [block];
    const bottom = pane.getBoundingClientRect().bottom + (details.hasAttribute('open') ? block.getBoundingClientRect().height : 0);
    for (let next = block.nextElementSibling; next instanceof HTMLElement; next = next.nextElementSibling) {
      if (next.getBoundingClientRect().top >= bottom) break;
      rows.push(next);
    }
    if (rows.length < 2) return;
    observer.disconnect();
    commit = captureRows(rows, block);
    observer.observe(details, { attributeFilter: ['open'] });
  }
  root.addEventListener('click', prepare);
  return () => {
    observer.disconnect();
    root.removeEventListener('click', prepare);
  };
}

// Native details, including exclusive groups, own the final layout, focus
// and open state. Only move the affected headings and clip the new content.
// A second click measures the live positions, including any partial travel.
export function captureRows(rows: HTMLElement[], section?: HTMLElement) {
  if (!rows.length || !duration(rows[0], 'base')) return;
  const before = rows.map(row => row.getBoundingClientRect());
  rows.forEach(row => moves.get(row)?.cancel());
  return () => {
    const ms = duration(rows[0], 'base');
    if (!ms || !rows[0].isConnected) return;
    const after = rows.map(row => row.getBoundingClientRect());
    rows.forEach((row, index) => {
      const a = before[index], b = after[index];
      const dy = a.top - b.top;
      const visible = before[index + 1] ? before[index + 1].top - a.top : a.height;
      let grow = 0;
      if (row === section && after[index + 1]) {
        grow = Math.max(0, after[index + 1].top - b.top - visible);
      } else if (!section && row.tagName === 'DETAILS') {
        grow = b.height - visible;
      }
      if (Math.abs(dy) < 1 && Math.abs(grow) < 1) return;
      const from: Keyframe = { translate: '0 ' + dy + 'px' };
      const to: Keyframe = { translate: '0 0' };
      if (grow !== 0) {
        from.clipPath = 'inset(-5px -5px ' + grow + 'px)';
        to.clipPath = 'inset(-5px -5px 0px)';
      }
      play(row, [from, to], ms);
    });
  };
}

export function reorder(list: HTMLElement, update: () => void) {
  const commit = captureRows(Array.from(list.children) as HTMLElement[]);
  update();
  if (commit) queueMicrotask(commit);
}

export function moveScene(root: HTMLElement | null, _mode: string | null, _display: string) {
  if (!root || root.classList.contains('resizing') || !duration(root, 'mid')) return;
  queueMicrotask(positions(Array.from(root.querySelectorAll<HTMLElement>(sceneTargets))));
}
