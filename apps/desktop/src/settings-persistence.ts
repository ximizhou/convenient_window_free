export interface SettingsCommitResult {
  revision: number;
  latest: boolean;
  ok: boolean;
  error?: unknown;
}

export class SettingsPersistence<T> {
  private revision = 0;

  constructor(private readonly write: (value: T) => Promise<void>) {}

  invalidate(): void { this.revision++; }

  async commit(value: T): Promise<SettingsCommitResult> {
    const revision = ++this.revision;
    try {
      await this.write(value);
      return { revision, latest: revision === this.revision, ok: true };
    } catch (error) {
      return { revision, latest: revision === this.revision, ok: false, error };
    }
  }
}

export class SettingsApplyController<T> {
  private readonly persistence: SettingsPersistence<T>;
  private applyTimer: ReturnType<typeof setTimeout> | null = null;
  private disposed = false;

  constructor(
    write: (value: T) => Promise<void>,
    private readonly apply: (value: T) => boolean,
    private readonly applyDelayMs: number
  ) {
    this.persistence = new SettingsPersistence(write);
  }

  commit(value: T): Promise<SettingsCommitResult> {
    this.cancelScheduledApply();
    return this.persistence.commit(value);
  }

  async schedule(value: T, onApplied: (sent: boolean) => void): Promise<SettingsCommitResult> {
    this.cancelScheduledApply();
    const result = await this.persistence.commit(value);
    if (this.disposed) return { ...result, latest: false };
    if (!result.ok || !result.latest) return result;
    this.applyTimer = setTimeout(() => {
      this.applyTimer = null;
      if (this.disposed) return;
      const sent = this.apply(value);
      if (!this.disposed) onApplied(sent);
    }, this.applyDelayMs);
    return result;
  }

  async applyNow(value: T): Promise<SettingsCommitResult & { sent?: boolean }> {
    this.cancelScheduledApply();
    const result = await this.persistence.commit(value);
    if (this.disposed) return { ...result, latest: false };
    if (!result.ok || !result.latest) return result;
    return { ...result, sent: this.apply(value) };
  }

  invalidate(): void {
    this.cancelScheduledApply();
    this.persistence.invalidate();
  }

  dispose(): void {
    this.disposed = true;
    this.cancelScheduledApply();
  }

  private cancelScheduledApply(): void {
    if (this.applyTimer !== null) clearTimeout(this.applyTimer);
    this.applyTimer = null;
  }
}
