/**
 * The drills' content as the app uses it: nouns, prefix verbs, irregular verbs, vocabulary, the
 * cases drill's sentences and topics. The drill logic and screens depend on these types only, not on where the content comes
 * from; `content.ts` is the one file that reads it. The lessons come from `lib/course`.
 *
 * They mirror the desktop's `content` crate (content/src/lib.rs and vocabulary.rs), in camelCase.
 */

import type { Level } from '@/lib/course/types';

export type { Level };

/** Every level, in order, as the desktop's `Level::ALL`. */
export const LEVELS: readonly Level[] = ['A1', 'A2', 'B1', 'B2', 'C1'];

/** Compares two levels the way the desktop's `Level` orders them: negative when `a` is lower. */
export function compareLevels(a: Level, b: Level): number {
  return LEVELS.indexOf(a) - LEVELS.indexOf(b);
}

export type Article = 'der' | 'die' | 'das';

/** A noun of the Articles drill. `word` is the item key. */
export type Noun = {
  /** Singular, capitalised, without article. */
  word: string;
  article: Article;
  /** Without article; its article is always `die`. `null` when there's none in common use. */
  plural: string | null;
  en: string;
  /** One of the {@link Topic} ids. */
  topic: string;
  level: Level;
  /** Only where a gender rule applies, e.g. "ends in -e but masculine". */
  hint: string | null;
  /** Short, stable name of the rule in `hint`, e.g. `"-ung"`. */
  rule: string | null;
};

/** A verb of the Prefix verbs drill. `verb` is the item key. */
export type PrefixVerb = {
  /** May carry a disambiguator, e.g. `"umfahren (trennbar)"`. */
  verb: string;
  base: string;
  prefix: string;
  separable: boolean;
  /** Accepted English answers, most common first, each `"to …"`. */
  meanings: string[];
  exampleDe: string;
  exampleEn: string;
  level: Level;
};

export type VerbKind = 'strong' | 'mixed' | 'modal' | 'irregular';

export type Auxiliary = 'haben' | 'sein' | 'both';

/** A verb of the Irregular verbs drill. `infinitive` is the item key. */
export type IrregularVerb = {
  infinitive: string;
  en: string;
  kind: VerbKind;
  /** Stem vowels, e.g. `"ei–ie–ie"`; strong verbs only. */
  ablaut: string | null;
  /** The er/sie/es form. */
  praeteritum: string;
  /** Without auxiliary. */
  partizip2: string;
  auxiliary: Auxiliary;
  present3sg: string;
  level: Level;
  altPraeteritum: string[];
  altPartizip2: string[];
  /** A usage note, e.g. when the auxiliary changes with meaning. */
  note: string | null;
};

export type PartOfSpeech = 'noun' | 'verb' | 'other';

/** A word of the vocabulary drills, from the lessons' Wortschatz tables. `key` is the item key. */
export type Word = {
  /** The German answer, e.g. `"Hund"` or `"tragen"`. */
  key: string;
  /** Other accepted German answers. */
  alternatives: string[];
  /** Nouns only, usually one; `der`, `die` for *Deutsche*. */
  articles: Article[];
  /** Without article. */
  plural: string | null;
  /** A plural-only noun, such as *Leute*: `key` is the plural. */
  pluralOnly: boolean;
  /** The English cells as the lessons write them; the first is the English → German prompt. */
  glosses: string[];
  /** Accepted English answers, main one first. */
  meanings: string[];
  /** Forms or usage, e.g. `"du trägst, er trägt"`. */
  note: string | null;
  /** Other columns of the row, e.g. `{ column: "Gegenteil", value: "klein" }`. */
  extra: { column: string; value: string }[];
  part: PartOfSpeech;
  /** The lowest level of the lessons that list it. */
  level: Level;
  /** Ids of the lessons that list it, in course order. */
  lessons: string[];
  /** Ids of {@link Topic}s. */
  topics: string[];
};

/** A vocabulary topic that nouns and words belong to. */
export type Topic = {
  id: string;
  label: string;
  /** What it covers, e.g. `"family, friends, people"`. */
  description: string;
};

/** Why a noun takes its case, as `content/drills/cases.toml` names it. */
export type Trigger =
  | 'subject'
  | 'predicate'
  | 'object'
  | 'dative-verb'
  | 'indirect-object'
  | 'akk-prep'
  | 'dat-prep'
  | 'wo'
  | 'wohin'
  | 'gen-prep'
  | 'genitive';

/** A sentence of the Cases drill; with each of its cues, one item (see lib/drills/cases.ts). */
export type CaseSentence = {
  /** The sentence with one gap, `___`, followed by the noun as it appears in the sentence. */
  text: string;
  /** The noun's `word` in nouns.toml, which gives its gender. */
  noun: string;
  trigger: Trigger;
  /** The preposition, for the preposition triggers. */
  prep: string | null;
  /** The infinitive behind the case: *sehen*, *helfen*, *stehen*. */
  verb: string | null;
  /** The cue words the sentence reads naturally with. */
  cues: string[];
  number: 'singular' | 'plural';
  en: string;
  level: Level;
};

/** Everything the drills draw on. */
export type DrillContent = {
  nouns: Noun[];
  prefixVerbs: PrefixVerb[];
  irregularVerbs: IrregularVerb[];
  vocabulary: Word[];
  caseSentences: CaseSentence[];
  /** In the desktop's order (`content::TOPICS`). */
  topics: Topic[];
};
