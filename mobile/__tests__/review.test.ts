// The lesson review (lib/course/review.ts, lib/practice/review.ts): the parity cases in
// helpers/parity/review.json, and the new drill id across Drills, Progress and the summaries.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { parseLesson } from '@/lib/content/lessons';
import { course } from '@/lib/course';
import { toLesson } from '@/lib/course/content';
import { lessonReviewItems, promptText, reviewItem } from '@/lib/course/review';
import { catalog, details, drillCatalog, prompt, reviewLine } from '@/lib/drills';
import { DRILLS } from '@/lib/practice/drill';
import {
  answerStart,
  reviewCatalog,
  reviewHint,
  reviewSession,
  warmUp,
  warmUpOffer,
  warmUpSetup,
  weight,
  weightedOrder,
} from '@/lib/practice/review';
import { drillReport, statsContent } from '@/lib/stats';
import { Store } from '@/lib/store';

import { openTestDatabase } from '../test/sqlite';

const PARITY = join(__dirname, '../../helpers/parity');
const cases: {
  keys: { lesson: string; id: string; keys: string[] }[];
  weights: { name: string; seconds: number; correct: number; total: number; weight: number }[];
  order: { name: string; items: { key: string; weight: number; u: number }[]; order: string[] }[];
  warmUp: { name: string; today: number; lastActive: number | null; offer: number | null }[];
} = JSON.parse(readFileSync(join(PARITY, 'review.json'), 'utf8'));

describe('parity: lesson review', () => {
  it.each(cases.keys)('keys of $lesson', ({ lesson: name, id, keys }) => {
    const source = readFileSync(join(PARITY, 'lessons', `${name}.md`), 'utf8');
    const lesson = toLesson('01-test', parseLesson(id, source));
    expect(lessonReviewItems(lesson).map((item) => item.key)).toEqual(keys);
  });

  it.each(cases.weights)('weight: $name', (c) => {
    expect(Math.abs(weight(c.seconds, c.correct, c.total) - c.weight)).toBeLessThan(1e-9);
  });

  it.each(cases.order)('order: $name', (c) => {
    const draws = c.items.map((item) => item.u);
    const random = () => draws.shift()!;
    const items = c.items.map((item) => [item.key, item.weight] as const);
    expect(weightedOrder(items, random)).toEqual(c.order);
  });

  it.each(cases.warmUp)('warm-up: $name', (c) => {
    expect(warmUp(c.today, c.lastActive)).toBe(c.offer);
  });
});

describe('the review items', () => {
  it('have unique keys across the course, and each one resolves', () => {
    const keys = course.lessons.flatMap((lesson) => lessonReviewItems(lesson).map((i) => i.key));
    expect(keys.length).toBeGreaterThan(100);
    expect(new Set(keys).size).toBe(keys.length);
    for (const key of keys.slice(0, 200)) {
      const item = reviewItem(key)!;
      expect(item.key).toBe(key);
      expect(promptText(item)).not.toBe('');
    }
  });

  it('hint at the lesson and the start of a typed answer', () => {
    const lesson = course.lessons[0]!;
    const typed = lessonReviewItems(lesson).find((item) => {
      const entry = item.item === null ? null : lesson.exercises[item.group]!.items[item.item]!;
      return entry !== null && answerStart(entry) !== null;
    })!;
    expect(reviewHint(typed.key)).toMatch(new RegExp(`^From “${lesson.title}” · starts with `));
  });
});

describe('the lesson_review drill', () => {
  it('is a drill, with an empty catalog until a lesson is done', async () => {
    expect(DRILLS).toContain('lesson_review');
    expect(catalog('lesson_review').items).toEqual([]);
    const store = await Store.open(openTestDatabase());
    expect((await drillCatalog(store, 'lesson_review')).items).toEqual([]);
  });

  it('draws on the lessons done, and every item shows in Drills and the summaries', async () => {
    const store = await Store.open(openTestDatabase());
    const lesson = course.lessons[0]!;
    await store.recordLessonRun(lesson.id, store.now() - 60, [
      { kind: lesson.exercises[0]!.kind, correct: 1, total: 2 },
    ]);
    const done = await drillCatalog(store, 'lesson_review');
    expect(done.items.map((item) => item.key)).toEqual(
      reviewCatalog(new Set([lesson.id])).items.map((item) => item.key),
    );
    expect(done.facets[0]!.options.map((option) => option.id)).toEqual([lesson.unit]);
    for (const { key } of done.items) {
      expect(prompt('lesson_review', key)).not.toBeNull();
      expect(details('lesson_review', key)).not.toBeNull();
      expect(reviewLine('lesson_review', key)).not.toBeNull();
    }

    const session = await reviewSession(store, warmUpSetup());
    expect(session.remaining()).toBe(Math.min(10, done.items.length));
    const key = session.current()!;
    await session.finishCurrent(store, { correct: false, answer: 'x', hinted: false });

    // Progress: the drill's tab, with its sections and the missed item.
    const report = await drillReport(store, statsContent(), 'lesson_review', 'all');
    expect(report.detail.kind).toBe('lesson_review');
    expect(report.trouble.map((trouble) => trouble.item)).toContain(promptText(reviewItem(key)!));
  });
});

describe('the warm-up offer', () => {
  it('comes before a new lesson after a break, once per break', async () => {
    const store = await Store.open(openTestDatabase());
    const [done, next] = course.lessons as [(typeof course.lessons)[0], (typeof course.lessons)[0]];
    expect(await warmUpOffer(store, next.id, null)).toBeNull();

    const fiveDaysAgo = store.now() - 5 * 86_400;
    await store.recordLessonRunAt(done.id, fiveDaysAgo - 60, [], fiveDaysAgo);
    const offer = await warmUpOffer(store, next.id, null);
    expect(offer?.days).toBe(5);
    // Not before a lesson already done, nor again once skipped.
    expect(await warmUpOffer(store, done.id, null)).toBeNull();
    expect(await warmUpOffer(store, next.id, offer!.lastActive)).toBeNull();

    // Practice today ends the break.
    await store.recordLessonRun(done.id, store.now() - 60, []);
    expect(await warmUpOffer(store, next.id, null)).toBeNull();
  });
});
