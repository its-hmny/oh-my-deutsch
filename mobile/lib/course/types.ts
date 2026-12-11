/**
 * The course as the app uses it: units, lessons, their reading text and their exercises. The
 * screens and `lib/practice/lesson.ts` depend on these types only, not on where the course comes
 * from; `content.ts` is the one file that reads the lesson files into them.
 */

export type Level = 'A1' | 'A2' | 'B1' | 'B2' | 'C1';

/** A themed group of lessons, e.g. `01 · Erste Schritte`. */
export type Unit = {
  /** Directory name, e.g. `"01-erste-schritte"`. */
  id: string;
  /** E.g. `"Erste Schritte (first steps)"`. */
  title: string;
  /** Its lessons' ids, in order. */
  lessons: string[];
};

export type LessonKind = 'grammar' | 'vocabulary' | 'conversation';

export type Lesson = {
  /** `"<unit id>/<file stem>"`, e.g. `"01-erste-schritte/03-pronomen-und-sein"`: its progress key. */
  id: string;
  unit: string;
  title: string;
  level: Level;
  kind: LessonKind;
  summary: string;
  /** What the learner reads before the exercises. Its level-2 headings are the sections. */
  body: Block[];
  exercises: ExerciseGroup[];
};

/** A block of reading text: a lesson body, or a `Lesen` group's text. */
export type Block =
  | { type: 'heading'; level: number; content: Inline[] }
  | { type: 'paragraph'; content: Inline[] }
  | { type: 'list'; ordered: boolean; items: Block[][] }
  | { type: 'table'; header: Inline[][]; rows: Inline[][][] }
  /** A `> **Tipp:**` box, without the label. */
  | { type: 'tip'; content: Block[] }
  /** Another quoted text, such as a job ad. */
  | { type: 'quote'; content: Block[] };

/** Text inside a block: plain, or styled, or a line break. */
export type Inline =
  | string
  | { type: 'emphasis'; content: Inline[] }
  | { type: 'strong'; content: Inline[] }
  | { type: 'break' };

export type ExerciseKind =
  'luecke' | 'auswahl' | 'uebersetze' | 'ordne' | 'umformen' | 'konjugiere' | 'zuordnen' | 'lesen';

export type ExerciseGroup = {
  kind: ExerciseKind;
  /** The heading after the colon, e.g. `"Fill in the verb"` or `"sein (Präsens)"`. */
  instructions: string;
  /** The reading text of a `Lesen` group. */
  text: Block[] | null;
  items: Item[];
};

/** One question. Prompts, options and pairs are plain text. */
export type Item =
  | {
      type: 'typed';
      prompt: string;
      /** Shown after the prompt, in parentheses. */
      hint: Inline[] | null;
      /** Every correct answer, main one first; gaps of one answer are separated by `, `. */
      accepted: string[];
    }
  | { type: 'choice'; prompt: string; options: string[]; correct: number }
  | { type: 'trueFalse'; prompt: string; answer: boolean }
  | { type: 'pair'; left: string; right: string };

export type Course = {
  /** In course order. */
  units: Unit[];
  /** Every lesson, in course order. */
  lessons: Lesson[];
};
