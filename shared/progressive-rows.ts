// Put the first screens in the DOM immediately and mount the remaining keyed
// rows in bounded batches. No scroll handler, recycling or size polling.
export const initialRows = 24;

export function progressiveRows(show: (limit: number) => void) {
  return (list: HTMLElement, count: number) => {
    const pane = list.closest<HTMLElement>('.drawer-body');
    let limit = initialRows;
    let frame = 0;
    let end = false;

    // An early End refers to the whole result set, not the current batch.
    // Only a still-current request may move the scroll position after mount.
    function cancelEnd() { end = false; }
    function keydown(event: KeyboardEvent) {
      end = event.key === 'End' && !event.defaultPrevented && !event.altKey && !event.shiftKey &&
        event.target instanceof Element && !event.target.closest('input, textarea, select, [contenteditable]');
      if (end) event.preventDefault();
    }
    function stop() {
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      end = false;
      pane?.removeEventListener('keydown', keydown);
      pane?.removeEventListener('wheel', cancelEnd);
      pane?.removeEventListener('pointerdown', cancelEnd);
    }
    function more() {
      frame = 0;
      if (!list.isConnected) return stop();
      // An outro can be reversed. Pause while inert instead of mounting rows
      // behind the departing pane or permanently truncating a reopened list.
      if (list.closest('[inert]')) {
        end = false;
        frame = requestAnimationFrame(more);
        return;
      }
      limit = Math.min(count, limit + initialRows);
      show(limit);
      if (limit < count) frame = requestAnimationFrame(more);
      else queueMicrotask(() => {
        if (frame) return;
        if (end && pane && list.isConnected && !list.closest('[inert]')) pane.scrollTop = pane.scrollHeight;
        stop();
      });
    }
    function schedule(next: number) {
      stop();
      count = next;
      limit = Math.max(initialRows, Math.min(limit, count));
      show(limit);
      if (limit >= count) return;
      pane?.addEventListener('keydown', keydown);
      pane?.addEventListener('wheel', cancelEnd, { passive: true });
      pane?.addEventListener('pointerdown', cancelEnd);
      frame = requestAnimationFrame(more);
    }
    schedule(count);
    return { update: schedule, destroy: stop };
  };
}
