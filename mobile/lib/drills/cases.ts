// The cases drill's grammar and items: the declension table, the cue words, the triggers, and the
// items (a sentence with one of its cues). A port of the desktop's content/src/cases.rs; both run
// helpers/parity/cases.json. The content never writes a declined form: the trigger gives the
// case, the noun the gender, and `form` the word. See docs/design/cases.md.

import type { Article, CaseSentence, Noun, Trigger } from './types';

/** The four cases, in the grid's row order. */
export type Case = 'nom' | 'akk' | 'dat' | 'gen';
export const CASES: readonly Case[] = ['nom', 'akk', 'dat', 'gen'];

/** "Nominativ", as the lessons name it. */
export const CASE_LABELS: Readonly<Record<Case, string>> = {
  nom: 'Nominativ',
  akk: 'Akkusativ',
  dat: 'Dativ',
  gen: 'Genitiv',
};

/** "Nom", for the phone's narrow grid. */
export const CASE_SHORT: Readonly<Record<Case, string>> = {
  nom: 'Nom',
  akk: 'Akk',
  dat: 'Dat',
  gen: 'Gen',
};

/** The grid's columns: the noun's gender, or the plural. Ids as attempts store them. */
export type Gender = 'm' | 'f' | 'n' | 'pl';
export const GENDERS: readonly Gender[] = ['m', 'f', 'n', 'pl'];

/** "Maskulin", as the lessons' tables head their columns. */
export const GENDER_LABELS: Readonly<Record<Gender, string>> = {
  m: 'Maskulin',
  f: 'Feminin',
  n: 'Neutrum',
  pl: 'Plural',
};

/** "masculine", in English prose: the hint and the feedback. */
export const GENDER_ENGLISH: Readonly<Record<Gender, string>> = {
  m: 'masculine',
  f: 'feminine',
  n: 'neuter',
  pl: 'plural',
};

/** "m", for narrow places. */
export const GENDER_SHORT: Readonly<Record<Gender, string>> = { m: 'm', f: 'f', n: 'n', pl: 'Pl' };

export function genderOf(article: Article): Gender {
  return article === 'der' ? 'm' : article === 'die' ? 'f' : 'n';
}

/** A cell of the grid: what the learner answers with. */
export type Cell = { case: Case; gender: Gender };

/** `dat.m`, as attempts store it. */
export function cellId(cell: Cell): string {
  return `${cell.case}.${cell.gender}`;
}

export function parseCell(id: string): Cell | null {
  const [kase, gender, ...rest] = id.split('.');
  if (rest.length > 0) return null;
  const found = CASES.find((c) => c === kase);
  const column = GENDERS.find((g) => g === gender);
  return found && column ? { case: found, gender: column } : null;
}

export const sameCell = (a: Cell, b: Cell) => a.case === b.case && a.gender === b.gender;

/** The definite article, by case and column. */
const DEFINITE = [
  ['der', 'die', 'das', 'die'],
  ['den', 'die', 'das', 'die'],
  ['dem', 'der', 'dem', 'den'],
  ['des', 'der', 'des', 'der'],
];

/** The endings of *ein*, *kein* and the possessives. */
const EIN_ENDINGS = [
  ['', 'e', '', 'e'],
  ['en', 'e', '', 'e'],
  ['em', 'er', 'em', 'en'],
  ['es', 'er', 'es', 'er'],
];

/** The endings of *dieser*, *jeder*, *welcher*. */
const DER_ENDINGS = [
  ['er', 'e', 'es', 'e'],
  ['en', 'e', 'es', 'e'],
  ['em', 'er', 'em', 'en'],
  ['es', 'er', 'es', 'er'],
];

/** How a cue word's forms are built. */
type Family =
  | { type: 'definite' }
  /** ein, kein, the possessives: the stem and the *ein* endings. `ein` has no plural. */
  | { type: 'ein'; stem: string; plural: boolean }
  /** dieser, jeder, welcher: the stem and the *der* endings. */
  | { type: 'der'; stem: string };

