// The desktop's stats tests (desktop/src/stats/tests.rs, overview_tests.rs, drill_tests.rs and
// lessons_tests.rs), ported. helpers/parity/stats.json has the cases both apps run.

import { now, Store, type AttemptRow, type GroupScore } from '../lib/store';
import {
  dateLabel,
  daysAgo,
  drillReport,
  formatPercent,
  lessonsReport,
  overview,
  Period,
  statsContent,
} from '../lib/stats';
import { civil, dayLabel, weekday } from '../lib/stats/period';
import { MAX_ANSWER_SECONDS, practiceSeconds, streak } from '../lib/stats/overview';
import { weakestFirst, type Category } from '../lib/stats/tally';
import { openTestDatabase } from '../test/sqlite';

/** 2026-11-30, a Monday. */
const TODAY = 20_787;

const content = statsContent();
const openStore = () => Store.open(openTestDatabase());

describe('periods', () => {
  it('know the calendar', () => {
    expect(civil(0)).toEqual([1970, 1, 1]);
    expect(civil(TODAY)).toEqual([2026, 11, 30]);
    expect(civil(TODAY + 1)).toEqual([2026, 12, 1]);
    expect(weekday(TODAY)).toBe('Mon');
    expect(dayLabel(TODAY)).toBe('Nov 30');
    expect(dateLabel(TODAY + 3)).toBe('December 3, 2026');
    expect(daysAgo(TODAY, TODAY - 1)).toBe('yesterday');
    expect(daysAgo(TODAY, TODAY - 34)).toBe('34 days ago');
  });

  it('split a week into days', () => {
    const period = Period.of('week', TODAY, null);
    const buckets = period.buckets();
    expect(buckets).toHaveLength(7);
    expect(buckets[6]).toEqual({ label: 'Nov 30', title: 'Mon, Nov 30' });
    expect(period.bucketOf(TODAY)).toBe(6);
    expect(period.bucketOf(TODAY - 6)).toBe(0);
    expect(period.bucketOf(TODAY - 7)).toBeNull();
  });

  it('end their weeks today', () => {
    const period = Period.of('quarter', TODAY, null);
    const buckets = period.buckets();
    expect(buckets).toHaveLength(13);
    expect(buckets[12]?.title).toBe('Nov 24 – Nov 30');
    expect(period.bucketOf(TODAY - 6)).toBe(12);
    expect(period.bucketOf(TODAY - 7)).toBe(11);
    expect(period.bucketOf(period.from)).toBe(0);
  });

  it('pick the unit of all time from its span', () => {
    expect(Period.of('all', TODAY, null).buckets()).toHaveLength(1);
    expect(Period.of('all', TODAY, TODAY - 9).buckets()).toHaveLength(10);
    expect(Period.of('all', TODAY, TODAY - 100).unit).toBe('week');

    const year = Period.of('all', TODAY, TODAY - 365);
    const buckets = year.buckets();
    expect(buckets[0]?.label).toBe('Nov 2025');
    expect(buckets.at(-1)?.title).toBe('November 2026');
    expect(year.bucketOf(TODAY)).toBe(buckets.length - 1);
  });
});

describe('categories', () => {
  it('sort weakest first', () => {
    const category = (label: string, answers: number, correct: number): Category => ({
      label,
      tally: { answers, correct },
    });
    const categories = [category('few', 2, 0), category('good', 10, 9), category('weak', 10, 4)];
    weakestFirst(categories);
    expect(categories.map((c) => c.label)).toEqual(['weak', 'good', 'few']);
  });

  it('round halves to even, as the desktop', () => {
    expect(formatPercent({ answers: 8, correct: 5 })).toBe('62%');
    expect(formatPercent({ answers: 8, correct: 7 })).toBe('88%');
    expect(formatPercent({ answers: 3, correct: 2 })).toBe('67%');
    expect(formatPercent({ answers: 0, correct: 0 })).toBe('–');
  });
});

