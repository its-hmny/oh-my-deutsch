import { lessonUnits } from '@/lib/content';
import {
  countExercises,
  parseExercises,
  type ExerciseCounts,
  type Lesson as Source,
} from '@/lib/content/lessons';
import { blocks, hint } from '@/lib/content/markdown';

import type { Course, ExerciseGroup, Item, Lesson } from './types';

// Each lesson's exercise counts, which need only its exercises' lines (see `countExercises`).
const COUNTS = new WeakMap<Lesson, () => ExerciseCounts>();

/**
 * The course, from the lesson files in content/lessons/: the one place that knows their shape.
 * The list needs only each lesson's front matter, so a lesson's body and exercises are parsed when
 * they're first read, in an open lesson, and kept. Counting its items doesn't parse them.
 */
export const course: Course = (() => {
  const units = lessonUnits();
  return {
    units: units.map(({ id, title, lessons }) => ({
      id,
      title,
      lessons: lessons.map((lesson) => lesson.id),
    })),
    lessons: units.flatMap((unit) => unit.lessons.map((lesson) => toLesson(unit.id, lesson))),
  };
})();

/** A lesson as the app has it, with its body and exercises parsed on first use. */
export function toLesson(unit: string, source: Source): Lesson {
  const { id, title, level, kind, summary } = source;
  const parse = <T>(what: () => T): (() => T) => {
    let value: T | undefined;
    return () => {
      try {
        return (value ??= what());
      } catch (err) {
        throw new Error(`content/lessons/${id}.md: ${(err as Error).message}`);
      }
    };
  };
  const body = parse(() => blocks(source.body));
  const groups = parse(() => parseExercises(source.exercises));
  const exercises = parse(() => groups().map(toGroup));
  const lesson: Lesson = {
    id,
    unit,
    title,
    level,
    kind,
    summary,
    get body() {
      return body();
    },
    get exercises() {
      return exercises();
    },
  };
  COUNTS.set(
    lesson,
    parse(() => countExercises(source.exercises)),
  );
  return lesson;
}

/** The lesson's exercise counts, without parsing the exercises; for a lesson read here. */
export function counts(lesson: Lesson): ExerciseCounts | undefined {
  return COUNTS.get(lesson)?.();
}

function toGroup(group: ReturnType<typeof parseExercises>[number], ix: number): ExerciseGroup {
  try {
    return {
      kind: group.kind,
      instructions: group.instructions,
      text: group.text === null ? null : blocks(readingMarkdown(group.text)),
      items: group.items.map((item): Item =>
        item.type === 'typed'
          ? { ...item, hint: item.hint === null ? null : hint(item.hint) }
          : item,
      ),
    };
  } catch (err) {
    throw new Error(`exercise group ${ix + 1}: ${(err as Error).message}`);
  }
}

/**
 * A `Lesen` text as Markdown to draw, as the desktop's `lessons::reading_markdown`: a line that
 * starts a dialogue turn (`**Name:** …`) gets a hard break before it, so a dialogue reads one turn
 * per line. Any other line wraps on like a Markdown paragraph.
 */
export function readingMarkdown(text: string): string {
  const lines = text.split('\n').map((line) => line.trimEnd());
  return lines
    .map((line, ix) => {
      if (ix === 0) return line;
      const previous = lines[ix - 1]!;
      return (previous !== '' && startsTurn(line) ? '  \n' : '\n') + line;
    })
    .join('');
}

/** Whether `line` starts a dialogue turn: `**Name:**` at its start. */
function startsTurn(line: string): boolean {
  if (!line.startsWith('**')) return false;
  const end = line.indexOf('**', 2);
  return end >= 0 && line.slice(2, end).endsWith(':');
}
