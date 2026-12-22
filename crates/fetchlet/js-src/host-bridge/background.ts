// Background work registered with fetchlet.waitUntil. The invocation stays
// open, with its timers and host scope, until every task settles; Rust
// bounds that with Limits::background_timeout. A rejection does not change the
// response; Rust reports it to the pool's invocation observer.

import { describeFailure } from "./failure.ts";
import { dispatch } from "./host.ts";

const backgroundTasks = new Set<Promise<void>>();

// Stands for a rejection that cannot be described, or whose description is
// over the message budget. Rust counts a task as open until it settles.
const UNDESCRIBED =
  '!{"kind":"exception","message":"a background task rejected with a reason that cannot be reported"}';

export function waitUntil(promise: unknown): void {
  // Throws outside an invocation or over Limits::background_tasks.
  dispatch("background.register", null);
  const task = Promise.resolve(promise)
    .then(
      () => settle(() => null),
      (reason: unknown) => settle(() => describeFailure(reason)),
    )
    .then(() => {
      backgroundTasks.delete(task);
    });
  backgroundTasks.add(task);
}

/** Tell Rust that a task ended, with the failure of a rejected one. */
function settle(failure: () => string | null): void {
  try {
    dispatch("background.settle", failure());
  } catch {
    try {
      dispatch("background.settle", UNDESCRIBED);
    } catch {
      // The invocation ended; nothing waits for this task any more.
    }
  }
}

export const backgroundRegistry = Object.freeze<BackgroundRegistry>({
  pending() {
    return backgroundTasks.size;
  },
  // Resolve once every task, including ones registered meanwhile, settled.
  async settle() {
    while (backgroundTasks.size > 0) {
      await Promise.all(Array.from(backgroundTasks));
    }
  },
  // Forget tasks of an invocation that ended without settling them.
  clear() {
    backgroundTasks.clear();
  },
});
