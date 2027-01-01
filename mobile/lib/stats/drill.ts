// A drill's tab: summary, Leitner boxes, mastery over time, accuracy by category, trouble items,
// and the drill's own breakdowns. A port of the desktop's desktop/src/stats/drill.rs.

import type { Drill } from '@/lib/practice/drill';
import { MAX_BOX, nextBox, type AttemptRow, type ItemState, type Store } from '@/lib/store';

import {
  ARTICLES,
  caseExpected,
  LEVELS,
  type Level,
  type StatsContent,
  type VerbKind,
} from './content';
import { Period, type Bucket, type Range } from './period';
import {
  add,
  byCodePoint,
  category,
  comparePercent,
  percent,
  tally,
  weakestFirst,
  type Category,
  type Tally,
} from './tally';

/** The trouble-items table shows at most this many rows. */
export const TROUBLE_ROWS = 20;
/** Gender rules, verb families, ablaut patterns and topics get a bar when this many items share them. */
export const MIN_GROUP_ITEMS = 3;
/** Prefixes get a bar when this many verbs share them. */
export const MIN_PREFIX_VERBS = 5;

export type DrillReport = {
  total: number;
  seen: number;
  mastered: number;
  due: number;
  /** First-try accuracy in the period. */
  accuracy: Tally;
  /** Items per Leitner box, box 1 first. */
  boxes: number[];
  /** Mastered items at the end of each bucket of the period. */
  mastery: [Bucket, number][];
  byLevel: Category[];
  trouble: Trouble[];
  detail: Detail;
};

/** An item answered wrong in the period. */
export type Trouble = {
  item: string;
  /** What the right answer is, e.g. `"der"` or `"to give up"`. */
  expected: string;
  /** Wrong answers in the period, retries included. */
  wrong: number;
  accuracy: Tally;
  leitnerBox: number | null;
  lastWrong: string;
};

export type Detail =
  | {
      kind: 'articles';
      /** `confusion[expected][chosen]`, in der, die, das order. */
      confusion: number[][];
      byArticle: Category[];
      /** By gender rule, weakest first; hinted answers left out. */
      byRule: Category[];
    }
  | {
      kind: 'prefix_verbs';
      byPrefix: Category[];
      separable: Tally;
      inseparable: Tally;
      families: Family[];
    }
  | {
      kind: 'vocabulary';
      /** Nouns, verbs, other words. */
      byPart: Category[];
      /** By topic, weakest first. */
      byTopic: Category[];
    }
  | {
      kind: 'lesson_review';
      /** By exercise type, weakest first. */
      byKind: Category[];
      /** By unit, weakest first; units without answers left out. */
      byUnit: Category[];
    }
  | {
      kind: 'cases';
      /** First-try accuracy by the right cell, `grid[case][gender]`; hinted answers left out. */
      grid: Tally[][];
      /** First tries by the right case and the picked case, `confusion[right][picked]`. */
      confusion: number[][];
      /** By trigger group, weakest first. */
      byTrigger: Category[];
      /** Wrong answers, and how many of them were slips: the right word in another cell. */
      slips: Tally;
    }
  | {
      kind: 'irregular_verbs';
      /** Präteritum, Partizip II, auxiliary (when typed). */
      parts: Category[];
      byKind: Category[];
      byAblaut: Category[];
    };

/** Prefix verbs sharing a base verb, e.g. *stehen*: aufstehen, verstehen, … */
export type Family = { base: string; verbs: number; tally: Tally };

/** Items in a drill's content. */
export function itemCount(content: StatsContent, drill: Drill): number {
  switch (drill) {
    case 'articles':
      return content.nouns.size;
    case 'prefix_verbs':
      return content.prefixVerbs.size;
    case 'irregular_verbs':
      return content.irregularVerbs.size;
    case 'vocabulary_en_de':
    case 'vocabulary_de_en':
      return content.vocabulary.size;
    case 'lesson_review':
      return content.review.count;
    case 'cases':
      return content.cases.count;
  }
}

