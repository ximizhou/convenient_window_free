import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, rm, readFile, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { PanelController } from '../host/panel-controller.js';
import { defaultSettings } from '../lib/model.mjs';

test('DSH acknowledges profile-local backup history, rotates three large entries, and fails closed', async t => {
  const root = await mkdtemp(join(process.env.CW_TEST_TMP || tmpdir(), 'cw-backups-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const dir = join(root, 'profile1');
  const ctl = new PanelController(dir);
  const { session } = await ctl.request(null);
  const path = join(dir, 'config-safety-history.json');
  const push = (at, settings = defaultSettings) => ctl.request({
    session, action: 'config-backup-push', backup: { at, operation: 'import', settings },
  });
  assert.deepEqual(await ctl.request({ session, action: 'config-backup-list' }), []);
  // Exceeds the 1 MiB request limit when grouped, but each snapshot fits.
  const large = { ...defaultSettings, pausedApps: ['测'.repeat(270_000)] };
  for (let at = 1; at <= 4; at++) assert.deepEqual(await push(at, large), { ok: true });
  assert.deepEqual(JSON.parse(await readFile(path, 'utf8')).map(item => item.at), [4, 3, 2]);
  assert.equal((await ctl.request(null)).rev, 0);

  const reopened = new PanelController(dir);
  const isolated = new PanelController(join(root, 'profile2'));
  const list = async host => host.request({ session: (await host.request(null)).session, action: 'config-backup-list' });
  assert.deepEqual((await list(reopened)).map(item => item.at), [4, 3, 2]);
  assert.deepEqual(await list(isolated), []);
  await assert.rejects(push(5, { ...defaultSettings, password: 'private' }));
  assert.deepEqual((await list(reopened)).map(item => item.at), [4, 3, 2]);

  await writeFile(path, 'broken', 'utf8');
  await assert.rejects(push(5));
  assert.equal(await readFile(path, 'utf8'), 'broken');
});
