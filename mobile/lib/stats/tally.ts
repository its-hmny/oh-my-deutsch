// Answers and how many were right, and the labelled tallies accuracy charts draw, as the
// desktop's desktop/src/stats/mod.rs has them.
//
// Accuracy counts first tries only: an in-session retry of a missed item says little about what
// the learner knows.

/** Categories with fewer first-try answers than this are shown as "too few answers". */
export const MIN_ANSWERS = 5;

/** Answers and how many were right. */
export type Tally = { answers: number; correct: number };

export function tally(answers = 0, correct = 0): Tally {
  return { answers, correct };
}

export function add(tally: Tally, correct: boolean) {
  tally.answers += 1;
  tally.correct += correct ? 1 : 0;
}

export function addMany(tally: Tally, correct: number, total: number) {
  tally.answers += total;
  tally.correct += correct;
}

/**
 * Share right, 0–100, or `null` without answers. Worked out in single precision, as the
 * desktop's `f32` does, so ties sort and round the same way in both apps.
 */
export function percent({ answers, correct }: Tally): number | null {
  return answers > 0 ? Math.fround(Math.fround(100 * correct) / answers) : null;
}

/** Enough answers for the percentage to mean something. */
export function isReliable(tally: Tally): boolean {
  return tally.answers >= MIN_ANSWERS;
}

/** `"87%"`, or `"–"` without answers. Halves round to even, as the desktop's `{:.0}`. */
export function formatPercent(tally: Tally): string {
  const value = percent(tally);
  return value === null ? '–' : `${roundHalfEven(value)}%`;
}

/** `value` to a whole number, halves to the even neighbour, as Rust's `{:.0}` formats it. */
export function roundHalfEven(value: number): number {
  const floor = Math.floor(value);
  const rest = value - floor;
  if (rest !== 0.5) return Math.round(value);
  return floor % 2 === 0 ? floor : floor + 1;
}

/** A labelled {@link Tally}, one bar of an accuracy chart. */
export type Category = { label: string; tally: Tally };

export function category(label: string): Category {
  return { label, tally: tally() };
}

/** Orders strings by code point, as Rust compares `String`s (not by locale). */
export function byCodePoint(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

/** Compares percentages with `null` first, as Rust orders `Option<f32>`. */
export function comparePercent(a: number | null, b: number | null): number {
  if (a === null || b === null) return a === b ? 0 : a === null ? -1 : 1;
  return a - b;
}

/** Weakest reliable categories first; those with too few answers keep their order at the end. */
export function weakestFirst(categories: Category[]) {
  categories.sort((a, b) => {
    const [reliableA, reliableB] = [isReliable(a.tally), isReliable(b.tally)];
    if (reliableA && reliableB) return comparePercent(percent(a.tally), percent(b.tally));
    if (reliableA !== reliableB) return reliableA ? -1 : 1;
    return 0;
  });
}
