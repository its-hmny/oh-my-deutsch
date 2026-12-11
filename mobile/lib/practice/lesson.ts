/**
 * Checking rules for lesson exercises, and the state of one run through them: which items are in
 * it, what was answered, and the score. A port of the desktop's `practice/lesson.rs`; the screens
 * that render a run live in `components/lessons/`.
 *
 * Every item gets one checked attempt, and only that attempt counts. A wrong answer shows the
 * right one straight away, as in the drills; typed answers judged wrong can be overridden with
 * "I was right". A pair in a `Zuordnen` group counts as correct when it was matched without a
 * wrong guess.
 *
 * A `Run` is mutable, as on the desktop: a screen keeps one and re-renders after each change.
 */
import type { ExerciseGroup, Item, Lesson } from '@content/types';

// TEMPORARY until mobile/lib/practice/check.ts lands: the verdict and the sentence check are
// passed in. Then `checkTyped` calls `checkSentence` itself.
export type Verdict = 'correct' | 'wrong';
export type CheckSentence = (answer: string, accepted: readonly string[]) => Verdict;

/** The number of `___` gaps in a typed item's prompt. */
export function gapCount(item: Item): number {
  return item.type === 'typed' ? item.prompt.split('___').length - 1 : 0;
}

/** What happened to one item so far. */
export type Answer =
  | { type: 'open' }
  | { type: 'typed'; verdict: Verdict; overridden: boolean }
  /** An option of a choice item, or `0` = richtig / `1` = falsch for a trueFalse item. */
  | { type: 'picked'; option: number }
  /** A pair was matched; `missed` if a wrong guess came first. */
  | { type: 'matched'; missed: boolean };

export type RunItem = { item: Item; answer: Answer };

export function isAnswered(item: RunItem): boolean {
  return item.answer.type !== 'open';
}

export function isCorrect({ item, answer }: RunItem): boolean {
  switch (answer.type) {
    case 'open':
      return false;
    case 'typed':
      return answer.verdict === 'correct' || answer.overridden;
    case 'picked':
      if (item.type === 'choice') return answer.option === item.correct;
      if (item.type === 'trueFalse') return (answer.option === 0) === item.answer;
      return false;
    case 'matched':
      return !answer.missed;
  }
}

/** The tap-left-then-right board of a `Zuordnen` group. */
export type Matching = {
  /** Item indices in the order the right-hand sides are shown. */
  rightOrder: number[];
  /** The left item waiting for its match. */
  selected: number | null;
  /** The last wrong guess as `[left, right]` item indices, shown until the next tap. */
  wrong: [number, number] | null;
  missed: boolean[];
};

export type RunGroup = {
  group: ExerciseGroup;
  items: RunItem[];
  matching: Matching | null;
};

export function isComplete(group: RunGroup): boolean {
  return group.items.every(isAnswered);
}

export function groupCorrect(group: RunGroup): number {
  return group.items.filter(isCorrect).length;
}

/** Fisher–Yates, in place. */
function shuffle<T>(values: T[]): T[] {
  for (let i = values.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [values[i], values[j]] = [values[j]!, values[i]!];
  }
  return values;
}

export class Run {
  /** `false` for a practice round of missed items, which isn't recorded. */
  readonly scored: boolean;
  readonly groups: RunGroup[];
  current = 0;

  constructor(scored: boolean, groups: [ExerciseGroup, Item[]][]) {
    this.scored = scored;
    this.groups = groups.map(([group, items]) => ({
      group,
      items: items.map((item) => ({ item, answer: { type: 'open' } })),
      matching:
        group.kind === 'zuordnen'
          ? {
              rightOrder: shuffle(items.map((_, index) => index)),
              selected: null,
              wrong: null,
              missed: items.map(() => false),
            }
          : null,
    }));
  }

  /** A scored run through every exercise of the lesson. */
  static full(lesson: Lesson): Run {
    return new Run(
      true,
      lesson.exercises.map((group) => [group, group.items]),
    );
  }

  /**
   * A practice round of the items missed in this run. A `Zuordnen` group with a miss comes back
   * whole, since matching needs the other pairs.
   */
  missed(): Run {
    const groups: [ExerciseGroup, Item[]][] = [];
    for (const runGroup of this.groups) {
      let items: Item[];
      if (runGroup.matching) {
        if (groupCorrect(runGroup) === runGroup.items.length) continue;
        items = runGroup.items.map(({ item }) => item);
      } else {
        items = runGroup.items.filter((item) => !isCorrect(item)).map(({ item }) => item);
      }
      if (items.length > 0) groups.push([runGroup.group, items]);
    }
    return new Run(false, groups);
  }

  group(): RunGroup {
    return this.groups[this.current]!;
  }

  isLastGroup(): boolean {
    return this.current + 1 === this.groups.length;
  }

  total(): number {
    return this.groups.reduce((sum, group) => sum + group.items.length, 0);
  }

  correct(): number {
    return this.groups.reduce((sum, group) => sum + groupCorrect(group), 0);
  }

  /**
   * Checks `text` as the answer of typed item `i` of group `g`; returns whether it was checked.
   *
   * Answers must match exactly, ignoring case, punctuation, and ae/oe/ue/ss for umlauts and ß.
   * Blank answers and items that were already answered aren't checked.
   */
  checkTyped(g: number, i: number, text: string, checkSentence: CheckSentence): boolean {
    const runItem = this.groups[g]!.items[i]!;
    if (runItem.answer.type !== 'open' || runItem.item.type !== 'typed') return false;
    if (text.trim() === '') return false;
    const verdict = checkSentence(text, runItem.item.accepted);
    runItem.answer = { type: 'typed', verdict, overridden: false };
    return true;
  }

  pick(g: number, i: number, option: number) {
    const runItem = this.groups[g]!.items[i]!;
    if (!isAnswered(runItem)) runItem.answer = { type: 'picked', option };
  }

  overrideCorrect(g: number, i: number) {
    const runItem = this.groups[g]!.items[i]!;
    if (runItem.answer.type === 'typed') runItem.answer = { ...runItem.answer, overridden: true };
  }

  selectLeft(g: number, i: number) {
    const matching = this.groups[g]!.matching;
    if (!matching) return;
    matching.wrong = null;
    matching.selected = matching.selected === i ? null : i;
  }

  /** Matches the selected left item with the right-hand side of item `right`. */
  selectRight(g: number, right: number) {
    const group = this.groups[g]!;
    const matching = group.matching;
    if (!matching || matching.selected === null) return;
    const left = matching.selected;
    matching.selected = null;
    if (sameRight(group.items[left]!.item, group.items[right]!.item)) {
      matching.wrong = null;
      group.items[left]!.answer = { type: 'matched', missed: matching.missed[left]! };
      // Two pairs with the same right-hand side are interchangeable.
      const slot = matching.rightOrder.indexOf(left);
      const other = matching.rightOrder.indexOf(right);
      if (left !== right && slot >= 0 && other >= 0) {
        matching.rightOrder[slot] = right;
        matching.rightOrder[other] = left;
      }
    } else {
      matching.missed[left] = true;
      matching.wrong = [left, right];
    }
  }
}

function sameRight(a: Item, b: Item): boolean {
  return a.type === 'pair' && b.type === 'pair' && a.right === b.right;
}
