/**
 * Coalesces input frames before normalization and persistence. Discrete actions
 * keep their existing immediate save path and cancel this pending draft first.
 * The callback reads the current draft and owns persistence/error feedback.
 */
export class ContinuousSettingsScheduler {
  private quietTimer: ReturnType<typeof setTimeout> | null = null;
  private limitTimer: ReturnType<typeof setTimeout> | null = null;
  private scheduled = false;
  private disposed = false;

  constructor(
    private readonly save: () => void,
    private readonly delayMs = 260,
    private readonly maxWaitMs = 1000
  ) {}

  get pending(): boolean { return this.scheduled; }

  schedule(): void {
    if (this.disposed) return;
    this.scheduled = true;
    if (this.quietTimer !== null) clearTimeout(this.quietTimer);
    this.quietTimer = setTimeout(() => this.flush(), this.delayMs);
    if (this.limitTimer === null) {
      this.limitTimer = setTimeout(() => this.flush(), this.maxWaitMs);
    }
  }

  /** Pointer release, blur, navigation and snapshot boundaries use this path. */
  flush(): void {
    const pending = this.scheduled;
    this.cancel();
    if (pending) this.save();
  }

  /** A newer immediate snapshot supersedes the entire buffered draft. */
  cancel(): void {
    if (this.quietTimer !== null) clearTimeout(this.quietTimer);
    if (this.limitTimer !== null) clearTimeout(this.limitTimer);
    this.quietTimer = null;
    this.limitTimer = null;
    this.scheduled = false;
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.flush();
  }
}