export async function drillReport(
  store: Store,
  content: StatsContent,
  drill: Drill,
  range: Range,
): Promise<DrillReport> {
  const today = await store.today();
  const period = Period.of(range, today, await store.firstDay());
  const history = await store.attempts(drill, null);
  const attempts = history.filter((row) => row.day >= period.from);
  const stats = await store.stats(drill);
  const states = await store.itemStates(drill);

  const boxes: number[] = Array.from({ length: MAX_BOX }, () => 0);
  for (const state of states.values()) {
    boxes[Math.min(Math.max(state.leitnerBox, 1), MAX_BOX) - 1]! += 1;
  }

  const firstTries = attempts.filter((row) => row.firstTry);
  const accuracy = tally();
  for (const row of firstTries) add(accuracy, row.correct);

  const byLevel = LEVELS.map((level) => category(level));
  for (const row of firstTries) {
    const level = levelOf(content, drill, row.item);
    if (level) add(byLevel[LEVELS.indexOf(level)]!.tally, row.correct);
  }

  return {
    total: itemCount(content, drill),
    seen: stats.seen,
    mastered: stats.mastered,
    due: stats.due,
    accuracy,
    boxes,
    mastery: mastery(history, period),
    byLevel,
    trouble: trouble(content, drill, attempts, states),
    detail: detail(content, drill, attempts),
  };
}

function detail(content: StatsContent, drill: Drill, attempts: AttemptRow[]): Detail {
  switch (drill) {
    case 'articles':
      return articles(content, attempts);
    case 'prefix_verbs':
      return prefixVerbs(content, attempts);
    case 'irregular_verbs':
      return irregularVerbs(content, attempts);
    case 'vocabulary_en_de':
    case 'vocabulary_de_en':
      return vocabulary(content, attempts);
    case 'lesson_review':
      return lessonReview(content, attempts);
    case 'cases':
      return cases(content, attempts);
  }
}

/**
 * Mastered items at the end of each bucket, by replaying every attempt through the Leitner rules
 * from the start.
 */
export function mastery(history: readonly AttemptRow[], period: Period): [Bucket, number][] {
  const buckets = period.buckets();
  const atEnd: (number | null)[] = buckets.map(() => null);
  const boxes = new Map<string, number>();
  let mastered = 0;
  let before = 0;
  for (const row of history) {
    const current = boxes.get(row.item) ?? null;
    const next = nextBox(current, row.correct);
    if (next === MAX_BOX) mastered += 1;
    if (current === MAX_BOX) mastered -= 1;
    boxes.set(row.item, next);
    const ix = period.bucketOf(row.day);
    if (ix !== null) atEnd[ix] = mastered;
    else if (row.day < period.from) before = mastered;
  }
  let last = before;
  return buckets.map((bucket, ix) => {
    last = atEnd[ix] ?? last;
    return [bucket, last];
  });
}

function trouble(
  content: StatsContent,
  drill: Drill,
  attempts: readonly AttemptRow[],
  states: ReadonlyMap<string, ItemState>,
): Trouble[] {
  const byItem = new Map<string, Trouble>();
  for (const row of attempts) {
    let entry = byItem.get(row.item);
    if (!entry) {
      entry = {
        item:
          drill === 'lesson_review'
            ? (content.review.item(row.item)?.prompt ?? row.item)
            : drill === 'cases'
              ? (content.cases.item(row.item)?.label ?? row.item)
              : row.item,
        expected: expected(content, drill, row.item),
        wrong: 0,
        accuracy: tally(),
        leitnerBox: states.get(row.item)?.leitnerBox ?? null,
        lastWrong: '',
      };
      byItem.set(row.item, entry);
    }
    if (row.firstTry) add(entry.accuracy, row.correct);
    if (!row.correct) {
      entry.wrong += 1;
      entry.lastWrong =
        (drill === 'cases' ? content.cases.item(row.item)?.answer(row.answer) : null) ??
        row.answer.replaceAll(' | ', ', ');
    }
  }
  return [...byItem.values()]
    .filter((item) => item.wrong > 0)
    .sort(
      (a, b) =>
        b.wrong - a.wrong ||
        comparePercent(percent(a.accuracy), percent(b.accuracy)) ||
        byCodePoint(a.item, b.item),
    )
    .slice(0, TROUBLE_ROWS);
}

function levelOf(content: StatsContent, drill: Drill, item: string): Level | undefined {
  switch (drill) {
    case 'articles':
      return content.nouns.get(item)?.level;
    case 'prefix_verbs':
      return content.prefixVerbs.get(item)?.level;
    case 'irregular_verbs':
      return content.irregularVerbs.get(item)?.level;
    case 'vocabulary_en_de':
    case 'vocabulary_de_en':
      return content.vocabulary.get(item)?.level;
    case 'lesson_review':
      return content.review.item(item)?.level;
    case 'cases':
      return content.cases.item(item)?.level;
  }
}

const AUXILIARY_FORMS = { haben: 'hat', sein: 'ist', both: 'hat/ist' } as const;

