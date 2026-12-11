// The Lessons tab: course and unit completion, lessons to revisit, and accuracy by exercise type
// and lesson kind. A port of the desktop's desktop/src/stats/lessons.rs.

import type { Store } from '@/lib/store';

import type { LessonKind, StatsContent } from './content';
import { daysAgo, Period, type Range } from './period';
import { addMany, byCodePoint, category, weakestFirst, type Category } from './tally';

/** A lesson whose best score is below this share is worth revisiting. */
export const REVISIT_BELOW = 0.8;
/** A lesson last run this many days ago or more is worth revisiting. */
export const REVISIT_AFTER_DAYS = 30;

const KINDS: readonly (readonly [LessonKind, string])[] = [
  ['grammar', 'Grammar'],
  ['vocabulary', 'Vocabulary'],
  ['conversation', 'Conversation'],
];

export type LessonsReport = {
  /** Lessons with at least one run. */
  done: number;
  total: number;
  units: UnitReport[];
  revisit: Revisit[];
  /** By exercise type in the period, weakest first. */
  byExercise: Category[];
  /** By lesson kind in the period. */
  byKind: Category[];
};

export type UnitReport = {
  /** E.g. `"Unit 01 · Erste Schritte (first steps)"`. */
  title: string;
  done: number;
  lessons: LessonReport[];
};

export type LessonReport = {
  title: string;
  /** Best score as `[correct, total]`. */
  best: [correct: number, total: number] | null;
  runs: number;
  /** E.g. `"3 days ago"`. */
  lastRun: string | null;
};

export type Revisit = {
  title: string;
  best: [correct: number, total: number];
  lastRun: string;
};

/** Below {@link REVISIT_BELOW}, worked out in single precision as on the desktop. */
function scoresLow(correct: number, total: number): boolean {
  return correct < Math.fround(Math.fround(REVISIT_BELOW) * total);
}

export async function lessonsReport(
  store: Store,
  content: StatsContent,
  range: Range,
): Promise<LessonsReport> {
  const today = await store.today();
  const period = Period.of(range, today, await store.firstDay());
  const progress = await store.lessonProgress();
  const allRuns = await store.lessonRuns(null);
  const lastDay = new Map<string, number>();
  for (const run of allRuns) lastDay.set(run.lesson, run.day);

  const revisit: Revisit[] = [];
  const units: UnitReport[] = content.units.map((unit) => {
    const number = unit.id.split('-')[0] ?? '';
    const lessons = unit.lessons.map((lesson): LessonReport => {
      const runs = progress.get(lesson.id);
      const last = lastDay.get(lesson.id);
      if (runs && last !== undefined) {
        const [correct, total] = runs.best;
        if (scoresLow(correct, total) || today - last >= REVISIT_AFTER_DAYS) {
          revisit.push({ title: lesson.title, best: runs.best, lastRun: daysAgo(today, last) });
        }
      }
      return {
        title: lesson.title,
        best: runs?.best ?? null,
        runs: runs?.runs ?? 0,
        lastRun: last === undefined ? null : daysAgo(today, last),
      };
    });
    return {
      title: `Unit ${number} · ${unit.title}`,
      done: lessons.filter((lesson) => lesson.runs > 0).length,
      lessons,
    };
  });

  const byExercise: Category[] = (await store.lessonGroupScores(period.from)).map(
    ([label, correct, total]) => ({ label, tally: { answers: total, correct } }),
  );
  byExercise.sort((a, b) => byCodePoint(a.label, b.label));
  weakestFirst(byExercise);

  const byKind = KINDS.map(([, label]) => category(label));
  const kindOf = new Map(
    content.units.flatMap((unit) => unit.lessons).map((lesson) => [lesson.id, lesson.kind]),
  );
  for (const run of allRuns) {
    const kind = run.day >= period.from ? kindOf.get(run.lesson) : undefined;
    if (kind) addMany(byKind[KINDS.findIndex(([k]) => k === kind)]!.tally, run.correct, run.total);
  }

  return {
    done: units.reduce((sum, unit) => sum + unit.done, 0),
    total: units.reduce((sum, unit) => sum + unit.lessons.length, 0),
    units,
    revisit,
    byExercise,
    byKind,
  };
}
