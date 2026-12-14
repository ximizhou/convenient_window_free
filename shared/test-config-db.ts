// The happy-dom app tests have no IndexedDB. Expose just the asynchronous
// transaction used for the first import and verify that it actually wrote.
export function installBackupDatabase() {
  let history: unknown[] | undefined;
  Object.defineProperty(globalThis, 'indexedDB', { configurable: true, value: {
    open() {
      const request = { result: { close() {}, transaction } } as { result: object; onsuccess: () => void };
      queueMicrotask(() => request.onsuccess());
      return request;
    }
  } });
  function transaction() {
    let aborted = false;
    let pending: unknown[] | undefined;
    const tx = {
      abort() { aborted = true; },
      objectStore() {
        return {
          get() {
            const read = { result: history } as { result?: unknown[]; onsuccess: () => void };
            queueMicrotask(() => {
              read.onsuccess();
              if (aborted) return tx.onabort();
              if (pending) history = pending;
              tx.oncomplete();
            });
            return read;
          },
          put(next: unknown[]) { pending = structuredClone(next); }
        };
      }
    } as { abort: () => void; objectStore: () => object; oncomplete: () => void; onabort: () => void };
    return tx;
  }
  return () => history ?? [];
}
