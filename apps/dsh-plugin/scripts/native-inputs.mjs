import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { metadata, root } from '../host/assets.js';
// A stale sidecar (especially its embedded HUD) must not pass a fresh frontend-only pack.
export async function nativeInputs() {
  const files = [
    'native/ui/hud.html',
    'native/ui/hud.js',
    'native/Cargo.toml',
    'native/Cargo.lock',
    'native/build.rs',
    'native/src/main.rs',
    'native/src/work_queue.rs',
    'native/rust-toolchain.toml',
    'native/tauri.conf.json',
    'native/capabilities/adjustment-hud.json',
    '../../shared/windows_process.rs',
    '../../shared/config_sync_bridge.rs',
    ...[
      'supervisor',
      'windows_elevation',
      'windows_lifecycle',
      'command_broker',
      'windows_autostart',
      'startup_manager',
      'adjustment_hud',
    ].map((name) => '../desktop/src-tauri/src/' + name + '.rs'),
  ];
  const hash = createHash('sha256').update('package-name\0' + metadata.name + '\0');
  for (const name of files) {
    const bytes = await readFile(join(root, name));
    hash.update(name + '\0' + bytes.length + '\0').update(bytes);
  }
  return hash.digest('hex');
}