/** The right answer to show next to a trouble item. */
function expected(content: StatsContent, drill: Drill, item: string): string {
  switch (drill) {
    case 'articles':
      return content.nouns.get(item)?.article ?? '';
    case 'prefix_verbs':
      return content.prefixVerbs.get(item)?.meanings[0] ?? '';
    case 'irregular_verbs': {
      const verb = content.irregularVerbs.get(item);
      return verb
        ? `${verb.praeteritum}, ${AUXILIARY_FORMS[verb.auxiliary]} ${verb.partizip2}`
        : '';
    }
    case 'vocabulary_en_de':
      return content.vocabulary.get(item)?.german ?? '';
    case 'vocabulary_de_en':
      return content.vocabulary.get(item)?.meanings[0] ?? '';
    case 'lesson_review':
      return content.review.item(item)?.answer ?? '';
    case 'cases': {
      const entry = content.cases.item(item);
      return entry ? caseExpected(entry) : '';
    }
  }
}

/**
 * Groups first-try answers by `keys` (item key → group), keeping only groups that at least
 * `minItems` content entries share, weakest first.
 */
function grouped(
  attempts: readonly AttemptRow[],
  keys: Iterable<[item: string, key: string]>,
  minItems: number,
  include: (row: AttemptRow) => boolean = () => true,
): Category[] {
  const keyOf = new Map<string, string>();
  const itemsPerKey = new Map<string, number>();
  for (const [item, key] of keys) {
    itemsPerKey.set(key, (itemsPerKey.get(key) ?? 0) + 1);
    keyOf.set(item, key);
  }
  const tallies = new Map<string, Tally>();
  for (const row of attempts) {
    if (!row.firstTry || !include(row)) continue;
    const key = keyOf.get(row.item);
    if (key === undefined) continue;
    let entry = tallies.get(key);
    if (!entry) tallies.set(key, (entry = tally()));
    add(entry, row.correct);
  }
  const categories = [...itemsPerKey]
    .filter(([, items]) => items >= minItems)
    .map(([key]) => ({ label: key, tally: tallies.get(key) ?? tally() }));
  // A stable base order (by name) before sorting, so ties don't shuffle between renders.
  categories.sort((a, b) => byCodePoint(a.label, b.label));
  weakestFirst(categories);
  return categories;
}

function articles(content: StatsContent, attempts: readonly AttemptRow[]): Detail {
  const confusion = ARTICLES.map(() => ARTICLES.map(() => 0));
  const byArticle = ARTICLES.map((article) => category(article));
  for (const row of attempts) {
    if (!row.firstTry) continue;
    const noun = content.nouns.get(row.item);
    if (!noun) continue;
    const right = ARTICLES.indexOf(noun.article);
    add(byArticle[right]!.tally, row.correct);
    const chosen = ARTICLES.findIndex((article) => article === row.answer);
    if (chosen >= 0) confusion[right]![chosen]! += 1;
  }
  const rules = [...content.nouns.values()].map((noun): [string, string] => [
    noun.word,
    noun.rule ?? 'no rule',
  ]);
  const byRule = grouped(attempts, rules, MIN_GROUP_ITEMS, (row) => !row.hinted);
  return { kind: 'articles', confusion, byArticle, byRule };
}

function prefixVerbs(content: StatsContent, attempts: readonly AttemptRow[]): Detail {
  const verbs = [...content.prefixVerbs.values()];
  const prefixes = verbs.map((verb): [string, string] => [verb.verb, `${verb.prefix}-`]);
  const byPrefix = grouped(attempts, prefixes, MIN_PREFIX_VERBS);

  const [separable, inseparable] = [tally(), tally()];
  for (const row of attempts) {
    const verb = row.firstTry ? content.prefixVerbs.get(row.item) : undefined;
    if (verb) add(verb.separable ? separable : inseparable, row.correct);
  }

  const verbsPerBase = new Map<string, number>();
  for (const verb of verbs) verbsPerBase.set(verb.base, (verbsPerBase.get(verb.base) ?? 0) + 1);
  const bases = verbs.map((verb): [string, string] => [verb.verb, verb.base]);
  const families = grouped(attempts, bases, MIN_GROUP_ITEMS).map((group) => ({
    base: group.label,
    verbs: verbsPerBase.get(group.label) ?? 0,
    tally: group.tally,
  }));
  return { kind: 'prefix_verbs', byPrefix, separable, inseparable, families };
}

const PARTS_OF_SPEECH = [
  ['noun', 'Nouns'],
  ['verb', 'Verbs'],
  ['other', 'Other'],
] as const;

