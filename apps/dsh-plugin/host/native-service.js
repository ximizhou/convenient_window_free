import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { readFile, lstat } from 'node:fs/promises';
import { createHash, randomUUID } from 'node:crypto';
import { join, dirname, basename } from 'node:path';
import { root } from './assets.js';
import { nativeErrorCode } from './errors.js';

const lib = join(root, 'lib');
const file = 'cw-dsh-native.exe';
// Verification hashes a 9.8 MB binary, so remember the last result per file signature.
// A changed size or timestamp forces a fresh verification instead of trusting the cache.
const verified = new Map();
export async function verifyNative(dir = lib) {
  const path = join(dir, file);
  try {
    const info = await lstat(path);
    const key = dir + '\0' + file;
    const cached = verified.get(key);
    if (cached && cached.size === info.size && cached.mtimeMs === info.mtimeMs)
      return cached.identity;
    const identity = JSON.parse(
      await readFile(join(dir, 'native-identity.json'), 'utf8'),
    );
    if (
      identity.name === file &&
      info.isFile() &&
      info.size === identity.bytes &&
      createHash('sha256')
        .update(await readFile(path))
        .digest('hex') === identity.sha256
    ) {
      verified.set(key, { size: info.size, mtimeMs: info.mtimeMs, identity });
      return identity;
    }
  } catch {
    /* Missing or truncated bytes are treated alike. */
  }
  throw Error('payload-invalid');
}
function dshExecutable(path) {
  if (basename(path).toLowerCase() === 'deepseek harness.exe') return path;
  // The backend may use DSH's embedded Node process. Native code checks this sibling before registration.
  for (let dir = dirname(path); dir !== dirname(dir); dir = dirname(dir)) {
    if (basename(dir).toLowerCase() === 'resources')
      return join(dirname(dir), 'DeepSeek Harness.exe');
  }
  return path;
}
export { nativeErrorCode as errorCode };
// The native host is a third-party process: hand it the variables it needs instead of the
// whole environment, so no unrelated credential of this host leaks into it.
const ENV_ALLOWLIST = [
  'SystemRoot',
  'WINDIR',
  'PATH',
  'PATHEXT',
  'TEMP',
  'TMP',
  'USERPROFILE',
  'HOMEDRIVE',
  'HOMEPATH',
  'APPDATA',
  'LOCALAPPDATA',
  'PROGRAMDATA',
  'PROGRAMFILES',
  'PROGRAMFILES(X86)',
  'COMPUTERNAME',
  'USERNAME',
  'NUMBER_OF_PROCESSORS',
  'PROCESSOR_ARCHITECTURE',
  'OS',
  'DSH_HOME',
];
function childEnv(extra) {
  const env = {};
  for (const key of ENV_ALLOWLIST) {
    const value = process.env[key];
    if (typeof value === 'string') env[key] = value;
  }
  return { ...env, ...extra };
}
const INTERACTIVE_OPS = new Set([
  'pick',
  'confirm-commands',
  'set-login',
  'set-login-admin',
  'startup',
  'elevation',
]);
export function nativeDeadline(op, timeoutMs) {
  if (Number.isFinite(timeoutMs) && timeoutMs > 0) return timeoutMs;
  return INTERACTIVE_OPS.has(op) ? 120_000 : 10_000;
}
export class NativeService {
  constructor(dir) {
    this.dir = dir;
    this.lang = 'zh-CN';
    this.closed = false;
  }
  async open() {
    if (this.closed) throw Error('unloaded');
    if (this.session) return this.session;
    await verifyNative();
    if (this.closed) throw Error('unloaded');
    if (this.session) return this.session;
    const env = childEnv({
      CW_DSH_DATA: this.dir,
      CW_DSH_EXECUTABLE: dshExecutable(process.execPath),
      CW_DSH_LANG: this.lang,
    });
    delete env.ELECTRON_RUN_AS_NODE;
    const child = spawn(join(lib, file), ['--dsh-host'], {
      cwd: root,
      windowsHide: true,
      stdio: ['pipe', 'pipe', 'ignore'],
      env,
    });
    const session = { child, pending: new Map() };
    this.session = session;
    session.done = new Promise((resolve) => {
      let finished = false;
      const finish = () => {
        if (finished) return;
        finished = true;
        session.reader?.close();
        for (const p of session.pending.values()) {
          p.clear();
          p.reject(
            Error(
              child.exitCode === 78
                ? 'ordinary-host-required'
                : 'native-disconnected',
            ),
          );
        }
        session.pending.clear();
        if (this.session === session) {
          this.session = null;
          this.onExit?.(child.exitCode);
        }
        resolve();
      };
      session.finish = finish;
      child.once('close', finish);
      child.on('error', () => {}); // A spawn error also closes all three streams.
    });
    child.stdin.on('error', () => {});
    session.reader = createInterface({
      input: child.stdout,
      crlfDelay: Infinity,
    }).on('line', (line) => {
      let m;
      try {
        m = JSON.parse(line);
      } catch {
        return;
      }
      const p = session.pending.get(m.id);
      if (!p) return;
      session.pending.delete(m.id);
      p.clear();
      if (m.ok) p.resolve(m.data);
      else p.reject(Error(nativeErrorCode(m.error)));
    });
    return session;
  }
  get child() {
    return this.session?.child;
  }
  async call(op, data = null, timeoutMs) {
    return this.send(await this.open(), op, data, timeoutMs);
  }
  // A native operation that opens a modal dialog waits for the operator, so it gets a
  // generous deadline; every other operation must answer promptly. Without a deadline a
  // dialog that never reaches the screen would keep the whole request queue busy.
  send(session, op, data = null, timeoutMs) {
    if (this.closed || !session || session !== this.session)
      return Promise.reject(Error('native-disconnected'));
    if (session.pending.size >= 12) return Promise.reject(Error('native-busy'));
    const id = randomUUID();
    timeoutMs = nativeDeadline(op, timeoutMs);
    return new Promise((resolve, reject) => {
      const entry = { resolve, reject, clear: () => {} };
      entry.clear = () => {
        if (entry.timer) clearTimeout(entry.timer);
      };
      session.pending.set(id, entry);
      if (timeoutMs > 0) {
        entry.timer = setTimeout(() => {
          if (!session.pending.delete(id)) return;
          entry.clear();
          reject(Error('native-busy'));
          // Discard the session before a late modal reply can resume queued work.
          session.finish();
          const child = session.child;
          if (child.exitCode === null && child.signalCode === null && !child.killed)
            child.kill();
        }, timeoutMs);
      }
      session.child.stdin.write(
        JSON.stringify({ id, op, data }) + '\n',
        (e) => {
          if (e && session.pending.delete(id)) {
            entry.clear();
            reject(Error('native-disconnected'));
          }
        },
      );
    });
  }
  async close() {
    this.closed = true;
    const s = this.session;
    if (!s) return;
    for (const p of s.pending.values()) {
      p.clear();
      p.reject(Error('unloaded'));
    }
    s.pending.clear();
    s.reader?.close();
    s.child.stdin.end();
    const timer = setTimeout(() => {
      if (
        this.session === s &&
        s.child.exitCode === null &&
        s.child.signalCode === null &&
        !s.child.killed
      )
        s.child.kill();
    }, 6000);
    try {
      await s.done;
    } finally {
      clearTimeout(timer);
    }
  }
}