const ein = (stem: string, plural = true): Family => ({ type: 'ein', stem, plural });
const derWord = (stem: string): Family => ({ type: 'der', stem });

/** A cue word the content can use: `[cue, family, setup group]`. */
const CUES: readonly (readonly [string, Family, string])[] = [
  ['der', { type: 'definite' }, 'der'],
  ['ein', ein('ein', false), 'ein'],
  ['kein', ein('kein'), 'kein'],
  ['mein', ein('mein'), 'possessive'],
  ['dein', ein('dein'), 'possessive'],
  ['sein', ein('sein'), 'possessive'],
  ['ihr', ein('ihr'), 'possessive'],
  ['unser', ein('unser'), 'possessive'],
  ['euer', ein('euer'), 'possessive'],
  ['Ihr', ein('Ihr'), 'possessive'],
  ['dieser', derWord('dies'), 'der-word'],
  ['jeder', derWord('jed'), 'der-word'],
  ['welcher', derWord('welch'), 'der-word'],
  ['mancher', derWord('manch'), 'der-word'],
];

/** The setup's groups of cue words: `[id, label]`. */
export const CUE_GROUPS: readonly (readonly [string, string])[] = [
  ['der', 'der'],
  ['ein', 'ein'],
  ['kein', 'kein'],
  ['possessive', 'Possessives'],
  ['der-word', 'dieser, jeder …'],
];

/** The setup group of `cue`, one of {@link CUE_GROUPS}. */
export function cueGroup(cue: string): string | null {
  return CUES.find(([id]) => id === cue)?.[2] ?? null;
}

/** `cue` declined for `kase` and `gender`, or `null` where it has no form (*ein* in the plural). */
export function form(cue: string, kase: Case, gender: Gender): string | null {
  const family = CUES.find(([id]) => id === cue)?.[1];
  if (!family) return null;
  const [row, column] = [CASES.indexOf(kase), GENDERS.indexOf(gender)];
  switch (family.type) {
    case 'definite':
      return DEFINITE[row]![column]!;
    case 'ein': {
      if (!family.plural && gender === 'pl') return null;
      const ending = EIN_ENDINGS[row]![column]!;
      // euer drops its e before an ending: eure, eurem.
      const stem = family.stem === 'euer' && ending !== '' ? 'eur' : family.stem;
      return `${stem}${ending}`;
    }
    case 'der':
      return `${family.stem}${DER_ENDINGS[row]![column]!}`;
  }
}

/** Each trigger's case. */
export const TRIGGER_CASES: Readonly<Record<Trigger, Case>> = {
  subject: 'nom',
  predicate: 'nom',
  object: 'akk',
  'akk-prep': 'akk',
  wohin: 'akk',
  'dative-verb': 'dat',
  'indirect-object': 'dat',
  'dat-prep': 'dat',
  wo: 'dat',
  'gen-prep': 'gen',
  genitive: 'gen',
};

/** Each trigger's setup option, one of {@link TRIGGER_GROUPS}. */
export const TRIGGER_GROUP: Readonly<Record<Trigger, string>> = {
  subject: 'subject',
  predicate: 'subject',
  object: 'object',
  'dative-verb': 'dative',
  'indirect-object': 'dative',
  'akk-prep': 'akk-prep',
  'dat-prep': 'dat-prep',
  wo: 'two-way',
  wohin: 'two-way',
  'gen-prep': 'genitive',
  genitive: 'genitive',
};

/** The setup's groups of triggers: `[id, label]`. */
export const TRIGGER_GROUPS: readonly (readonly [string, string])[] = [
  ['subject', 'Subject'],
  ['object', 'Object'],
  ['dative', 'Dativ object'],
  ['akk-prep', 'Akkusativ preposition'],
  ['dat-prep', 'Dativ preposition'],
  ['two-way', 'Two-way preposition'],
  ['genitive', 'Genitiv'],
];

