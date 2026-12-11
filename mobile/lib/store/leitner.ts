// The Leitner scheme, as the desktop's store has it (desktop/src/store/mod.rs). Both apps run
// the cases in helpers/parity/leitner.json.

/** The top box: an item in it is mastered. */
export const MAX_BOX = 5;

const DAY = 24 * 60 * 60;

/** Review interval in seconds for each box (index 0 = box 1). */
export const INTERVALS: readonly number[] = [0, DAY, 3 * DAY, 7 * DAY, 21 * DAY];

/**
 * The Leitner box after an answer: up one when correct (new items start in box 1, so a first
 * right answer goes to box 2), else back to 1. `current` is `null` for a new item.
 */
export function nextBox(current: number | null, correct: boolean): number {
  return correct ? Math.min((current ?? 1) + 1, MAX_BOX) : 1;
}

/** When an item that just went to `leitnerBox` at `now` (Unix seconds) is due again. */
export function dueAt(leitnerBox: number, now: number): number {
  return now + INTERVALS[leitnerBox - 1]!;
}
