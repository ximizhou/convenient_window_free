import { afterEach, describe, expect, it, vi } from 'vitest';
import { SaveFeedback } from '../../../shared/save-feedback';
import { dismissUndo, listenUndo, offerUndo, performUndo } from '../../../shared/undo';
import { SettingsApplyController } from './settings-persistence';

afterEach(() => { dismissUndo(); vi.useRealTimers(); });

describe('durable settings feedback', () => {
  it('rejects old acknowledgements while writing, debouncing and after errors', () => {
    vi.useFakeTimers();
    const render = vi.fn();
    const status = new SaveFeedback(render);
    status.sent(true);
    status.begin();
    expect(status.applied(true)).toBe(false);
    status.saved();
    expect(status.applied(true)).toBe(false);
    status.sent(false);
    expect(status.applied(false)).toBe(false);
    expect(render).toHaveBeenLastCalledWith('waiting');
    expect(status.applied(true)).toBe(true);
    expect(render).toHaveBeenLastCalledWith('applied');
    vi.advanceTimersByTime(1500);
    expect(render).toHaveBeenLastCalledWith('idle');
    status.sent(true);
    vi.advanceTimersByTime(1800);
    expect(render).toHaveBeenLastCalledWith('waiting');
    status.failed();
    expect(status.applied(true)).toBe(false);
    vi.runAllTimers();
    expect(render).toHaveBeenLastCalledWith('error');
    status.begin();
    status.failed(false);
    expect(status.applied(true)).toBe(false);
    expect(render).toHaveBeenLastCalledWith('rejected');
  });
  it('does not apply an earlier queued edit after a restored snapshot', async () => {
    vi.useFakeTimers();
    const apply = vi.fn(() => true);
    const controller = new SettingsApplyController<number>(async () => {}, apply, 200);
    await controller.schedule(1, vi.fn());
    controller.invalidate();
    vi.runAllTimers();
    expect(apply).not.toHaveBeenCalled();
  });
  it('holds sync without gaps on replacement, through async undo and until timeout', async () => {
    vi.useFakeTimers();
    const held: number[] = [];
    let count = 0;
    const stop = listenUndo(vi.fn(), () => {
      held.push(++count);
      return () => { held.push(--count); };
    });
    const first = { zh: '删除', en: 'Deleted', undo: vi.fn(() => true), expire: vi.fn() };
    offerUndo(first);
    let finish!: (result: boolean) => void;
    const undo = vi.fn(() => new Promise<boolean>(resolve => { finish = resolve; }));
    offerUndo({ ...first, undo });
    expect(held).toEqual([1, 2, 1]);
    expect(first.expire).toHaveBeenCalledTimes(1);
    const pending = performUndo();
    await performUndo();
    vi.advanceTimersByTime(9000);
    expect(count).toBe(1);
    finish(true);
    await pending;
    expect(undo).toHaveBeenCalledTimes(1);
    expect(count).toBe(0);
    offerUndo(first);
    vi.advanceTimersByTime(7999);
    expect(count).toBe(1);
    vi.advanceTimersByTime(1);
    expect(count).toBe(0);
    expect(first.expire).toHaveBeenCalledTimes(2);
    stop();
  });
});
