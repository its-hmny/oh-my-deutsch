// The lessons in content/lessons/, parsed as the desktop parses them: a port of
// content/src/lessons.rs (`load`, `parse_lesson`, `parse_exercises`), with its names in camelCase
// and its error messages. The format is specified in content/lessons/README.md; both apps run the
// cases in helpers/parity/lessons/.
//
// Each lesson is TOML front matter, a free-form Markdown body, and an `## Übungen` section of
// exercise groups. Its Markdown stays text here, as on the desktop; lib/course turns it into
// blocks when a lesson is opened.

import { parse as parseToml } from 'smol-toml';

import type { ExerciseKind, LessonKind, Level } from '@/lib/course/types';

const EXERCISES_HEADING = '## Übungen';

/** A themed group of lessons, e.g. `01 · Erste Schritte`. */
export type Unit = {
  /** Directory name, e.g. `"01-erste-schritte"`. */
  id: string;
  /** Title from `CURRICULUM.md`, e.g. `"Erste Schritte (first steps)"`. */
  title: string;
  lessons: Lesson[];
};

/** A lesson's front matter, its body and its exercises, still as written. */
export type Lesson = {
  /** `"<unit dir>/<file stem>"`, e.g. `"01-erste-schritte/03-pronomen-und-sein"`: its progress key. */
  id: string;
  title: string;
  level: Level;
  kind: LessonKind;
  /** The vocabulary topic of its Wortschatz words. */
  topic: string | null;
  summary: string;
  /** Markdown shown to the learner (everything before `## Übungen`). */
  body: string;
  /** Everything after `## Übungen`, for {@link parseExercises}. */
  exercises: string;
};

export type ExerciseGroup = {
  kind: ExerciseKind;
  /** Heading text after the colon, e.g. `"Fill in the verb"` or `"sein (Präsens)"`. */
  instructions: string;
  /** Blockquote text before the items (the reading text for `Lesen`), one line per `>` line. */
  text: string | null;
  items: Item[];
};

export type Item =
  /** A typed answer. `prompt` has any trailing `(hint)` removed. */
  | { type: 'typed'; prompt: string; hint: string | null; accepted: string[] }
  | { type: 'choice'; prompt: string; options: string[]; correct: number }
  | { type: 'trueFalse'; prompt: string; answer: boolean }
  | { type: 'pair'; left: string; right: string };

const KINDS: Readonly<Record<string, ExerciseKind>> = {
  Lücke: 'luecke',
  Auswahl: 'auswahl',
  Übersetze: 'uebersetze',
  Ordne: 'ordne',
  Umformen: 'umformen',
  Konjugiere: 'konjugiere',
  Zuordnen: 'zuordnen',
  Lesen: 'lesen',
};

/** The exercise type's name, as the headings write it. */
export const exerciseName = (kind: ExerciseKind): string =>
  Object.keys(KINDS).find((name) => KINDS[name] === kind) ?? kind;

const LEVELS: readonly string[] = ['A1', 'A2', 'B1', 'B2', 'C1'];
const LESSON_KINDS: readonly string[] = ['grammar', 'vocabulary', 'conversation'];

/**
 * Every lesson, grouped into units in directory order. `files` are the lesson files as
 * `[path, source]`, the path relative to content/lessons/, e.g. `"04-essen/01-lebensmittel.md"`;
 * `curriculum` is `CURRICULUM.md`, for the units' titles.
 */
export function load(files: readonly (readonly [string, string])[], curriculum: string): Unit[] {
  const titles = parseUnitTitles(curriculum);
  const units = new Map<string, Unit>();
  for (const [path, source] of files) {
    // A unit's own files: content/lessons/<unit>/<lesson>.md.
    const [id, file, ...deeper] = path.split('/');
    if (id === undefined || file === undefined || deeper.length > 0 || !file.endsWith('.md')) {
      continue;
    }
    let unit = units.get(id);
    if (!unit) {
      const number = id.split('-')[0];
      unit = { id, title: titles.get(number ?? '') ?? id, lessons: [] };
      units.set(id, unit);
    }
    try {
      unit.lessons.push(parseLesson(`${id}/${file.slice(0, -'.md'.length)}`, source));
    } catch (err) {
      throw new Error(`content/lessons/${path}: ${(err as Error).message}`);
    }
  }
  const byId = (a: { id: string }, b: { id: string }) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
  for (const unit of units.values()) unit.lessons.sort(byId);
  return [...units.values()].sort(byId);
}

