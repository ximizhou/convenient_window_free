export type SaveState = 'idle' | 'saving' | 'saved' | 'waiting' | 'applied' | 'error' | 'rejected';

// The helper's last revision can still be the previous save while the next
// write is pending or debounced. Only arm acknowledgements after sendConfig.
export class SaveFeedback {
  private timer?: ReturnType<typeof setTimeout>;
  private armed = false;
  constructor(private readonly render: (state: SaveState) => void) {}

  private show(state: SaveState) {
    clearTimeout(this.timer);
    this.render(state);
  }
  begin() { this.armed = false; this.show('saving'); }
  saved() { this.armed = false; this.show('saved'); }
  // A failed transaction did not replace the editor model. Only a normal edit
  // can be retried by persisting the current draft.
  failed(retryable = true) { this.armed = false; this.show(retryable ? 'error' : 'rejected'); }
  sent(connected: boolean) {
    this.armed = true;
    this.show(connected ? 'saved' : 'waiting');
    if (connected) this.timer = setTimeout(() => this.show('waiting'), 1800);
  }
  applied(latest: boolean) {
    if (!latest || !this.armed) return false;
    this.armed = false;
    this.show('applied');
    this.timer = setTimeout(() => this.show('idle'), 1500);
    return true;
  }
  dispose() { this.armed = false; clearTimeout(this.timer); }
}
