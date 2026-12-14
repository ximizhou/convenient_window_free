import { describe, expect, it } from 'vitest';
import { defaultSettings, normalizeSettings } from './settings-store';
import { mergePortable, project, validatePortable } from '../../../shared/config-sync';
import { circleBinding, compatibleStashSettings, enableStashGesture, floatingDefaults, STASH_ACTION } from '../../../shared/floating-stash';
import { settingsForHelper } from './runtime-settings';

const saved = () => ({ settings: structuredClone(defaultSettings), revision: 'one', preferences: {} });

describe('floating stash across hosts', () => {
  it('sends language only to a capable helper, never to disk or WebDAV', () => {
    const local = saved();
    expect(local.settings.floatingStash.autoAvoid).toBe(true);
    local.settings.floatingStash.autoAvoid = false;
    const wire = compatibleStashSettings(local.settings, true, true);
    expect(wire.floatingStash).toMatchObject({ autoAvoid: false, english: true });
    expect(local.settings.floatingStash).not.toHaveProperty('english');
    expect(normalizeSettings(wire).floatingStash).not.toHaveProperty('english');
    expect(project({ ...local, settings: wire }).settings.floatingStash).not.toHaveProperty('english');
    expect(compatibleStashSettings(local.settings, false, true)).not.toHaveProperty('floatingStash');
  });
  it('roundtrips the optional v1 payload without changing an old sync baseline', () => {
    const a = saved();
    const old = project(a);
    expect(old.settings).not.toHaveProperty('floatingStash');
    a.settings.floatingStash = { ...floatingDefaults, enabled: false, hoverDelayMs: 75, leaveDelayMs: 250, iconSize: 40 };
    const next = project(a);
    expect(next.settings.floatingStash).not.toHaveProperty('hoverToOpen');
    expect(next.settings.floatingStash).not.toHaveProperty('centerOnly');
    for (const key of ['iconOpacity','dockedOpacity','windowOpacity']) expect(next.settings.floatingStash).not.toHaveProperty(key);
    expect(mergePortable(next, saved()).settings.floatingStash).toEqual(a.settings.floatingStash);
    expect(mergePortable(old, a).settings.floatingStash).toEqual(floatingDefaults);
    expect(project({ ...a, ...mergePortable(old, a) })).toEqual(old);
    next.settings.floatingStash = { ...floatingDefaults, iconSize: 99 };
    expect(() => validatePortable(next)).toThrow('invalidSnapshot');
  });
  it('keeps opacity controls independent, bounded, and compatible with older profiles', () => {
    const a = saved();
    expect(a.settings.floatingStash).toMatchObject({ iconOpacity: 100, dockedOpacity: 50, windowOpacity: 100 });
    Object.assign(a.settings.floatingStash, { iconOpacity: 85, dockedOpacity: 35, windowOpacity: 76 });
    expect(mergePortable(project(a), saved()).settings.floatingStash).toEqual(a.settings.floatingStash);
    expect(settingsForHelper(a.settings).floatingStash).toEqual(a.settings.floatingStash);
    Object.assign(a.settings.floatingStash, { iconOpacity: 0, dockedOpacity: 111, windowOpacity: -1 });
    expect(normalizeSettings(a.settings).floatingStash).toMatchObject({iconOpacity:10,dockedOpacity:100,windowOpacity:10});
  });
  it('ignores the white rim by default and syncs explicit whole-tile activation', () => {
    const a = saved();
    expect(a.settings.floatingStash.centerOnly).toBe(true);
    a.settings.floatingStash.centerOnly = false;
    const projected = project(a);
    expect(mergePortable(projected, saved()).settings.floatingStash.centerOnly).toBe(false);
    expect(settingsForHelper(a.settings).floatingStash.centerOnly).toBe(false);
    projected.settings.floatingStash = { ...floatingDefaults, centerOnly: 'no' };
    expect(() => validatePortable(projected)).toThrow('invalidSnapshot');
  });
  it('defaults to clicking and only enables hovering with explicit opt-in', () => {
    const a = saved();
    expect(a.settings.floatingStash).toMatchObject({ hoverToOpen: false, hoverDelayMs: 300, leaveDelayMs: 0 });
    expect(settingsForHelper(a.settings).floatingStash).toEqual(floatingDefaults);
    a.settings.floatingStash.hoverToOpen = true;
    const projected = project(a);
    expect(mergePortable(projected, saved()).settings.floatingStash.hoverToOpen).toBe(true);
    expect(settingsForHelper(a.settings).floatingStash.hoverToOpen).toBe(true);
    projected.settings.floatingStash = { ...floatingDefaults, hoverToOpen: 'yes' };
    expect(() => validatePortable(projected)).toThrow('invalidSnapshot');
  });
  it('leaves a custom Shift binding intact and preserves the plain circle action', () => {
    const { mouseGestures: mouse } = saved().settings;
    const circle = mouse.gestures.find(g => g.id === 'gesture-circle')!;
    circle.modifierActions = [{ modifiers: ['shift'], action: { kind: 'shortcut', value: 'Ctrl+K' } }];
    expect(circleBinding(mouse)).toBe('occupied');
    expect(enableStashGesture(mouse)).toBe(mouse);
    expect(circle.modifierActions[0].action.value).toBe('Ctrl+K');
    circle.modifierActions = [];
    const enabled = enableStashGesture(mouse);
    expect(circleBinding(enabled)).toBe('active');
    expect(enableStashGesture(enabled)).toBe(enabled);
    expect(enabled.gestures.find(g => g.id === circle.id)?.action.kind).toBe('toggle-window-topmost');
    expect(circle.modifierActions).toHaveLength(0);
  });
  it('preserves per-monitor, global and gesture mappings but masks them for old helpers', () => {
    const s = saved().settings;
    s.mouseGestures = enableStashGesture(s.mouseGestures);
    s.hotzones[0].actions[0].action = { kind: STASH_ACTION };
    s.monitorProfiles = [{ monitorId: 'screen', hotzones: structuredClone(s.hotzones) }];
    const ready = settingsForHelper(normalizeSettings(s));
    expect(JSON.stringify(ready).split(STASH_ACTION)).toHaveLength(4);
    expect(compatibleStashSettings(ready, true)).toBe(ready);
    const old = compatibleStashSettings(ready, false);
    expect(JSON.stringify(old)).not.toContain(STASH_ACTION);
    expect(old).not.toHaveProperty('floatingStash');
    expect(circleBinding(ready.mouseGestures)).toBe('active');
  });
});
