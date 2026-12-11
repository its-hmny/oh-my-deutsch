// The vocabulary drills' words, read from the lessons' `## Wortschatz` tables: a port of
// content/src/vocabulary.rs, with its error messages.
//
// The table rules are in content/lessons/README.md. In short: the first column is the German word,
// `Artikel`/`Plural` make it a noun table, `English` holds the meanings, and any other column is
// shown in the details. A word listed in several lessons is one word.

import type { Article, Noun, PartOfSpeech, Word } from '@/lib/drills/types';

import type { Lesson, Unit } from './lessons';
import { TOPICS } from './topics';

const HEADING = '## Wortschatz';

const LEVELS = ['A1', 'A2', 'B1', 'B2', 'C1'] as const;

/**
 * Reads every lesson's Wortschatz tables into words, merged across lessons. `nouns` (the articles
 * drill's) gives listed nouns their topic. Throws an error listing every row that breaks the table
 * rules, one per line.
 */
export function fromLessons(units: readonly Unit[], nouns: readonly Noun[]): Word[] {
  const words: Word[] = [];
  const index = new Map<string, number>();
  const errors: string[] = [];
  for (const lesson of units.flatMap((unit) => unit.lessons)) {
    const report = (err: string) => errors.push(`content/lessons/${lesson.id}.md: ${err}`);
    for (const row of rows(lesson, report)) {
      const ix = index.get(row.key);
      if (ix === undefined) {
        index.set(row.key, words.length);
        words.push(row);
      } else {
        const err = merge(words[ix] as Word, row, lesson);
        if (err !== null) report(err);
      }
    }
  }
  if (errors.length > 0) throw new Error(errors.join('\n'));
  const byWord = new Map<string, Noun>();
  for (const noun of nouns) if (!byWord.has(noun.word)) byWord.set(noun.word, noun);
  for (const word of words) {
    const noun = word.articles.length > 0 ? byWord.get(word.key) : undefined;
    if (noun && TOPICS.some((topic) => topic.id === noun.topic)) word.topics = [noun.topic];
  }
  return words;
}

/**
 * Adds a later lesson's row for the same word. Two articles (*der/die Deutsche*) are both kept. Two
 * noun rows must agree on the plural, `–` included: the error, if they don't.
 */
function merge(word: Word, row: Word, lesson: Lesson): string | null {
  if (
    word.part === 'noun' &&
    row.part === 'noun' &&
    (word.plural !== row.plural || word.pluralOnly !== row.pluralOnly)
  ) {
    const show = (word: Word) => (word.pluralOnly ? '(nur Plural)' : (word.plural ?? '–'));
    return `${row.key} has the plural ${show(row)}, but ${show(word)} in ${word.lessons.join(', ')}`;
  }
  const add = <T>(into: T[], items: readonly T[]) => {
    for (const item of items) if (!into.includes(item)) into.push(item);
  };
  add(word.articles, row.articles);
  word.plural ??= row.plural;
  word.pluralOnly ||= row.pluralOnly;
  if (row.part === 'noun') word.part = 'noun';
  add(word.meanings, row.meanings);
  add(word.alternatives, row.alternatives);
  add(word.glosses, row.glosses);
  word.note ??= row.note;
  if (LEVELS.indexOf(lesson.level) < LEVELS.indexOf(word.level)) word.level = lesson.level;
  add(word.lessons, [lesson.id]);
  add(word.topics, row.topics);
  return null;
}

/** The drillable rows of `lesson`'s Wortschatz section; rows that break the rules go to `report`. */
function rows(lesson: Lesson, report: (err: string) => void): Word[] {
  // The section runs from its heading to the next `## ` heading.
  const lines = lesson.body.split('\n').map((line) => line.trim());
  const start = lines.indexOf(HEADING);
  const section = start < 0 ? [] : lines.slice(start + 1);
  const end = section.findIndex((line) => line.startsWith('## '));

  let topic: string | null = null;
  if (lesson.topic !== null) {
    if (TOPICS.some((known) => known.id === lesson.topic)) topic = lesson.topic;
    else report(`unknown topic \`${lesson.topic}\``);
  }

  const words: Word[] = [];
  let header: string[] | null = null;
  for (const line of end < 0 ? section : section.slice(0, end)) {
    if (!line.startsWith('|')) {
      header = null;
      continue;
    }
    const cells = splitRow(line);
    if (cells.every((cell) => /^[-: ]*$/.test(cell))) continue;
    if (header === null) {
      header = cells;
      continue;
    }
    try {
      words.push(...rowWords(header, cells, lesson, topic));
    } catch (err) {
      report(`Wortschatz row \`${line}\`: ${(err as Error).message}`);
    }
  }
  return words;
}

function splitRow(line: string): string[] {
  const inner = line.trim().replace(/^\|+/, '').replace(/\|+$/, '');
  return inner.split('|').map((cell) => cell.trim());
}

