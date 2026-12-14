import assert from 'node:assert/strict';
import test from 'node:test';
import { afterNavigation } from '../scripts/wait-for-shell.mjs';

test('allow a renderer swap, but preserve the first successful state', async () => {
  const waits = [];
  let calls = 0;
  const result = await afterNavigation(() => {
    if (++calls === 1) throw Error('page.evaluate: TypeError: Failed to fetch');
    if (calls === 2) throw Error('Execution context was destroyed');
    return { running: false };
  }, ms => waits.push(ms));
  assert.deepEqual(waits, [200, 400]);
  assert.equal(result.running, false);
  assert.equal(calls, 3);
});

test('permanent failures surface, and transient retries are bounded', async () => {
  for (const [message, attempts] of [['Panel status HTTP 500', 1], ['Invalid JSON', 1], ['Failed to fetch', 6]]) {
    let calls = 0;
    const error = Error(message);
    await assert.rejects(afterNavigation(() => { calls++; throw error; }, () => {}), error);
    assert.equal(calls, attempts);
  }
});
