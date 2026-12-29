// The lesson review drill (Wiederholung): which items a session draws, in what order, and when
// to offer a warm-up review. A port of the desktop's desktop/src/practice/review.rs; both apps run
// the cases in helpers/parity/review.json. See docs/design/lesson-review.md.
//
// The items are the exercise items of the lessons with a run (lib/course/review.ts). A session
// orders them as every drill does (due, never seen, weakest), except that never-seen items are
// drawn at random weighted towards lessons done long ago and exercise types with low scores; then
// the session is shuffled, so lessons and types come mixed.

import { course, exerciseName, lessonById, shortTitle, type ExerciseKind } from '@/lib/course';
import { lessonOfKey, lessonReviewItems, reviewGroup, reviewItem } from '@/lib/course/review';
import type { Item } from '@/lib/course/types';
import { EXERCISE_KIND_NAMES, type Store } from '@/lib/store';

import { gapCount } from './lesson';
import { Session } from './session';
import { compareCodePoints, setupKeys, type Catalog, type Setup } from './setup';

/** Days without practice after which opening a new lesson offers a review first. */
export const WARM_UP_GAP_DAYS = 3;

/** Items in a warm-up review: the shortest session length, about five minutes. */
export const WARM_UP_LENGTH = 10;

/** Lessons done longer ago than this weigh no more than this. */
const MAX_AGE_DAYS = 56;

const DAY = 24 * 60 * 60;

/** The facet ids, saved in the drill's setup. */
export const UNIT_FACET = 'unit';
export const KIND_FACET = 'kind';

const KINDS: readonly ExerciseKind[] = [
  'luecke',
  'auswahl',
  'uebersetze',
  'ordne',
  'umformen',
  'konjugiere',
  'zuordnen',
  'lesen',
];

/**
 * The weight of a never-reviewed item whose lesson last ran `seconds` ago, and whose exercise
 * type has `correct` of `total` right across the lesson runs:
 * `(1 + whole days / 7) × (1 + 4 × miss rate)`, with the days capped at eight weeks and the miss
 * rate smoothed as `1 − (correct + 1) / (total + 2)`.
 */
export function weight(seconds: number, correct: number, total: number): number {
  const days = Math.min(Math.floor(Math.max(seconds, 0) / DAY), MAX_AGE_DAYS);
  const miss = 1 - (correct + 1) / (total + 2);
  return (1 + days / 7) * (1 + 4 * miss);
}

/**
 * Orders `items` by weighted random sampling without replacement: each gets `−ln(u) / weight`
 * for a `u` in (0, 1] from `random`, lowest first; ties by key, in code point order.
 */
export function weightedOrder(
  items: readonly (readonly [key: string, weight: number])[],
  random: () => number,
): string[] {
  return items
    .map(([key, w]) => ({ key, draw: -Math.log(random()) / Math.max(w, Number.MIN_VALUE) }))
    .sort((a, b) => a.draw - b.draw || compareCodePoints(a.key, b.key))
    .map(({ key }) => key);
}

/**
 * Days since the last practice, if they're enough to offer a warm-up review: `today` and
 * `lastActive` are local days, `null` when nothing was practised yet.
 */
export function warmUp(today: number, lastActive: number | null): number | null {
  if (lastActive === null) return null;
  const gap = today - lastActive;
  return gap >= WARM_UP_GAP_DAYS ? gap : null;
}

/** A warm-up review to offer before a lesson: the days since the last practice, and that day. */
export type WarmUpOffer = { days: number; lastActive: number };

/**
 * The warm-up to offer before lesson `lesson`, if any: only for a lesson without a run yet, once
 * some lesson is done, after a gap of {@link WARM_UP_GAP_DAYS} days or more. `declined` is the
 * last active day the offer was skipped for, so it isn't offered again until there's been practice.
 */
export async function warmUpOffer(
  store: Store,
  lesson: string,
  declined: number | null,
): Promise<WarmUpOffer | null> {
  const progress = await store.lessonProgress();
  if (progress.size === 0 || progress.has(lesson)) return null;
  const lastActive = (await store.activeDays()).at(-1) ?? null;
  const days = warmUp(await store.today(), lastActive);
  if (days === null || lastActive === null || lastActive === declined) return null;
  return { days, lastActive };
}

