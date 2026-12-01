// One canonical list of the protocol error codes. The HTTP layer, the native bridge and
// the client resolve their codes from here, so a new code cannot silently degrade into a
// generic "host-failed" on one side while another side still knows it.
export const KNOWN_CODES =
  /^(stale|local-only|invalid-(?:command|settings)|cancelled|entry-changed|pick-again|invalid-state|missing-(?:dsh|profile)|native-(?:busy|disconnected|failed)|ordinary-host-required|admin[A-Z]\w+|settings-unreadable|helper-(?:in-use|disconnected|start-failed|timeout)|apply-busy|stream-expired|stream-busy|owner-unavailable|incompatible-helper|payload-invalid|unsupported-platform|apply-failed|stop-failed|power-off|startup-unavailable|unloaded)$/;
export function isKnownCode(code) {
  return typeof code === 'string' && KNOWN_CODES.test(code);
}
export function statusForCode(code) {
  if (code === 'stale' || code === 'helper-in-use') return 409;
  if (code.startsWith('invalid-')) return 400;
  return 503;
}
// Codes the native host is allowed to report back through the JSON-lines bridge.
const NATIVE_CODES =
  /^(?:admin[A-Z]\w+|invalid-state|entry-changed|pick-again|cancelled|missing-dsh|missing-profile|native-busy|invalid-command)$/;
export function nativeErrorCode(raw) {
  if (typeof raw !== 'string') return 'native-failed';
  if (NATIVE_CODES.test(raw)) return raw;
  return /HELPER_INSTANCE_CONFLICT|实例占用/.test(raw)
    ? 'helper-in-use'
    : 'native-failed';
}
