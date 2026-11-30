import test from 'node:test';
import assert from 'node:assert/strict';
import { assertNativeReuse, assertHudReuse } from '../scripts/native-reuse.mjs';
import * as reuse from '../scripts/native-reuse.mjs';
const pin = { nativeInputs: 'upstream', reuseInputs: 'reviewed', hudJs: { sha256: 'embedded' }, generatedHudSha256: 'generated' };
test('native reuse accepts only the reviewed source fingerprint and pinned upstream identity', () => {
  assert.doesNotThrow(() => assertNativeReuse('reviewed', 'upstream', pin));
  assert.throws(() => assertNativeReuse('changed-rust-source', 'upstream', pin), /source.*changed/i);
  assert.throws(() => assertNativeReuse('reviewed', 'other-binary-inputs', pin), /identity/i);
});
test('native notices must match the immutable upstream pin even when identity metadata is edited', () => {
  assert.equal(typeof reuse.assertNativeNotices, 'function');
  const noticesPin = { notices: 'official-notices' };
  assert.doesNotThrow(() => reuse.assertNativeNotices('official-notices', 'official-notices', noticesPin));
  assert.throws(() => reuse.assertNativeNotices('edited-notices', 'edited-notices', noticesPin), /notices.*pin/i);
  assert.throws(() => reuse.assertNativeNotices('official-notices', 'edited-notices', noticesPin), /notices.*pin/i);
  assert.throws(() => reuse.assertNativeNotices('edited-notices', 'official-notices', noticesPin), /notices.*pin/i);
  assert.throws(() => reuse.assertNativeNotices('official-notices', 'official-notices', {}), /notices.*pin/i);
});
test('HUD synchronization refuses changed generated HUD before overwriting it', () => {
  assert.doesNotThrow(() => assertHudReuse('generated', pin));
  assert.doesNotThrow(() => assertHudReuse('embedded', pin));
  assert.throws(() => assertHudReuse('changed-hud', pin), /HUD.*changed/i);
});
