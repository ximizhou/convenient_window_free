import { Script } from 'node:vm';
import { readFile, access } from 'node:fs/promises';
import { join } from 'node:path';
import { root, verifyPayload, metadata } from '../host/assets.js';
const { verifyNative } = await import('../host/native-service.js');
const patch = await readFile(join(root, 'cordis.patch.yml'), 'utf8');
// The patch is the only thing that puts the plugin into the host bundle list, so its
// structure matters as much as its name.
const patchNames = [...patch.matchAll(/^\s+name: (.+?)\s*$/gm)].map(
  (m) => m[1],
);
if (patchNames.length !== 1 || patchNames[0] !== metadata.name)
  throw Error('DSH patch package name must match the published npm name.');
if (
  !/^\s*- insert:\s*$/m.test(patch) ||
  !/^\s*- id: ([a-z0-9-]+)\s*$/m.test(patch)
)
  throw Error('DSH patch must insert exactly one bundle entry.');
await verifyPayload();
const identity = await verifyNative();
const { nativeInputs } = await import('./native-inputs.mjs');
const { createHash } = await import('node:crypto');
if (
  identity.inputs !== (await nativeInputs()) ||
  identity.notices !==
    createHash('sha256')
      .update(await readFile(join(root, 'lib/NATIVE-NOTICES.txt')))
      .digest('hex')
)
  throw Error('Rebuild the DSH native host and notices before packing.');
new Script(await readFile(join(root, 'lib/panel.js'), 'utf8'));
new Script(await readFile(join(root, 'lib/client.js'), 'utf8')); // Syntax only: no evaluation or simulated DSH.
await access(join(root, 'LICENSE'));
for (const f of [
  'LICENSE',
  'README.md',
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
