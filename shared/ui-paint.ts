/** Let a visible document paint pending UI before invoking synchronous host work. */
export function afterUiPaint(): Promise<void> {
  return new Promise(resolve => {
    let frame = 0;
    let settled = false;
    const finish = () => {
      if (settled) return;
      settled = true;
      clearTimeout(fallback);
      if (frame) cancelAnimationFrame(frame);
      resolve();
    };
    // Hidden webviews can suspend animation frames. Do not stall their lifecycle.
    const fallback = setTimeout(finish, document.visibilityState === "hidden" ? 0 : 100);
    if (document.visibilityState !== "hidden") {
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(finish);
      });
    }
  });
}