describe('the overview', () => {
  it('counts a streak up to today or yesterday', () => {
    expect(streak([], 10)).toBe(0);
    expect(streak([8, 9, 10], 10)).toBe(3);
    // Today hasn't been practised yet: the streak still stands.
    expect(streak([7, 8, 9], 10)).toBe(3);
    expect(streak([5, 7, 8], 10)).toBe(0);
    expect(streak([5, 9, 10], 10)).toBe(2);
  });

  it('caps breaks in the time practised', () => {
    const row = (session: number | null, at: number): AttemptRow => ({
      drill: 'articles',
      item: 'Tisch',
      correct: true,
      answer: 'der',
      at,
      day: 1,
      session,
      firstTry: true,
      hinted: false,
      parts: null,
    });
    const attempts = [row(7, 1_010), row(7, 1_030), row(7, 2_000), row(null, 3_000)];
    const pieces = practiceSeconds(attempts, new Map([[7, 1_000]]), []);
    const seconds = pieces.reduce((sum, [, s]) => sum + s, 0);
    expect(seconds).toBe(10 + 20 + MAX_ANSWER_SECONDS);
  });

  it('counts today', async () => {
    const store = await openStore();
    const session = await store.startSession('articles', now() - 30);
    for (const [item, correct, firstTry] of [
      ['Tisch', true, true],
      ['Lampe', false, true],
      ['Lampe', true, false],
    ] as const) {
      await store.recordAttempt('articles', item, { correct, answer: 'der', session, firstTry });
    }
    const report = await overview(store, content, 'week');
    expect(report.answers).toBe(3);
    // The retry doesn't count towards accuracy.
    expect(report.accuracy).toEqual({ answers: 2, correct: 1 });
    expect(report.streak).toBe(1);
    expect(report.activity).toHaveLength(7);
    expect(report.activity[6]?.answers).toBe(3);
    expect(report.activity[6]?.minutes).toBeGreaterThan(0);
    expect(report.vocabulary[0]?.seen).toBe(2);
  });
});

describe('a drill report', () => {
  it('breaks the articles down', async () => {
    const store = await openStore();
    await store.record('articles', 'Zeitung', false, 'der');
    await store.record('articles', 'Zeitung', false, 'das');
    await store.record('articles', 'Tisch', true, 'der');

    const report = await drillReport(store, content, 'articles', 'month');
    expect([report.seen, report.accuracy]).toEqual([2, { answers: 3, correct: 1 }]);
    expect(report.boxes[0]).toBe(1); // Zeitung
    expect(report.boxes[1]).toBe(1); // Tisch

    if (report.detail.kind !== 'articles') throw new Error('articles detail');
    const { confusion, byRule } = report.detail;
    expect(confusion[1]).toEqual([1, 0, 1]); // die → der once, das once
    expect(confusion[0]?.[0]).toBe(1);
    expect(byRule.find((c) => c.label === '-ung')?.tally).toEqual({ answers: 2, correct: 0 });

    const top = report.trouble[0];
    expect([top?.item, top?.expected, top?.wrong]).toEqual(['Zeitung', 'die', 2]);
    expect(top?.lastWrong).toBe('das');
  });

  it('replays the Leitner rules for mastery', async () => {
    const store = await openStore();
    for (let i = 0; i < 4; i++) await store.record('articles', 'Tisch', true, 'der');
    const report = await drillReport(store, content, 'articles', 'week');
    expect(report.mastered).toBe(1);
    expect(report.mastery.at(-1)?.[1]).toBe(1);
    expect(report.mastery[0]?.[1]).toBe(0);
  });

  it('tells which part of an irregular verb went wrong', async () => {
    const store = await openStore();
    await store.recordAttempt('irregular_verbs', 'trinken', {
      correct: false,
      answer: 'trank | ist getrunken',
      firstTry: true,
      parts: { praeteritum: true, partizip2: false, auxiliary: false },
    });

    const report = await drillReport(store, content, 'irregular_verbs', 'all');
    if (report.detail.kind !== 'irregular_verbs') throw new Error('irregular detail');
    const { parts, byAblaut } = report.detail;
    expect(parts.map((c) => [c.tally.answers, c.tally.correct])).toEqual([
      [1, 1],
      [1, 0],
      [1, 0],
    ]);
    expect(byAblaut.some((c) => c.label === 'i–a–u' && c.tally.answers === 1)).toBe(true);
    expect(report.trouble[0]?.expected).toBe('trank, hat getrunken');
    expect(report.trouble[0]?.lastWrong).toBe('trank, ist getrunken');
  });
});

describe('the lessons report', () => {
  it('counts lessons done, to revisit, and by kind', async () => {
    const store = await openStore();
    const first = content.units[0]!.lessons[0]!;
    const groups: GroupScore[] = [
      { kind: 'luecke', correct: 2, total: 5 },
      { kind: 'auswahl', correct: 5, total: 5 },
    ];
    await store.recordLessonRun(first.id, now() - 60, groups);

    const report = await lessonsReport(store, content, 'month');
    expect(report.done).toBe(1);
    expect(report.total).toBe(content.units.reduce((sum, unit) => sum + unit.lessons.length, 0));
    expect(report.units[0]?.done).toBe(1);
    expect(report.units[0]?.lessons[0]?.lastRun).toBe('today');
    // 7 of 10 is below the revisit threshold.
    expect(report.revisit).toHaveLength(1);
    expect(report.byExercise[0]?.label).toBe('Lücke');
    const kind = ['grammar', 'vocabulary', 'conversation'].indexOf(first.kind);
    expect(report.byKind[kind]?.tally).toEqual({ answers: 10, correct: 7 });
  });
});