/** The warm-up's setup: everything done, {@link WARM_UP_LENGTH} items. */
export function warmUpSetup(): Setup {
  return { maxLevel: 'C1', length: WARM_UP_LENGTH, choices: new Map() };
}

/** The drill's items for its setup: the items of every lesson in `done`, by unit and type. */
export function reviewCatalog(done: ReadonlySet<string>): Catalog {
  const items = course.lessons
    .filter((lesson) => done.has(lesson.id))
    .flatMap((lesson) =>
      lessonReviewItems(lesson).map((item) => ({
        key: item.key,
        level: lesson.level,
        facets: [[UNIT_FACET, lesson.unit] as const, [KIND_FACET, reviewGroup(item).kind] as const],
      })),
    );
  // Only the units with a lesson done, so the chips are ones that match something.
  const units = course.units
    .filter((unit) => unit.lessons.some((id) => done.has(id)))
    .map((unit) => ({ id: unit.id, label: shortTitle(unit) }));
  return {
    items,
    facets: [
      { id: UNIT_FACET, label: 'Units', options: units, multiple: true },
      {
        id: KIND_FACET,
        label: 'Exercise types',
        options: KINDS.map((kind) => ({ id: kind, label: exerciseName(kind) })),
        multiple: true,
      },
    ],
  };
}

/** The ids of the lessons with a run. */
export async function doneLessons(store: Store): Promise<Set<string>> {
  const progress = await store.lessonProgress().catch(() => new Map());
  return new Set(progress.keys());
}

/**
 * A session of the items matching `setup`: due first, then never-seen items by {@link weight},
 * then the weakest; cut to the setup's length and shuffled.
 */
export async function reviewSession(
  store: Store,
  setup: Setup,
  random: () => number = Math.random,
): Promise<Session> {
  const progress = await store.lessonProgress();
  const keys = setupKeys(setup, reviewCatalog(new Set(progress.keys())));
  const scores = new Map(
    (await store.lessonGroupScores(null)).map(([kind, correct, total]) => [kind, [correct, total]]),
  );
  const now = store.now();
  const session = await Session.withUnseenOrder(
    'lesson_review',
    keys,
    store,
    setup.length,
    (unseen) => {
      const weighted = unseen.map((key) => {
        const lastAt = progress.get(lessonOfKey(key))?.lastAt;
        const item = reviewItem(key);
        const kind = item ? EXERCISE_KIND_NAMES[reviewGroup(item).kind] : undefined;
        const [correct, total] = (kind !== undefined && scores.get(kind)) || [0, 0];
        return [key, weight(lastAt === undefined ? 0 : now - lastAt, correct!, total!)] as const;
      });
      // `random()` is in [0, 1); the draw needs (0, 1].
      return weightedOrder(weighted, () => 1 - random());
    },
  );
  session.shuffle(random);
  return session;
}

/**
 * The start of a typed item's main answer: its first word if it has several (`Ich …`), else its
 * first letter (`b…`), or each gap's first letter (`k…, b…`).
 */
export function answerStart(item: Item): string | null {
  if (item.type !== 'typed') return null;
  const answer = item.accepted[0];
  if (answer === undefined) return null;
  const initial = (text: string) => {
    const first = [...text.trim()][0];
    return first === undefined ? null : `${first}…`;
  };
  if (gapCount(item) > 1) {
    return answer
      .split(',')
      .flatMap((gap) => initial(gap) ?? [])
      .join(', ');
  }
  const space = answer.indexOf(' ');
  return space >= 0 ? `${answer.slice(0, space)} …` : initial(answer);
}

/** The hint shown before answering: the lesson, plus the start of a typed answer. */
export function reviewHint(key: string): string {
  const item = reviewItem(key);
  const lesson = item?.lesson ?? lessonById(lessonOfKey(key));
  const from = `From “${lesson?.title ?? ''}”`;
  if (!item || item.item === null) return from;
  const start = answerStart(reviewGroup(item).items[item.item]!);
  return start ? `${from} · starts with ${start}` : from;
}
