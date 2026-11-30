import { Script } from 'node:vm';
import { readFile, access } from 'node:fs/promises';
import { join } from 'node:path';
import { root, verifyPayload, metadata } from '../host/assets.js';
import { assertNativeReuse, assertNativeNotices } from './native-reuse.mjs';
const { verifyNative } = await import('../host/native-service.js');
const patch = await readFile(join(root, 'cordis.patch.yml'), 'utf8');
// The patch is the only thing that puts the plugin into the host bundle list, so its
// structure matters as much as its name.
const patchNames = [...patch.matchAll(/^\s+name: (.+?)\s*$/gm)].map((m) => m[1]);
if (patchNames.length !== 1 || patchNames[0] !== metadata.name)
  throw Error('DSH patch package name must match the published npm name.');
if (!/^\s*- insert:\s*$/m.test(patch) || !/^\s*- id: ([a-z0-9-]+)\s*$/m.test(patch))
  throw Error('DSH patch must insert exactly one bundle entry.');
await verifyPayload();
const identity = await verifyNative();
const { nativeInputs } = await import('./native-inputs.mjs');
const { createHash } = await import('node:crypto');
const pin = JSON.parse(
  await readFile(join(root, 'native/upstream-pin.json'), 'utf8'),
);
// The upstream binary is reused verbatim. Its original inputs hash has not been
// reproduced from this checkout. Check both the release identity and an explicitly
// reviewed local source fingerprint after restoring its embedded HUD bytes.
if (identity.sha256 !== pin.exe.sha256 || identity.bytes !== pin.exe.bytes)
  throw Error('The shipped native host is not the pinned upstream build.');
const hud = await readFile(join(root, 'native/ui/hud.js'));
if (createHash('sha256').update(hud).digest('hex') !== pin.hudJs.sha256)
  throw Error('The HUD tree does not match the HUD embedded in the shipped native host.');
assertNativeNotices(
  createHash('sha256')
    .update(await readFile(join(root, 'lib/NATIVE-NOTICES.txt')))
    .digest('hex'),
  identity.notices,
  pin,
);
const currentInputs = await nativeInputs();
assertNativeReuse(currentInputs, identity.inputs, pin);
console.log('Native host reused verbatim from ' + pin.upstream.release + '; reviewed source snapshot verified.');
new Script(await readFile(join(root, 'lib/panel.js'), 'utf8'));
new Script(await readFile(join(root, 'lib/client.js'), 'utf8')); // Syntax only: no evaluation or simulated DSH.
await access(join(root, 'LICENSE'));
// Every file the published package ships has to exist here: a missing module
// would only fail later, when the host loads the bundle.
for (const f of [
  'LICENSE',
  'README.md',
  'ADAPTATION.md',
  'CHANGELOG.md',
  'AUDIT-REPORT.md',
  'cordis.patch.yml',
  'runtime-assets.json',
  'package.json',
  'host/assets.js',
  'host/errors.js',
  'host/helper.js',
  'host/index.js',
  'host/native-service.js',
  'host/panel-controller.js',
  'host/settings.js',
  'lib/NATIVE-NOTICES.txt',
  'lib/THIRD-PARTY.txt',
  'lib/app-icon.png',
  'lib/client.js',
  'lib/cw-dsh-native.exe',
  'lib/defaults.json',
  'lib/model.mjs',
  'lib/native-identity.json',
  'lib/panel.css',
  'lib/panel.html',
  'lib/panel.js',
  'payload/HELPER-LICENSE.txt',
  'payload/libunwind.dll',
  'payload/magic-corners-helper.exe',
  'payload/std-1439d7de5ba07eaa.dll',
])
  await access(join(root, f));
if (
  metadata.dependencies ||
  metadata.optionalDependencies ||
  ['install', 'preinstall', 'postinstall', 'prepare'].some(
    (k) => k in metadata.scripts,
  )
)
  throw Error('Install must not require extra dependencies or scripts.');
if (
  !String(await readFile(join(root, 'lib/client.js'))).includes(
    'sidebar.panellist',
  )
)
  throw Error('DSH sidebar entry missing');
console.log(
  'Package: bundled payload verified; no install dependencies or hooks.',
);
