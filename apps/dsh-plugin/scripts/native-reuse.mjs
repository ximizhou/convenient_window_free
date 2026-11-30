// An upstream binary may be reused only with the explicitly reviewed input snapshot.
export function assertNativeReuse(currentInputs, identityInputs, pin) {
  if (identityInputs !== pin.nativeInputs) throw Error('Native identity inputs differ from the upstream pin.');
  if (currentInputs !== pin.reuseInputs) throw Error('Native source inputs changed; rebuild or explicitly review a new reuse pin.');
}
export function assertNativeNotices(currentHash, identityHash, pin) {
  if (identityHash !== pin.notices || currentHash !== pin.notices)
    throw Error('Native notices differ from the upstream pin.');
}
export function assertHudReuse(currentHash, pin) {
  if (currentHash !== pin.hudJs.sha256 && currentHash !== pin.generatedHudSha256)
    throw Error('Generated HUD inputs changed; rebuild or explicitly review a new reuse pin.');
}