/** The label of a trigger's group: "Two-way preposition". */
export function triggerGroupLabel(trigger: Trigger): string {
  return TRIGGER_GROUPS.find(([id]) => id === TRIGGER_GROUP[trigger])?.[1] ?? '';
}

const AKK_PREPOSITIONS = ['bis', 'durch', 'für', 'gegen', 'ohne', 'um'];
const DAT_PREPOSITIONS = ['aus', 'außer', 'bei', 'gegenüber', 'mit', 'nach', 'seit', 'von', 'zu'];
const TWO_WAY_PREPOSITIONS = [
  'an',
  'auf',
  'hinter',
  'in',
  'neben',
  'über',
  'unter',
  'vor',
  'zwischen',
];
const GEN_PREPOSITIONS = ['wegen', 'während', 'trotz', 'statt', 'innerhalb', 'außerhalb'];

/** The prepositions `trigger` allows, or `null` if it isn't a preposition's. */
export function prepositions(trigger: Trigger): readonly string[] | null {
  switch (trigger) {
    case 'akk-prep':
      return AKK_PREPOSITIONS;
    case 'dat-prep':
      return DAT_PREPOSITIONS;
    case 'wo':
    case 'wohin':
      return TWO_WAY_PREPOSITIONS;
    case 'gen-prep':
      return GEN_PREPOSITIONS;
    default:
      return null;
  }
}

/** The gap in a sentence's text. */
export const GAP = '___';

/** The sentence's case, from its trigger. */
export const caseOf = (sentence: CaseSentence): Case => TRIGGER_CASES[sentence.trigger];

/** The text before and after the gap. */
export function split(sentence: CaseSentence): [before: string, after: string] {
  const at = sentence.text.indexOf(GAP);
  return at < 0
    ? [sentence.text, '']
    : [sentence.text.slice(0, at), sentence.text.slice(at + GAP.length)];
}

/** The column of the answer: the noun's gender, or the plural. */
export function genderIn(sentence: CaseSentence, noun: Noun): Gender {
  return sentence.number === 'plural' ? 'pl' : genderOf(noun.article);
}

export function capitalise(text: string): string {
  const [first, ...rest] = [...text];
  return first === undefined ? '' : first.toUpperCase() + rest.join('');
}

/** The sentence with `word` in the gap, capitalised at its start. */
export function filled(sentence: CaseSentence, word: string): string {
  const [before, after] = split(sentence);
  return `${before}${before === '' ? capitalise(word) : word}${after}`;
}

/** One item of the drill: a sentence with one of its cue words. */
export type CaseItem = {
  /** The Leitner key: the sentence's text, `#`, the cue. */
  key: string;
  sentence: CaseSentence;
  cue: string;
};

/** `text#cue`, the key of a sentence with a cue. */
export const caseKey = (text: string, cue: string) => `${text}#${cue}`;

/** The items of `sentences`: each sentence with each of its cues, in file order. */
export function caseItems(sentences: readonly CaseSentence[]): CaseItem[] {
  return sentences.flatMap((sentence) =>
    sentence.cues.map((cue) => ({ key: caseKey(sentence.text, cue), sentence, cue })),
  );
}

/**
 * The other half of a wo/wohin pair: the first sentence with the same noun and preposition and
 * the opposite trigger.
 */
export function pair(
  sentences: readonly CaseSentence[],
  sentence: CaseSentence,
): CaseSentence | null {
  const other = sentence.trigger === 'wo' ? 'wohin' : sentence.trigger === 'wohin' ? 'wo' : null;
  if (!other) return null;
  return (
    sentences.find(
      (candidate) =>
        candidate.trigger === other &&
        candidate.noun === sentence.noun &&
        candidate.prep === sentence.prep,
    ) ?? null
  );
}
