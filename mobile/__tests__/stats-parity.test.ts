// The Progress cases in helpers/parity/stats.json, which the desktop's stats tests
// (desktop/src/stats/tests.rs, `parity_cases`) run too. Each check turns a report into the same
// plain view the desktop's test builds, and compares it with the case's.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import type { ExerciseKind } from '@/lib/course/types';

import { parseDrill } from '../lib/practice/drill';
import {
  drillReport,
  lessonsReport,
  overview,
  statsContent,
  type Category,
  type DrillReport,
  type LessonsReport,
  type Overview,
  type Range,
  type Tally,
} from '../lib/stats';
import { Store, type Parts } from '../lib/store';
import { openTestDatabase } from '../test/sqlite';

type Case = {
  name: string;
  /** Local wall-clock times, `YYYY-MM-DD HH:MM:SS`, as all of the case's times. */
  now: string;
  sessions: { source: string; startedAt: string }[];
  attempts: {
    drill: string;
    item: string;
    correct: boolean;
    answer: string;
    at: string;
    /** Index into `sessions`. */
    session?: number;
    firstTry?: boolean;
    hinted?: boolean;
    parts?: Parts | null;
  }[];
  lessonRuns: {
    lesson: string;
    startedAt: string;
    at: string;
    groups: { kind: ExerciseKind; correct: number; total: number }[];
  }[];
  checks: { report: string; range: Range; expected: unknown }[];
};

const { cases } = JSON.parse(
  readFileSync(join(__dirname, '../../helpers/parity/stats.json'), 'utf8'),
) as { cases: Case[] };

const content = statsContent();

/** A store with the case's rows, its clock at the case's `now`. */
async function caseStore(c: Case): Promise<Store> {
  const db = openTestDatabase();
  // SQLite turns the local times into Unix seconds in this machine's time zone, as the store
  // reads them back into local days.
  const at = (time: string) =>
    Number(
      (
        db.sqlite.prepare("SELECT CAST(strftime('%s', ?, 'utc') AS INTEGER) AS at").get(time) as {
          at: number;
        }
      ).at,
    );
  const store = await Store.open(db);
  store.setClock(at(c.now));
  const sessions: number[] = [];
  for (const session of c.sessions) {
    sessions.push(await store.startSession(session.source, at(session.startedAt)));
  }
  for (const row of c.attempts) {
    const attempt = {
      correct: row.correct,
      answer: row.answer,
      session: row.session === undefined ? null : sessions[row.session],
      firstTry: row.firstTry ?? true,
      hinted: row.hinted ?? false,
      parts: row.parts ?? null,
    };
    await store.recordAttemptAt(parseDrill(row.drill)!, row.item, attempt, at(row.at));
  }
  for (const run of c.lessonRuns) {
    await store.recordLessonRunAt(run.lesson, at(run.startedAt), run.groups, at(run.at));
  }
  return store;
}

// The plain views, as the desktop's test builds them.

const tallyView = (tally: Tally) => `${tally.correct}/${tally.answers}`;

/** Categories with answers; the others depend on the content alone. */
const categoriesView = (categories: Category[]) =>
  categories.filter((c) => c.tally.answers > 0).map((c) => [c.label, tallyView(c.tally)]);

const overviewView = (report: Overview) => ({
  due: report.due,
  streak: report.streak,
  answers: report.answers,
  accuracy: tallyView(report.accuracy),
  activity: report.activity.map((point) => ({
    label: point.bucket.label,
    title: point.bucket.title,
    answers: point.answers,
    accuracy: tallyView(point.accuracy),
    seconds: Math.round(point.minutes * 60),
  })),
  vocabulary: report.vocabulary.map(({ drill, seen, mastered }) => ({ drill, seen, mastered })),
});

function detailView({ detail }: DrillReport) {
  switch (detail.kind) {
    case 'articles':
      return {
        confusion: detail.confusion,
        byArticle: categoriesView(detail.byArticle),
        byRule: categoriesView(detail.byRule),
      };
    case 'prefix_verbs':
      return {
        byPrefix: categoriesView(detail.byPrefix),
        separable: tallyView(detail.separable),
        inseparable: tallyView(detail.inseparable),
        families: detail.families
          .filter((family) => family.tally.answers > 0)
          .map((family) => [family.base, tallyView(family.tally)]),
      };
    case 'vocabulary':
      return { byPart: categoriesView(detail.byPart), byTopic: categoriesView(detail.byTopic) };
    case 'cases':
      return {
        grid: detail.grid.map((row) => row.map(tallyView)),
        confusion: detail.confusion,
        byTrigger: categoriesView(detail.byTrigger),
        slips: tallyView(detail.slips),
      };
    case 'irregular_verbs':
      return {
        parts: categoriesView(detail.parts),
        byKind: categoriesView(detail.byKind),
        byAblaut: categoriesView(detail.byAblaut),
      };
  }
}

const drillView = (report: DrillReport) => ({
  seen: report.seen,
  mastered: report.mastered,
  due: report.due,
  accuracy: tallyView(report.accuracy),
  boxes: report.boxes,
  mastery: report.mastery.map(([, count]) => count),
  byLevel: categoriesView(report.byLevel),
  trouble: report.trouble.map((item) => ({
    item: item.item,
    expected: item.expected,
    wrong: item.wrong,
    accuracy: tallyView(item.accuracy),
    box: item.leitnerBox,
    lastWrong: item.lastWrong,
  })),
  detail: detailView(report),
});

const score = ([correct, total]: [number, number]) => `${correct}/${total}`;

const lessonsView = (report: LessonsReport) => ({
  done: report.done,
  revisit: report.revisit.map((lesson) => ({
    title: lesson.title,
    best: score(lesson.best),
    lastRun: lesson.lastRun,
  })),
  byExercise: categoriesView(report.byExercise),
  byKind: categoriesView(report.byKind),
  // Only what was run: the rest is the course's list of lessons.
  units: report.units
    .filter((unit) => unit.done > 0)
    .map((unit) => ({
      title: unit.title,
      done: unit.done,
      lessons: unit.lessons
        .filter((lesson) => lesson.runs > 0)
        .map((lesson) => ({
          title: lesson.title,
          best: lesson.best && score(lesson.best),
          runs: lesson.runs,
          lastRun: lesson.lastRun,
        })),
    })),
});

describe.each(cases.map((c) => [c.name, c] as const))('%s', (_, c) => {
  it.each(c.checks.map((check) => [check.report, check.range, check] as const))(
    '%s over %s',
    async (report, range, check) => {
      const store = await caseStore(c);
      const drill = parseDrill(report);
      const actual =
        report === 'overview'
          ? overviewView(await overview(store, content, range))
          : report === 'lessons'
            ? lessonsView(await lessonsReport(store, content, range))
            : drillView(await drillReport(store, content, drill!, range));
      expect(actual).toEqual(check.expected);
    },
  );
});