/** `"01"` → `"Erste Schritte (first steps)"`, from `### 01 · Erste Schritte (first steps)`. */
function parseUnitTitles(curriculum: string): Map<string, string> {
  const titles = new Map<string, string>();
  for (const line of curriculum.split('\n')) {
    const rest = line.replace(/\r$/, '');
    if (!rest.startsWith('### ')) continue;
    const [number, title] = splitOnce(rest.slice(4), ' · ') ?? [];
    if (number !== undefined && title !== undefined && !titles.has(number.trim())) {
      titles.set(number.trim(), title.trim());
    }
  }
  return titles;
}

/** A lesson's front matter, with its body and exercises split off but not parsed. */
export function parseLesson(id: string, source: string): Lesson {
  source = source.replaceAll('\r\n', '\n');
  if (!source.startsWith('+++\n')) throw new Error('missing `+++` front matter');
  const [front, rest] = splitOnce(source.slice(4), '\n+++\n') ?? [];
  if (front === undefined || rest === undefined) {
    throw new Error('unterminated `+++` front matter');
  }
  const meta = frontMatter(front);

  const pos = rest.indexOf(`\n${EXERCISES_HEADING}`);
  const [body, exercises] =
    pos < 0 ? [rest, ''] : [rest.slice(0, pos), rest.slice(pos + 1 + EXERCISES_HEADING.length)];
  return { id, ...meta, body: body.trim(), exercises };
}

function frontMatter(source: string): Omit<Lesson, 'id' | 'body' | 'exercises'> {
  let table: Record<string, unknown>;
  try {
    table = parseToml(source);
  } catch (err) {
    throw new Error(`front matter: ${(err as Error).message}`);
  }
  const string = (key: string, optional = false): string | null => {
    const value = table[key];
    if (typeof value === 'string') return value;
    if (value === undefined && optional) return null;
    throw new Error(
      `front matter: \`${key}\` ${value === undefined ? 'is missing' : 'must be a string'}`,
    );
  };
  const oneOf = <T extends string>(key: string, values: readonly string[]): T => {
    const value = string(key) as string;
    if (!values.includes(value)) {
      throw new Error(
        `front matter: unknown ${key} \`${value}\`, expected one of ${values.join(', ')}`,
      );
    }
    return value as T;
  };
  return {
    title: string('title') as string,
    level: oneOf<Level>('level', LEVELS),
    kind: oneOf<LessonKind>('kind', LESSON_KINDS),
    topic: string('topic', true),
    summary: string('summary') as string,
  };
}

/** How many exercise groups and items a lesson has; `review` counts a `Zuordnen` group once. */
export type ExerciseCounts = { groups: number; items: number; review: number };

/**
 * What {@link parseExercises} would count, from the lines alone, without parsing the items: for the
 * lesson list and the reader, which show the numbers before the exercises are opened. It doesn't
 * check the exercises; the content tests parse every lesson and compare.
 */
export function countExercises(source: string): ExerciseCounts {
  const counts: ExerciseCounts = { groups: 0, items: 0, review: 0 };
  let matching = false;
  for (const raw of source.split('\n')) {
    const line = raw.trim();
    if (line.startsWith('### ')) {
      counts.groups += 1;
      matching = KINDS[(line.slice(4).split(':')[0] ?? '').trim()] === 'zuordnen';
      if (matching) counts.review += 1;
    } else if (line !== '' && !line.startsWith('>') && counts.groups > 0) {
      counts.items += 1;
      if (!matching) counts.review += 1;
    }
  }
  return counts;
}

