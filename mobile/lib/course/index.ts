import type { Language } from '@/lib/language';

import { counts, course } from './content';
import type { ExerciseGroup, ExerciseKind, Lesson, LessonKind, Level, Unit } from './types';

export { course };
export type * from './types';

const LESSONS = new Map(course.lessons.map((lesson) => [lesson.id, lesson]));

/** The lesson with this id (its progress key), if the course has it. */
export function lessonById(id: string): Lesson | undefined {
  return LESSONS.get(id);
}

/** A unit's lessons, in order. */
export function unitLessons(unit: Unit): Lesson[] {
  return unit.lessons.flatMap((id) => LESSONS.get(id) ?? []);
}

export function unitById(id: string): Unit | undefined {
  return course.units.find((unit) => unit.id === id);
}

const KIND_LABELS: Record<LessonKind, string> = {
  grammar: 'Grammar',
  vocabulary: 'Vocabulary',
  conversation: 'Conversation',
};

export function kindLabel(kind: LessonKind): string {
  return KIND_LABELS[kind];
}

const EXERCISE_NAMES: Record<ExerciseKind, string> = {
  luecke: 'Lücke',
  auswahl: 'Auswahl',
  uebersetze: 'Übersetze',
  ordne: 'Ordne',
  umformen: 'Umformen',
  konjugiere: 'Konjugiere',
  zuordnen: 'Zuordnen',
  lesen: 'Lesen',
};

/** The exercise type's name, as the lessons' headings write it. */
export function exerciseName(kind: ExerciseKind): string {
  return EXERCISE_NAMES[kind];
}

/**
 * The language a group's typed answers are in: German, but for an Übersetze group the one its
 * heading translates into ("Translate into German"). Lesen questions in English are still
 * answered in German.
 */
export function answerLanguage(group: ExerciseGroup): Language {
  return (group.kind === 'uebersetze' && translationTarget(group.instructions)) || 'de';
}

/** The language an Übersetze heading translates into, or `null` if it names neither. */
export function translationTarget(instructions: string): Language | null {
  const target = /\binto (German|English)\b/i.exec(instructions)?.[1]?.toLowerCase();
  return target === 'german' ? 'de' : target === 'english' ? 'en' : null;
}

/** `"01-erste-schritte"` → `"Unit 01"`. */
export function unitNumber(unit: Unit): string {
  return `Unit ${unit.id.split('-')[0]}`;
}

/** `"Erste Schritte (first steps)"` → `"Erste Schritte"`. */
export function shortTitle(unit: Unit): string {
  return (unit.title.split(' (')[0] ?? unit.title).trim();
}

const LEVELS: readonly Level[] = ['A1', 'A2', 'B1', 'B2', 'C1'];

/** `"A1"` or `"A1–A2"` for the levels a unit's lessons span. */
export function levelRange(unit: Unit): string | undefined {
  const levels = unitLessons(unit).map((lesson) => LEVELS.indexOf(lesson.level));
  if (levels.length === 0) return undefined;
  const [min, max] = [LEVELS[Math.min(...levels)], LEVELS[Math.max(...levels)]];
  return min === max ? min : `${min}–${max}`;
}

/** `"01-erste-schritte/03-pronomen-und-sein"` → `"03"`, the lesson's number in its unit. */
export function lessonNumber(lesson: Lesson): string {
  return lesson.id.split('/').pop()?.split('-')[0] ?? '';
}

/** The lesson's exercise items. Cheap: the lesson list shows it on every row. */
export function itemCount(lesson: Lesson): number {
  return (
    counts(lesson)?.items ?? lesson.exercises.reduce((sum, group) => sum + group.items.length, 0)
  );
}

/** The lesson's exercise groups, without parsing them. */
export function groupCount(lesson: Lesson): number {
  return counts(lesson)?.groups ?? lesson.exercises.length;
}

/** The lesson's review items (see lib/course/review.ts): a `Zuordnen` group counts once. */
export function reviewItemCount(lesson: Lesson): number {
  return (
    counts(lesson)?.review ??
    lesson.exercises.reduce(
      (sum, group) => sum + (group.kind === 'zuordnen' ? 1 : group.items.length),
      0,
    )
  );
}

/** The lesson after this one in course order, crossing into the next unit. */
export function nextLesson(id: string): Lesson | undefined {
  const lessons = course.lessons;
  const index = lessons.findIndex((lesson) => lesson.id === id);
  return index < 0 ? undefined : lessons[index + 1];
}
