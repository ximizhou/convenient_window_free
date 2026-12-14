export interface UndoAction {
  zh: string;
  en: string;
  undo: () => boolean | Promise<boolean>;
  expire?: () => void;
}

export type Notice = Pick<UndoAction, 'zh' | 'en'> & { failed?: boolean; busy?: boolean };
type Listener = (notice: Notice | null) => void;

// One undo slot per application. The owner survives closing a feature drawer.
let owner: { show: Listener; hold: () => (() => void) | undefined } | undefined;
let pending: { action: UndoAction; release?: () => void; timer?: ReturnType<typeof setTimeout>; busy?: boolean } | undefined;

export function listenUndo(show: Listener, hold: () => (() => void) | undefined) {
  dismissUndo();
  const listener = { show, hold };
  owner = listener;
  return () => {
    if (owner !== listener) return;
    dismissUndo();
    owner = undefined;
  };
}

export function dismissUndo() {
  const entry = pending;
  if (!entry) return;
  pending = undefined;
  clearTimeout(entry.timer);
  owner?.show(null);
  if (!entry.busy) {
    try { entry.action.expire?.(); } finally { entry.release?.(); }
  }
}

export function offerUndo(action: UndoAction) {
  if (!owner) { action.expire?.(); return; }
  const release = owner.hold();
  dismissUndo();
  pending = { action, release, timer: setTimeout(dismissUndo, 8000) };
  owner.show(action);
}

export async function performUndo() {
  const entry = pending;
  if (!entry || entry.busy) return;
  entry.busy = true;
  clearTimeout(entry.timer);
  owner?.show({ ...entry.action, busy: true });
  let restored = false;
  try { restored = await entry.action.undo(); } catch { /* report failure below */ }
  finally {
    try { if (!restored) entry.action.expire?.(); } finally { entry.release?.(); }
  }
  if (pending !== entry) return;
  if (restored) dismissUndo();
  else {
    owner?.show({ zh: '无法撤销，已保留当前设置', en: 'Cannot undo. Current settings kept.', failed: true });
    entry.timer = setTimeout(dismissUndo, 4000);
  }
}