function vocabulary(content: StatsContent, attempts: readonly AttemptRow[]): Detail {
  const byPart = PARTS_OF_SPEECH.map(([, label]) => category(label));
  for (const row of attempts) {
    const word = row.firstTry ? content.vocabulary.get(row.item) : undefined;
    if (word) {
      const ix = PARTS_OF_SPEECH.findIndex(([part]) => part === word.part);
      add(byPart[ix]!.tally, row.correct);
    }
  }
  // A word's first topic; words without one aren't grouped.
  const topics = [...content.vocabulary.values()].flatMap((word): [string, string][] =>
    word.topic === null ? [] : [[word.key, word.topic]],
  );
  const byTopic = grouped(attempts, topics, MIN_GROUP_ITEMS);
  return { kind: 'vocabulary', byPart, byTopic };
}

/** The exercise types' names, as the lessons' headings write them. */
const EXERCISE_TYPES = [
  'Lücke',
  'Auswahl',
  'Übersetze',
  'Ordne',
  'Umformen',
  'Konjugiere',
  'Zuordnen',
  'Lesen',
];

/**
 * By exercise type and by unit. As the desktop's `grouped` over every item: every type has items,
 * so every type is listed; units are listed once they have answers. Sorted by name, then weakest
 * first.
 */
function lessonReview(content: StatsContent, attempts: readonly AttemptRow[]): Detail {
  const byKind = new Map(EXERCISE_TYPES.map((kind) => [kind, tally()]));
  const byUnit = new Map<string, Tally>();
  for (const row of attempts) {
    const item = row.firstTry ? content.review.item(row.item) : undefined;
    if (!item) continue;
    add(byKind.get(item.kind)!, row.correct);
    let unit = byUnit.get(item.unit);
    if (!unit) byUnit.set(item.unit, (unit = tally()));
    add(unit, row.correct);
  }
  const sorted = (tallies: Map<string, Tally>) => {
    const categories = [...tallies].map(([label, tally]) => ({ label, tally }));
    categories.sort((a, b) => byCodePoint(a.label, b.label));
    weakestFirst(categories);
    return categories;
  };
  return { kind: 'lesson_review', byKind: sorted(byKind), byUnit: sorted(byUnit) };
}

/**
 * The weak spots by the right cell, the case mix-ups, accuracy by trigger, and the share of
 * slips among the wrong answers, retries included.
 */
function cases(content: StatsContent, attempts: readonly AttemptRow[]): Detail {
  const grid = [0, 1, 2, 3].map(() => [0, 1, 2, 3].map(() => tally()));
  const confusion = [0, 1, 2, 3].map(() => [0, 0, 0, 0]);
  const slips = tally();
  for (const row of attempts) {
    const item = content.cases.item(row.item);
    if (!item) continue;
    if (!row.correct) add(slips, item.slip(row.answer));
    if (!row.firstTry) continue;
    const { row: right, column } = item.expected;
    if (!row.hinted) add(grid[right]![column]!, row.correct);
    const picked = item.pickedRow(row.answer);
    if (picked !== null) confusion[right]![picked]! += 1;
  }
  const triggers = [...content.cases.keys()].map((key): [string, string] => [
    key,
    content.cases.item(key)?.trigger ?? '',
  ]);
  const byTrigger = grouped(attempts, triggers, 1);
  return { kind: 'cases', grid, confusion, byTrigger, slips };
}

const VERB_KINDS: readonly (readonly [VerbKind, string])[] = [
  ['strong', 'Strong'],
  ['mixed', 'Mixed'],
  ['modal', 'Modal'],
  ['irregular', 'Irregular'],
];

function irregularVerbs(content: StatsContent, attempts: readonly AttemptRow[]): Detail {
  const firstTries = attempts.filter((row) => row.firstTry);
  const parts = [category('Präteritum'), category('Partizip II'), category('Auxiliary')];
  for (const { parts: row } of firstTries) {
    if (!row) continue;
    add(parts[0]!.tally, row.praeteritum);
    add(parts[1]!.tally, row.partizip2);
    if (row.auxiliary !== null) add(parts[2]!.tally, row.auxiliary);
  }

  const byKind = VERB_KINDS.map(([, label]) => category(label));
  for (const row of firstTries) {
    const verb = content.irregularVerbs.get(row.item);
    if (verb) add(byKind[VERB_KINDS.findIndex(([kind]) => kind === verb.kind)]!.tally, row.correct);
  }

  const patterns = [...content.irregularVerbs.values()].flatMap((verb): [string, string][] =>
    verb.ablaut === null ? [] : [[verb.infinitive, verb.ablaut]],
  );
  const byAblaut = grouped(attempts, patterns, MIN_GROUP_ITEMS);
  return { kind: 'irregular_verbs', parts, byKind, byAblaut };
}
