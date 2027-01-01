// The content in content/, read straight from its files, as the desktop's `content` crate reads
// them: the lessons (front matter only, until one is opened; see lib/course), the drills' TOML,
// and the vocabulary from the lessons' Wortschatz tables. Each is read once, when first asked for.
// lib/course and lib/drills turn them into what the screens use.

import casesToml from '../../../content/drills/cases.toml';
import irregularVerbsToml from '../../../content/drills/irregular_verbs.toml';
import nounsToml from '../../../content/drills/nouns.toml';
import prefixVerbsToml from '../../../content/drills/prefix_verbs.toml';
import curriculum from '../../../content/lessons/CURRICULUM.md';

import type { CaseSentence, IrregularVerb, Noun, PrefixVerb, Word } from '@/lib/drills/types';

import { parseCaseSentences, parseIrregularVerbs, parseNouns, parsePrefixVerbs } from './drills';
// Through the alias, which Jest maps to its own version.
import { lessonFiles } from '@/lib/content/files';
import { load, type Unit } from './lessons';
import { fromLessons } from './vocabulary';

export { TOPICS } from './topics';

const once = <T>(read: () => T): (() => T) => {
  let value: T | undefined;
  return () => (value ??= read());
};

/** The lessons, grouped into units, in course order. */
export const lessonUnits: () => Unit[] = once(() => load(lessonFiles(), curriculum));

export const nouns: () => Noun[] = once(() => parseNouns(nounsToml));
export const prefixVerbs: () => PrefixVerb[] = once(() => parsePrefixVerbs(prefixVerbsToml));
export const irregularVerbs: () => IrregularVerb[] = once(() =>
  parseIrregularVerbs(irregularVerbsToml),
);

export const caseSentences: () => CaseSentence[] = once(() => parseCaseSentences(casesToml));

/** The vocabulary drills' words, from every lesson's Wortschatz tables. */
export const vocabulary: () => Word[] = once(() => fromLessons(lessonUnits(), nouns()));
