import type { AppSettings, ModifierKey, MouseGestureSettings } from '../apps/desktop/src/types';
import { addModifierVariant } from '../apps/desktop/src/modifier-variants';

export const STASH_ACTION = 'toggle-floating-stash';
export const floatingDefaults = {
  enabled: true, hoverToOpen: false, centerOnly: true, autoAvoid: true, hoverDelayMs: 300, leaveDelayMs: 0, iconSize: 44,
  iconOpacity: 100, dockedOpacity: 50, windowOpacity: 100
};
export type FloatingStashSettings = typeof floatingDefaults;
export interface RestoreResult { restored: number; skipped: number }

export function normalizeFloatingStash(raw?: Partial<FloatingStashSettings>): FloatingStashSettings {
  function clamp(key: 'hoverDelayMs' | 'leaveDelayMs' | 'iconSize' | 'iconOpacity' | 'dockedOpacity' | 'windowOpacity', min: number, max: number) {
    const v = raw?.[key];
    return typeof v === 'number' && Number.isFinite(v)
      ? Math.min(max, Math.max(min, Math.round(v))) : floatingDefaults[key];
  }
  return {
    enabled: typeof raw?.enabled === 'boolean' ? raw.enabled : floatingDefaults.enabled,
    hoverToOpen: raw?.hoverToOpen === true,
    centerOnly: raw?.centerOnly !== false,
    autoAvoid: raw?.autoAvoid !== false,
    hoverDelayMs: clamp('hoverDelayMs', 0, 1000),
    leaveDelayMs: clamp('leaveDelayMs', 0, 2000),
    iconSize: clamp('iconSize', 40, 48),
    iconOpacity: clamp('iconOpacity', 10, 100),
    dockedOpacity: clamp('dockedOpacity', 10, 100),
    windowOpacity: clamp('windowOpacity', 10, 100)
  };
}

// Binding is opt-in. Never replace a user action, or re-add a removed binding on load.
export function circleBinding(mouse: MouseGestureSettings) {
  const circle = mouse.gestures.find(g => g.id === 'gesture-circle');
  const slot = circle?.modifierActions?.find(v => v.modifiers.length === 1 && v.modifiers[0] === 'shift');
  if (!circle || circle.mode !== 'action' || !circle.samples.length) return 'unavailable';
  if (slot?.action.kind === STASH_ACTION) return mouse.enabled && circle.enabled ? 'active' : 'paused';
  return slot ? 'occupied' : 'available';
}

export function enableStashGesture(mouse: MouseGestureSettings): MouseGestureSettings {
  if (stashGesture(mouse)) return mouse.enabled ? mouse : { ...mouse, enabled: true };
  const state = circleBinding(mouse);
  if (state !== 'available' && state !== 'paused') return mouse;
  const circle = mouse.gestures.find(g => g.id === 'gesture-circle')!;
  let modifierActions = circle.modifierActions;
  if (state === 'available') {
    const result = addModifierVariant(modifierActions, ['shift']);
    if (!result.ok) return mouse;
    result.variants[result.variants.length - 1].action = { kind: STASH_ACTION };
    modifierActions = result.variants;
  }
  return { ...mouse, enabled: true, gestures: mouse.gestures.map(g => g === circle ? { ...g, enabled: true, modifierActions } : g) };
}

export function stashGesture(mouse: MouseGestureSettings) {
  for (const gesture of mouse.gestures) {
    if (gesture.mode !== 'action' || !gesture.enabled || !gesture.samples.length) continue;
    const modifiers = gesture.action.kind === STASH_ACTION ? [] : gesture.modifierActions?.find(v => v.action.kind === STASH_ACTION)?.modifiers;
    if (modifiers) return { gesture, modifiers };
  }
  return null;
}

export function stashEditorTarget(mouse: MouseGestureSettings): { id: string; modifiers: ModifierKey[] } {
  const bound = stashGesture(mouse);
  if (bound) return { id: bound.gesture.id, modifiers: bound.modifiers };
  return { id: 'gesture-circle', modifiers: ['occupied', 'paused'].includes(circleBinding(mouse)) ? ['shift'] : [] };
}

// A v7 helper may predate the new action. Project only its wire copy so a
// later reconnection to a current helper still receives all saved bindings.
export function compatibleStashSettings(settings: AppSettings, supported: boolean, english?: boolean): AppSettings {
  if (supported && settings.floatingStash && english !== undefined) {
    const floatingStash = { ...settings.floatingStash, english };
    return { ...settings, floatingStash };
  }
  if (supported || !settings.floatingStash) return settings;
  const copy = structuredClone(settings);
  delete (copy as Partial<AppSettings>).floatingStash;
  function mask(slot: { action: { kind: string }; modifierActions?: { action: { kind: string } }[] }) {
    for (const target of [slot, ...(slot.modifierActions ?? [])]) {
      if (target.action.kind === STASH_ACTION) target.action = { kind: 'none' };
    }
  }
  copy.mouseGestures?.gestures?.forEach(mask);
  for (const zones of [copy.hotzones, ...(copy.monitorProfiles ?? []).map(p => p.hotzones)]) {
    zones?.forEach(z => z.actions.forEach(mask));
  }
  return copy;
}
