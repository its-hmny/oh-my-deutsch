// The content, read from content/ as the app reads it, against the cases the desktop's content
// tests run too (helpers/parity/README.md): the lessons in helpers/parity/lessons/, and the counts
// of the whole of content/ in helpers/parity/content.json.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import {
  caseSentences,
  irregularVerbs,
  lessonUnits,
  nouns,
  prefixVerbs,
  TOPICS,
  vocabulary,
} from '@/lib/content';
import { parseLesson } from '@/lib/content/lessons';
import { course, groupCount, itemCount, reviewItemCount } from '@/lib/course';
import { toLesson } from '@/lib/course/content';
import { caseItemsByKey } from '@/lib/practice/cases';
import type { Block, Inline, Lesson } from '@/lib/course/types';

const PARITY = join(__dirname, '../../helpers/parity');
const readJson = (path: string) => JSON.parse(readFileSync(path, 'utf8'));

/** A lesson as the parity cases write it: every part, parsed. */
function parsed(id: string, source: string) {
  const front = parseLesson(id, source);
  const lesson = toLesson('parity', front);
  const { title, level, kind, topic, summary } = front;
  return { title, level, kind, topic, summary, body: lesson.body, exercises: lesson.exercises };
}

describe('parity: lessons', () => {
  const dir = join(PARITY, 'lessons');
  const names = readdirSync(dir)
    .filter((file) => file.endsWith('.md'))
    .map((file) => file.slice(0, -'.md'.length))
    .sort();

  it('has the cases', () => {
    expect(names.length).toBeGreaterThanOrEqual(10);
  });

  it.each(names)('%s', (name) => {
    const source = readFileSync(join(dir, `${name}.md`), 'utf8');
    const expected = readJson(join(dir, `${name}.json`));
    if (expected.error !== undefined) {
      expect(() => parsed(`parity/${name}`, source)).toThrow(expected.error);
    } else {
      expect(parsed(`parity/${name}`, source)).toEqual(expected.lesson);
    }
  });
});

describe('parity: the whole content', () => {
  const counts = readJson(join(PARITY, 'content.json'));
  const lessons = course.lessons;

  it('has every unit, lesson and exercise item', () => {
    expect(course.units).toHaveLength(counts.units);
    expect(lessons).toHaveLength(counts.lessons);
    expect(Object.fromEntries(lessons.map((lesson) => [lesson.id, itemCount(lesson)]))).toEqual(
      counts.lessonItems,
    );
    expect(lessons.reduce((sum, lesson) => sum + itemCount(lesson), 0)).toBe(counts.items);
    // Every lesson a unit lists is in the course, in course order.
    expect(course.units.flatMap((unit) => unit.lessons)).toEqual(lessons.map(({ id }) => id));
  });

  it('has every drill entry and word', () => {
    expect(nouns()).toHaveLength(counts.nouns);
    expect(prefixVerbs()).toHaveLength(counts.prefixVerbs);
    expect(irregularVerbs()).toHaveLength(counts.irregularVerbs);
    expect(vocabulary()).toHaveLength(counts.vocabulary);
    expect(caseSentences()).toHaveLength(counts.caseSentences);
    expect(caseItemsByKey().size).toBe(counts.caseItems);
  });

  it('has the desktop’s topics', () => {
    expect(TOPICS.map(({ id, label, description }) => [id, label, description])).toEqual(
      counts.topics,
    );
  });

  it('names the units from CURRICULUM.md', () => {
    expect(course.units[0]?.title).toBe('Erste Schritte (first steps)');
    expect(course.units.every((unit) => unit.title !== unit.id)).toBe(true);
  });
});

// What the reader (components/lessons/blocks.tsx) draws.
const BLOCKS = new Set(['heading', 'paragraph', 'list', 'table', 'tip', 'quote']);
const INLINES = new Set(['emphasis', 'strong', 'break']);

/** The parts of `blocks` the reader doesn't draw. */
function undrawn(blocks: Block[]): string[] {
  const inlines = (content: Inline[]): string[] =>
    content.flatMap((inline) =>
      typeof inline === 'string'
        ? []
        : !INLINES.has(inline.type)
          ? [`inline ${inline.type}`]
          : 'content' in inline
            ? inlines(inline.content)
            : [],
    );
  return blocks.flatMap((block): string[] => {
    if (!BLOCKS.has(block.type)) return [`block ${block.type}`];
    switch (block.type) {
      case 'heading':
        return block.level < 2 || block.level > 4
          ? [`a level ${block.level} heading`]
          : inlines(block.content);
      case 'paragraph':
        return inlines(block.content);
      case 'list':
        return block.items.flatMap(undrawn);
      case 'table':
        return [...block.header, ...block.rows.flat()].flatMap(inlines);
      case 'tip':
      case 'quote':
        return undrawn(block.content);
    }
  });
}

describe('every lesson', () => {
  it('uses only the Markdown the app draws', () => {
    const problems = course.lessons.flatMap((lesson: Lesson) => {
      try {
        const texts = lesson.exercises.flatMap((group) => group.text ?? []);
        const hints = lesson.exercises
          .flatMap((group) => group.items)
          .flatMap((item) => (item.type === 'typed' && item.hint ? item.hint : []));
        return undrawn([...lesson.body, ...texts, { type: 'paragraph', content: hints }]).map(
          (part) => `${lesson.id}: ${part}`,
        );
      } catch (err) {
        return [(err as Error).message];
      }
    });
    expect(problems).toEqual([]);
  });

  it('parses its body and exercises only when read', () => {
    // A fresh copy of a lesson, read through its getters twice: parsed once, then kept.
    const [unit] = lessonUnits();
    const source = unit?.lessons[0];
    if (!unit || !source) throw new Error('no lessons');
    const lesson = toLesson(unit.id, source);
    expect(lesson.body).toBe(lesson.body);
    expect(lesson.exercises).toBe(lesson.exercises);
  });

  it('counts its exercises from their lines as parsing them does', () => {
    // The list and the reader count without parsing (`countExercises`): the same numbers.
    const counted = course.lessons.map((lesson) => [
      lesson.id,
      groupCount(lesson),
      itemCount(lesson),
      reviewItemCount(lesson),
    ]);
    const parsed = course.lessons.map(({ id, exercises }) => [
      id,
      exercises.length,
      exercises.reduce((sum, group) => sum + group.items.length, 0),
      exercises.reduce(
        (sum, group) => sum + (group.kind === 'zuordnen' ? 1 : group.items.length),
        0,
      ),
    ]);
    expect(counted).toEqual(parsed);
  });
});