function rowWords(
  columns: readonly string[],
  cells: readonly string[],
  lesson: Lesson,
  topic: string | null,
): Word[] {
  const cell = (header: string): string | undefined => {
    const ix = columns.indexOf(header);
    return ix < 0 ? undefined : cells[ix];
  };
  if (cells.length !== columns.length) {
    throw new Error(`${cells.length} cells for ${columns.length} columns`);
  }
  const german = stripEmphasis(cells[0] ?? '');
  // A table without an `English` column, e.g. `Kurzform | Langform`, isn't a word list.
  const englishCell = cell('English');
  if (englishCell === undefined) return [];
  const english = stripEmphasis(englishCell);
  // Gapped phrases, whole sentences and rows with no English meaning (`(softening words)`) are
  // for reading, not drilling.
  const gapped = german.includes('…') || german.includes('...') || /[?.!]$/.test(german);
  if (gapped || parseMeanings(english).length === 0) return [];

  let article: Article | null = null;
  const articleCell = cell('Artikel');
  if (articleCell !== undefined) {
    if (articleCell !== 'der' && articleCell !== 'die' && articleCell !== 'das') {
      throw new Error(`unknown article \`${articleCell}\``);
    }
    article = articleCell;
  }
  let plural: string | null = null;
  let pluralOnly = false;
  const pluralCell = cell('Plural');
  if (pluralCell === '(nur Plural)') {
    pluralOnly = true;
  } else if (
    pluralCell !== undefined &&
    pluralCell !== '–' &&
    pluralCell !== '-' &&
    pluralCell !== ''
  ) {
    if (/[()]/.test(pluralCell)) {
      throw new Error(`plural \`${pluralCell}\`: write a plural-only noun as \`(nur Plural)\``);
    }
    plural = pluralCell;
  }
  const extra = columns
    .map((column, ix) => ({ column, value: cells[ix] ?? '' }))
    .slice(1)
    .filter(
      ({ column, value }) =>
        column !== 'Artikel' && column !== 'Plural' && column !== 'English' && value !== '',
    )
    .map(({ column, value }) => ({ column, value: stripEmphasis(value) }));

  // `hell / dunkel | bright / dark` is two words.
  const germanParts = german.split(' / ');
  const englishParts = english.split(' / ');
  let pairs: [string, string][];
  if (germanParts.length === 1) {
    // `big – small` or `Mr / gentleman` reads as one meaning: two words need two rows or a pair.
    if (englishParts.length > 1 || english.includes(' – ')) {
      throw new Error(
        `\`${english}\` looks like two meanings: separate meanings with \`,\` or write a pair, e.g. \`hell / dunkel | bright / dark\``,
      );
    }
    pairs = [[german, english]];
  } else if (germanParts.length === englishParts.length && article === null) {
    pairs = germanParts.map((part, ix) => [part, englishParts[ix] ?? '']);
  } else {
    throw new Error(
      'a ` / ` pair needs as many English parts, e.g. `hell / dunkel | bright / dark`',
    );
  }

  return pairs.map(([german, english]) => {
    const [key, alternatives, note] = parseGerman(german);
    const meanings = parseMeanings(english);
    if (meanings.length === 0) {
      throw new Error(`\`${english}\` has no English meaning outside parentheses`);
    }
    const part: PartOfSpeech =
      article !== null ? 'noun' : meanings[0]?.startsWith('to ') ? 'verb' : 'other';
    return {
      key,
      alternatives,
      articles: article === null ? [] : [article],
      plural,
      pluralOnly,
      glosses: [english.trim()],
      meanings,
      note,
      extra: extra.map((entry) => ({ ...entry })),
      part,
      level: lesson.level,
      lessons: [lesson.id],
      topics: topic === null ? [] : [topic],
    };
  });
}

/**
 * Splits `tragen (du trägst, er trägt)` into the answer and its note, and `gern (oder gerne)` into
 * the answer and its alternatives.
 */
function parseGerman(cell: string): [string, string[], string | null] {
  let rest = cell.trim();
  const notes: string[] = [];
  const alternatives: string[] = [];

  // Peel trailing `(…)` groups and a trailing `+ Dativ` off the end, in any order.
  for (;;) {
    const open = rest.lastIndexOf(' (');
    const plus = rest.lastIndexOf(' + ');
    if (open >= 0 && rest.endsWith(')') && rest.length >= open + 3) {
      const inner = rest.slice(open + 2, -1);
      if (inner.startsWith('oder ')) {
        alternatives.unshift(
          ...inner
            .slice('oder '.length)
            .split(', ')
            .map((other) => other.trim()),
        );
      } else {
        notes.unshift(inner.trim());
      }
      rest = rest.slice(0, open).trim();
    } else if (plus >= 0 && !/[()]/.test(rest.slice(plus))) {
      notes.unshift(rest.slice(plus + 1).trim());
      rest = rest.slice(0, plus).trim();
    } else {
      break;
    }
  }

  if (rest === '' || /[,;()/]/.test(rest)) {
    throw new Error(
      `\`${rest}\` isn't one word: write one word per row, alternatives as \`(oder …)\` and notes in a trailing \`(…)\``,
    );
  }
  return [rest, alternatives, notes.length > 0 ? notes.join('; ') : null];
}

/** The accepted meanings of an English cell: split at `,` and `;`, without parentheses. */
export function parseMeanings(cell: string): string[] {
  let plain = '';
  let depth = 0;
  for (const c of cell) {
    if (c === '(') depth += 1;
    else if (c === ')') depth -= 1;
    else if (depth === 0) plain += c;
  }
  return plain
    .split(/[,;]/)
    .map((meaning) =>
      meaning
        .split(/\s+/)
        .filter((part) => part !== '')
        .join(' '),
    )
    .filter((meaning) => meaning !== '' && !meaning.includes('=') && !meaning.includes('…'));
}

function stripEmphasis(cell: string): string {
  return cell.replaceAll('*', '').trim();
}