/** The exercise groups of a lesson's {@link Lesson.exercises}. */
export function parseExercises(source: string): ExerciseGroup[] {
  const groups: ExerciseGroup[] = [];
  source.split('\n').forEach((raw, index) => {
    const line = raw.trim();
    const context = (err: string) => new Error(`exercises line ${index + 1}: ${err}`);

    if (line.startsWith('### ')) {
      const heading = line.slice(4);
      const [name, instructions] = splitOnce(heading, ':') ?? [heading, ''];
      const kind = KINDS[name.trim()];
      if (kind === undefined) throw context(`unknown exercise type \`${name.trim()}\``);
      groups.push({ kind, instructions: instructions.trim(), text: null, items: [] });
      return;
    }

    if (line === '') return;
    const group = groups.at(-1);
    if (!group) throw context('content before the first `###` group');

    if (line.startsWith('>')) {
      const quote = line.slice(1).trim();
      group.text = group.text ? `${group.text}\n${quote}` : quote;
      return;
    }
    const item = stripListNumber(line);
    if (item === null) throw context(`expected \`1. prompt → answer\`, got \`${line}\``);
    try {
      group.items.push(parseItem(group.kind, item));
    } catch (err) {
      throw context((err as Error).message);
    }
  });

  const empty = groups.find((group) => group.items.length === 0);
  if (empty) {
    throw new Error(
      `exercise group \`${exerciseName(empty.kind)}: ${empty.instructions}\` has no items`,
    );
  }
  return groups;
}

/** `"12. foo"` → `"foo"`. */
function stripListNumber(line: string): string | null {
  const [number, rest] = splitOnce(line, '. ') ?? [];
  return number !== undefined && rest !== undefined && /^[0-9]*$/.test(number) ? rest.trim() : null;
}

function parseItem(kind: ExerciseKind, item: string): Item {
  if (kind === 'zuordnen') {
    const [left, right] = splitOnce(item, ' = ') ?? [];
    if (left === undefined || right === undefined) throw new Error('expected `left = right`');
    return { type: 'pair', left: left.trim(), right: right.trim() };
  }

  const split = rsplitOnce(item, '→') ?? rsplitOnce(item, '->');
  if (!split) throw new Error('expected `prompt → answer`');
  const prompt = split[0].trim();
  const answer = split[1].trim();

  if (answer.includes('**')) {
    const options = answer.split(' / ').map((option) => option.trim());
    const correct = options.findIndex((option) => option.startsWith('**') && option.endsWith('**'));
    if (correct < 0) throw new Error('no **bold** correct option');
    return {
      type: 'choice',
      prompt,
      options: options.map((option) => option.replace(/^\*+|\*+$/g, '').trim()),
      correct,
    };
  }
  if (kind === 'auswahl') throw new Error('`Auswahl` items need a **bold** correct option');

  if (kind === 'lesen' && (answer === 'richtig' || answer === 'falsch')) {
    return { type: 'trueFalse', prompt, answer: answer === 'richtig' };
  }

  const [text, hint] = splitHint(prompt);
  const accepted = answer
    .split(' | ')
    .map((accepted) => accepted.trim())
    .filter((accepted) => accepted !== '');
  if (accepted.length === 0) throw new Error('empty answer');
  return { type: 'typed', prompt: text, hint, accepted };
}

/** `"Du ___ Deutsch. (sprechen)"` → `["Du ___ Deutsch.", "sprechen"]`. */
function splitHint(prompt: string): [string, string | null] {
  if (prompt.endsWith(')')) {
    const inner = prompt.slice(0, -1);
    const open = inner.lastIndexOf('(');
    if (open >= 0) {
      const hint = inner.slice(open + 1).trim();
      if (hint !== '') return [inner.slice(0, open).trim(), hint];
    }
  }
  return [prompt, null];
}

/** Rust's `str::split_once`. */
function splitOnce(text: string, separator: string): [string, string] | null {
  const at = text.indexOf(separator);
  return at < 0 ? null : [text.slice(0, at), text.slice(at + separator.length)];
}

/** Rust's `str::rsplit_once`. */
function rsplitOnce(text: string, separator: string): [string, string] | null {
  const at = text.lastIndexOf(separator);
  return at < 0 ? null : [text.slice(0, at), text.slice(at + separator.length)];
}
