// Pin the upstream native host that this adapted build ships verbatim.
//
// The Rust toolchain is not part of this repository, so a source-level rebuild of
// cw-dsh-native.exe is not reproducible here. The published upstream binary is
// therefore reused byte for byte and anchored by this pin: its SHA-256, the SHA-256 of the
// HUD it embeds, and the upstream source-level inputs hash it was built from.
import { readFile, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { root } from '../host/assets.js';
import zlib from 'node:zlib';
import { assertHudReuse } from './native-reuse.mjs';

const pin = JSON.parse(
  await readFile(join(root, 'native/upstream-pin.json'), 'utf8'),
);
const exe = await readFile(join(root, 'lib', pin.exe.name));
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
if (sha(exe) !== pin.exe.sha256 || exe.length !== pin.exe.bytes)
  throw Error('The shipped native host is not the pinned upstream build.');
const marker = '/hud.js';
const text = exe.toString('latin1');
const at = text.indexOf(marker);
if (at < 0) throw Error('The shipped native host does not embed a HUD.');
let hud;
try {
  hud = zlib.brotliDecompressSync(exe.subarray(at + marker.length).subarray(0, 400000));
} catch {
  throw Error('The HUD embedded in the shipped native host is unreadable.');
}
if (sha(hud) !== pin.hudJs.sha256 || hud.length !== pin.hudJs.bytes)
  throw Error(`The embedded HUD differs from the pin: sha256=${sha(hud)} bytes=${hud.length}. Review the official release before updating the pin.`);
const target = join(root, 'native/ui/hud.js');
const current = await readFile(target);
assertHudReuse(sha(current), pin);
if (!current.equals(hud)) {
  console.log('Restoring the reviewed upstream embedded HUD bytes after frontend build.');
  await writeFile(target, hud);
}
console.log('Native host matches the pinned upstream build; HUD tree synchronised.');
