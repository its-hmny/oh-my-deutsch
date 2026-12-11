// The Overview tab: today's figures, activity over the period, and vocabulary per drill. A port
// of the desktop's desktop/src/stats/overview.rs.

import { DRILLS, type Drill } from '@/lib/practice/drill';
import type { AttemptRow, LessonRunRow, Store } from '@/lib/store';

import type { StatsContent } from './content';
import { itemCount } from './drill';
import { Period, type Bucket, type Range } from './period';
import { add, addMany, tally, type Tally } from './tally';

/** A gap between two answers longer than this counts as a break, not practice. */
export const MAX_ANSWER_SECONDS = 120;
/** A lesson run counts for at most this long. */
export const MAX_LESSON_SECONDS = 60 * 60;

export type Overview = {
  /** Items due now, across drills. */
  due: number;
  /** Consecutive days with practice, up to today (or yesterday, if today has none yet). */
  streak: number;
  /** Drill answers and lesson exercise items in the period. */
  answers: number;
  accuracy: Tally;
  /** One point per bucket of the period. */
  activity: Activity[];
  vocabulary: Vocabulary[];
};

export type Activity = {
  bucket: Bucket;
  answers: number;
  accuracy: Tally;
  minutes: number;
};

/** How far through one drill's items the learner is. */
export type Vocabulary = {
  drill: Drill;
  total: number;
  seen: number;
  mastered: number;
};

export async function overview(
  store: Store,
  content: StatsContent,
  range: Range,
): Promise<Overview> {
  const today = await store.today();
  const period = Period.of(range, today, await store.firstDay());
  const attempts = await store.attempts(null, period.from);
  const runs = await store.lessonRuns(period.from);

  const activity: Activity[] = period
    .buckets()
    .map((bucket) => ({ bucket, answers: 0, accuracy: tally(), minutes: 0 }));
  const pointOf = (day: number) => {
    const ix = period.bucketOf(day);
    return ix === null ? undefined : activity[ix];
  };
  for (const row of attempts) {
    const point = pointOf(row.day);
    if (!point) continue;
    point.answers += 1;
    if (row.firstTry) add(point.accuracy, row.correct);
  }
  for (const run of runs) {
    const point = pointOf(run.day);
    if (!point) continue;
    point.answers += run.total;
    addMany(point.accuracy, run.correct, run.total);
  }
  for (const [day, seconds] of practiceSeconds(attempts, await store.sessionStarts(), runs)) {
    const point = pointOf(day);
    // In single precision, as the desktop adds them up.
    if (point) point.minutes = Math.fround(point.minutes + Math.fround(seconds / 60));
  }

  const accuracy = tally();
  for (const point of activity) addMany(accuracy, point.accuracy.correct, point.accuracy.answers);

  let due = 0;
  const vocabulary: Vocabulary[] = [];
  for (const drill of DRILLS) {
    const stats = await store.stats(drill);
    due += stats.due;
    vocabulary.push({
      drill,
      total: itemCount(content, drill),
      seen: stats.seen,
      mastered: stats.mastered,
    });
  }

  return {
    due,
    streak: streak(await store.activeDays(), today),
    answers: activity.reduce((sum, point) => sum + point.answers, 0),
    accuracy,
    activity,
    vocabulary,
  };
}

/** Consecutive active days ending today, or yesterday when today has no practice yet. */
export function streak(activeDays: readonly number[], today: number): number {
  const last = activeDays.at(-1);
  if (last === undefined || last < today - 1) return 0;
  let expected = last;
  let count = 0;
  for (let i = activeDays.length - 1; i >= 0 && activeDays[i] === expected; i--) {
    count += 1;
    expected -= 1;
  }
  return count;
}

/**
 * Estimated seconds practised, as `[day, seconds]` pieces.
 *
 * A drill answer counts the time since the previous answer of its session (or the session's
 * start), capped at {@link MAX_ANSWER_SECONDS}; answers from before sessions were tracked count
 * nothing. A lesson run counts from starting the exercises to finishing, capped at
 * {@link MAX_LESSON_SECONDS}.
 */
export function practiceSeconds(
  attempts: readonly AttemptRow[],
  sessionStarts: ReadonlyMap<number, number>,
  runs: readonly LessonRunRow[],
): [day: number, seconds: number][] {
  const clamp = (value: number, max: number) => Math.min(Math.max(value, 0), max);
  const previous = new Map<number, number>();
  const pieces: [number, number][] = [];
  // Attempts come oldest first, so each session's answers are in order.
  for (const row of attempts) {
    if (row.session === null) continue;
    const start = previous.get(row.session) ?? sessionStarts.get(row.session);
    if (start === undefined) continue;
    pieces.push([row.day, clamp(row.at - start, MAX_ANSWER_SECONDS)]);
    previous.set(row.session, row.at);
  }
  for (const run of runs) {
    if (run.seconds !== null) pieces.push([run.day, clamp(run.seconds, MAX_LESSON_SECONDS)]);
  }
  return pieces;
}
