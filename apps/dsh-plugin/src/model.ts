export {
  defaultSettings,
  normalizeSettings,
  MAX_SETTINGS_STORAGE_BYTES,
} from '../../desktop/src/settings-store';
export { settingsForHelper } from '../../desktop/src/runtime-settings';
export { translator } from '../../desktop/src/i18n';
export { gestureLabels } from '../../desktop/src/gesture-names';
export { indexLayoutShortcuts, toHostAccelerator } from '../../desktop/src/layout-hotkey-utils';
export {
  filterLayoutWindows,
  normalizeLayoutExclusions,
} from '../../desktop/src/window-layout-exclusions';
export { project, mergePortable, validatePreferences, normalizeSyncSettings, canonical } from '../../../shared/config-sync';
export { pushConfigHistory, validateConfigBackup, validateConfigHistory } from '../../../shared/config-safety';
