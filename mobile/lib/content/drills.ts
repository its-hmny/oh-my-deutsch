// The drills' TOML files in content/drills/, read into the app's types (lib/drills/types.ts) the
// way the desktop's serde types read them (content/src/lib.rs): snake_case keys in camelCase,
// missing optional keys as `null`, missing lists as `[]`, unknown keys ignored.

import { parse } from 'smol-toml';

import type { CaseSentence, IrregularVerb, Noun, PrefixVerb } from '@/lib/drills/types';

type Table = Record<string, unknown>;

/** One entry's fields, read with checks that name the file, the entry and the key. */
function reader(file: string, entry: Table, ix: number) {
  const fail = (key: string, expected: string): never => {
    throw new Error(
      `invalid content/drills/${file}: entry ${ix + 1}: \`${key}\` must be ${expected}`,
    );
  };
  const value = (key: string) => entry[key];
  return {
    string: (key: string): string => {
      const v = value(key);
      return typeof v === 'string' ? v : fail(key, 'a string');
    },
    optional: (key: string): string | null => {
      const v = value(key);
      return v === undefined ? null : typeof v === 'string' ? v : fail(key, 'a string');
    },
    boolean: (key: string): boolean => {
      const v = value(key);
      return typeof v === 'boolean' ? v : fail(key, 'true or false');
    },
    strings: (key: string, optional = false): string[] => {
      const v = value(key);
      if (v === undefined && optional) return [];
      return Array.isArray(v) && v.every((s) => typeof s === 'string')
        ? (v as string[])
        : fail(key, 'a list of strings');
    },
    oneOf: <T extends string>(key: string, values: readonly T[]): T => {
      const v = value(key);
      return values.includes(v as T) ? (v as T) : fail(key, `one of ${values.join(', ')}`);
    },
  };
}

const LEVELS = ['A1', 'A2', 'B1', 'B2', 'C1'] as const;

/** The entries under `key` in a drill file, each read with `read`. */
function entries<T>(
  file: string,
  source: string,
  key: string,
  read: (field: ReturnType<typeof reader>) => T,
): T[] {
  let table: Table;
  try {
    table = parse(source);
  } catch (err) {
    throw new Error(`invalid content/drills/${file}: ${(err as Error).message}`);
  }
  const list = table[key];
  if (!Array.isArray(list)) throw new Error(`invalid content/drills/${file}: no \`${key}\` list`);
  return list.map((entry, ix) => read(reader(file, entry as Table, ix)));
}

/** `content/drills/nouns.toml`. */
export function parseNouns(source: string): Noun[] {
  return entries('nouns.toml', source, 'nouns', (field) => ({
    word: field.string('word'),
    article: field.oneOf('article', ['der', 'die', 'das'] as const),
    plural: field.optional('plural'),
    en: field.string('en'),
    topic: field.string('topic'),
    level: field.oneOf('level', LEVELS),
    hint: field.optional('hint'),
    rule: field.optional('rule'),
  }));
}

/** `content/drills/prefix_verbs.toml`. */
export function parsePrefixVerbs(source: string): PrefixVerb[] {
  return entries('prefix_verbs.toml', source, 'verbs', (field) => ({
    verb: field.string('verb'),
    base: field.string('base'),
    prefix: field.string('prefix'),
    separable: field.boolean('separable'),
    meanings: field.strings('meanings'),
    exampleDe: field.string('example_de'),
    exampleEn: field.string('example_en'),
    level: field.oneOf('level', LEVELS),
  }));
}

/** `content/drills/irregular_verbs.toml`. */
export function parseIrregularVerbs(source: string): IrregularVerb[] {
  return entries('irregular_verbs.toml', source, 'verbs', (field) => ({
    infinitive: field.string('infinitive'),
    en: field.string('en'),
    kind: field.oneOf('kind', ['strong', 'mixed', 'modal', 'irregular'] as const),
    ablaut: field.optional('ablaut'),
    praeteritum: field.string('praeteritum'),
    partizip2: field.string('partizip2'),
    auxiliary: field.oneOf('auxiliary', ['haben', 'sein', 'both'] as const),
    present3sg: field.string('present_3sg'),
    level: field.oneOf('level', LEVELS),
    altPraeteritum: field.strings('alt_praeteritum', true),
    altPartizip2: field.strings('alt_partizip2', true),
    note: field.optional('note'),
  }));
}

const TRIGGERS = [
  'subject',
  'predicate',
  'object',
  'dative-verb',
  'indirect-object',
  'akk-prep',
  'dat-prep',
  'wo',
  'wohin',
  'gen-prep',
  'genitive',
] as const;

/** `content/drills/cases.toml`. */
export function parseCaseSentences(source: string): CaseSentence[] {
  return entries('cases.toml', source, 'sentences', (field) => ({
    text: field.string('text'),
    noun: field.string('noun'),
    trigger: field.oneOf('trigger', TRIGGERS),
    prep: field.optional('prep'),
    verb: field.optional('verb'),
    cues: field.strings('cues'),
    number:
      field.optional('number') === null
        ? 'singular'
        : field.oneOf('number', ['singular', 'plural'] as const),
    en: field.string('en'),
    level: field.oneOf('level', LEVELS),
  }));
}
