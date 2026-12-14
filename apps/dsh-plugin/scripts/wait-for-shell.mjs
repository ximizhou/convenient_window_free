import { setTimeout as delay } from 'node:timers/promises';

// The shell can swap renderers as the panel disappears. Retry only this read,
// never writes, HTTP errors, invalid JSON, or an actual stopped helper.
export async function afterNavigation(read, wait = delay) {
  const delays = [200, 400, 800, 1200, 1600];
  for (let attempt = 0; ; attempt++) {
    try {
      return await read();
    } catch (error) {
      if (attempt >= delays.length || !/Failed to fetch|Execution context was destroyed/.test(error.message))
        throw error;
      await wait(delays[attempt]);
    }
  }
}
