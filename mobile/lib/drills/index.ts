// The drills: their titles, their items as the setup sees them (catalogs), and per item what a
// screen shows and how an answer is checked. The desktop keeps this in its drill views
// (desktop/src/ui/drills/); here it's plain functions, so it's tested without a screen.

import { course, lessonById } from '@/lib/course';
import {
  checkForm,
  checkMeaning,
  checkPartizip2,
  checkWord,
  type Verdict,
} from '@/lib/practice/check';
import { answerText, promptText, reviewEntries, reviewItem } from '@/lib/course/review';
import type { Language } from '@/lib/language';
import type { Drill } from '@/lib/practice/drill';
import {
  chain,
  compare,
  filledSentence,
  hint as caseHint,
  question,
  caseItemsByKey,
  reason,
} from '@/lib/practice/cases';
import { doneLessons, reviewCatalog, reviewHint } from '@/lib/practice/review';
import { loadSetup, type Catalog, type Setup } from '@/lib/practice/setup';
import type { Parts, Store } from '@/lib/store';

import {
  CASE_LABELS,
  CASES,
  caseOf,
  CUE_GROUPS,
  cueGroup,
  TRIGGER_GROUP,
  TRIGGER_GROUPS,
} from './cases';
import { drillContent } from './content';
import type {
  Article,
  Auxiliary,
  IrregularVerb,
  Level,
  Noun,
  PartOfSpeech,
  PrefixVerb,
  Word,
} from './types';

export * from './types';
export { drillContent };

/** Each drill's title, as the desktop's drill list has it. */
export const DRILL_TITLES: Readonly<Record<Drill, string>> = {
  articles: 'Articles (der/die/das)',
  prefix_verbs: 'Prefix verbs → meaning',
  irregular_verbs: 'Irregular verbs (Präteritum / Partizip II)',
  vocabulary_en_de: 'Vocabulary: English → German',
  vocabulary_de_en: 'Vocabulary: German → English',
  lesson_review: 'Lesson review (Wiederholung)',
  cases: 'Cases (Kasus)',
};

// Lookups by item key.

const byKey = <T>(items: T[], key: (item: T) => string) =>
  new Map(items.map((item) => [key(item), item]));

/** A lookup by `key`, built when first used: the content is read only once a drill needs it. */
const lookup = <T>(items: () => T[], key: (item: T) => string) => {
  let map: Map<string, T> | undefined;
  return (wanted: string): T | undefined => (map ??= byKey(items(), key)).get(wanted);
};

export const noun = lookup(
  (): Noun[] => drillContent.nouns,
  (noun) => noun.word,
);
export const prefixVerb = lookup(
  (): PrefixVerb[] => drillContent.prefixVerbs,
  (verb) => verb.verb,
);
export const irregularVerb = lookup(
  (): IrregularVerb[] => drillContent.irregularVerbs,
  (verb) => verb.infinitive,
);
export const word = lookup(
  (): Word[] => drillContent.vocabulary,
  (word) => word.key,
);

// Catalogs.

const PART_LABELS: Record<PartOfSpeech, string> = { noun: 'Nouns', verb: 'Verbs', other: 'Other' };

function topicFacet() {
  const options = drillContent.topics.map(({ id, label }) => ({ id, label }));
  return { id: 'topic', label: 'Topics', options, multiple: true };
}

function buildCatalog(drill: Drill): Catalog {
  switch (drill) {
    case 'articles':
      return {
        items: drillContent.nouns.map((noun) => ({
          key: noun.word,
          level: noun.level,
          facets: [['topic', noun.topic] as const],
        })),
        facets: [topicFacet()],
      };
    case 'prefix_verbs':
      return {
        items: drillContent.prefixVerbs.map((verb) => ({
          key: verb.verb,
          level: verb.level,
          facets: [['separable', verb.separable ? 'separable' : 'inseparable'] as const],
        })),
        facets: [
          {
            id: 'separable',
            label: 'Verbs',
            options: [
              { id: 'separable', label: 'Separable' },
              { id: 'inseparable', label: 'Inseparable' },
            ],
            multiple: false,
          },
        ],
      };
    case 'irregular_verbs':
      return {
        items: drillContent.irregularVerbs.map((verb) => ({
          key: verb.infinitive,
          level: verb.level,
          facets: [],
        })),
        facets: [],
      };
    case 'vocabulary_en_de':
    case 'vocabulary_de_en':
      return {
        items: drillContent.vocabulary.map((word) => ({
          key: word.key,
          level: word.level,
          facets: [
            ...word.topics.map((topic) => ['topic', topic] as const),
            ['part', word.part] as const,
          ],
        })),
        facets: [
          topicFacet(),
          {
            id: 'part',
            label: 'Words',
            options: (['noun', 'verb', 'other'] as const).map((id) => ({
              id,
              label: PART_LABELS[id],
            })),
            multiple: false,
          },
        ],
      };
    case 'lesson_review':
      // Its items are the lessons done, which only the store knows: see `drillCatalog`.
      return reviewCatalog(new Set());
    case 'cases':
      return casesCatalog();
  }
}

/** Every sentence with each of its cues, by case, trigger and cue; only the options in use. */
function casesCatalog(): Catalog {
  const used = { case: new Set<string>(), trigger: new Set<string>(), cue: new Set<string>() };
  const items = [...caseItemsByKey().values()].map(({ key, sentence, cue }) => {
    const facets = [
      ['case', caseOf(sentence)],
      ['trigger', TRIGGER_GROUP[sentence.trigger]],
      ['cue', cueGroup(cue) ?? 'der'],
    ] as const;
    for (const [facet, option] of facets) used[facet].add(option);
    return { key, level: sentence.level, facets: [...facets] };
  });
  const options = (facet: keyof typeof used, all: readonly (readonly [string, string])[]) =>
    all.filter(([id]) => used[facet].has(id)).map(([id, label]) => ({ id, label }));
  return {
    items,
    facets: [
      {
        id: 'case',
        label: 'Cases',
        options: options(
          'case',
          CASES.map((id) => [id, CASE_LABELS[id]] as const),
        ),
        multiple: true,
      },
      {
        id: 'trigger',
        label: 'Triggers',
        options: options('trigger', TRIGGER_GROUPS),
        multiple: true,
      },
      { id: 'cue', label: 'Cue words', options: options('cue', CUE_GROUPS), multiple: true },
    ],
  };
}

const CATALOGS = new Map<Drill, Catalog>();

/** The drill's items and filters, for its setup. */
export function catalog(drill: Drill): Catalog {
  let built = CATALOGS.get(drill);
  if (!built) {
    built = buildCatalog(drill);
    CATALOGS.set(drill, built);
  }
  return built;
}

/**
 * The drill's items and filters for this learner: {@link catalog}, except that the lesson
 * review's are the items of the lessons done.
 */
export async function drillCatalog(store: Store, drill: Drill): Promise<Catalog> {
  return drill === 'lesson_review' ? reviewCatalog(await doneLessons(store)) : catalog(drill);
}

/** The setup `drill` last started with, or the default, up to the level of the lessons. */
export async function drillSetup(store: Store, drill: Drill): Promise<Setup> {
  return loadSetup(store, drill, await drillCatalog(store, drill), course.lessons);
}

// Word forms, as the desktop's `IrregularVerb` and `Word` methods.

/** Every accepted Präteritum, main form first. */
export const praeteritumForms = (verb: IrregularVerb) => [verb.praeteritum, ...verb.altPraeteritum];

/** Every accepted Partizip II, main form first. */
export const partizip2Forms = (verb: IrregularVerb) => [verb.partizip2, ...verb.altPartizip2];

/** Every accepted German answer for a word, main one first. */
export const wordForms = (word: Word) => [word.key, ...word.alternatives];

/** The word as a German prompt: `"der Hund"`, `"der/die Deutsche"`, `"tragen"`. */
export function german(word: Word): string {
  return word.articles.length === 0 ? word.key : `${word.articles.join('/')} ${word.key}`;
}

/** The auxiliary as it's written before a Partizip II. */
export function auxiliaryLabel(auxiliary: Auxiliary): string {
  switch (auxiliary) {
    case 'haben':
      return 'hat';
    case 'sein':
      return 'ist';
    case 'both':
      return 'hat/ist';
  }
}

/** A verb's forms in one line: `"er geht, ging, ist gegangen"`. */
export function irregularForms(verb: IrregularVerb): string {
  const praeteritum = praeteritumForms(verb).join(' / ');
  const partizip2 = partizip2Forms(verb).join(' / ');
  return `er ${verb.present3sg}, ${praeteritum}, ${auxiliaryLabel(verb.auxiliary)} ${partizip2}`;
}

// What a session shows for an item.

/** The item being asked: its text, its level, and the hint the learner can reveal first. */
export type Prompt = { text: string; level: Level; hint: string };

/** The vocabulary drills' direction: `toGerman` for English → German. */
export type Direction = 'toGerman' | 'toEnglish';

export function direction(drill: Drill): Direction {
  return drill === 'vocabulary_de_en' ? 'toEnglish' : 'toGerman';
}

/** Drills whose answers are all typed in one language. */
type OneLanguageDrill = Extract<
  Drill,
  'prefix_verbs' | 'irregular_verbs' | 'vocabulary_en_de' | 'vocabulary_de_en'
>;

/**
 * The language a drill's answers are typed in: English for a meaning, German for a form or a word.
 * The lesson review's depends on the item's group (`answerLanguage` in `lib/course`); Articles
 * and Cases have no typed answer.
 */
export function drillLanguage(drill: OneLanguageDrill): Language {
  switch (drill) {
    case 'irregular_verbs':
    case 'vocabulary_en_de':
      return 'de';
    case 'prefix_verbs':
    case 'vocabulary_de_en':
      return 'en';
  }
}

const initial = (text: string) => [...text][0] ?? '';

/** The answer's first letter, with the article for a German noun: `der H…`, `to d…`. */
export function vocabularyHint(direction: Direction, word: Word): string {
  if (direction === 'toGerman') {
    if (word.articles.length === 0) return `${initial(word.key)}…`;
    const plural = word.pluralOnly ? ' (plural)' : '';
    return `${word.articles.join('/')} ${initial(word.key)}…${plural}`;
  }
  const meaning = word.meanings[0] ?? '';
  return meaning.startsWith('to ') ? `to ${initial(meaning.slice(3))}…` : `${initial(meaning)}…`;
}

/** What to show for the item `key` of `drill`, or `null` if the content no longer has it. */
export function prompt(drill: Drill, key: string): Prompt | null {
  switch (drill) {
    case 'articles': {
      const item = noun(key);
      return item ? { text: item.word, level: item.level, hint: item.en } : null;
    }
    case 'prefix_verbs': {
      const item = prefixVerb(key);
      return item ? { text: item.verb, level: item.level, hint: item.exampleDe } : null;
    }
    case 'irregular_verbs': {
      const item = irregularVerb(key);
      return item ? { text: item.infinitive, level: item.level, hint: item.en } : null;
    }
    case 'vocabulary_en_de':
    case 'vocabulary_de_en': {
      const item = word(key);
      if (!item) return null;
      const to = direction(drill);
      const text = to === 'toGerman' ? (item.glosses[0] ?? item.key) : german(item);
      return { text, level: item.level, hint: vocabularyHint(to, item) };
    }
    case 'lesson_review': {
      const item = reviewItem(key);
      return item
        ? { text: promptText(item), level: item.lesson.level, hint: reviewHint(key) }
        : null;
    }
    case 'cases': {
      const item = question(key);
      return item
        ? { text: item.sentence.text, level: item.sentence.level, hint: caseHint(item) }
        : null;
    }
  }
}

/** One labelled line of the card shown after answering. */
export type DetailRow = {
  label: string;
  value: string;
  /** Shown in italics, like an example sentence. */
  italic?: boolean;
  /** A muted line under the value, like the example's translation. */
  note?: string;
  /** The value itself is muted, like the lessons a word comes from. */
  muted?: boolean;
};

/** The card shown after answering: everything worth memorising about the item. */
export type Details = {
  title: string;
  /** A small tag after the title, e.g. `trennbar` or `noun`. */
  tag?: string;
  /** Muted text after the title, e.g. `um + bringen`. */
  aside?: string;
  rows: DetailRow[];
};

const PART_TAGS: Record<PartOfSpeech, string> = { noun: 'noun', verb: 'verb', other: 'word' };

/** The details card for the item `key` of `drill`, as the desktop's feedback shows them. */
export function details(drill: Drill, key: string): Details | null {
  switch (drill) {
    case 'articles': {
      const item = noun(key);
      if (!item) return null;
      const plural = item.plural === null ? 'no plural in common use' : `die ${item.plural}`;
      const rows: DetailRow[] = [
        { label: 'English', value: item.en },
        { label: 'Plural', value: plural },
      ];
      if (item.hint) rows.push({ label: 'Rule', value: item.hint });
      return { title: `${item.article} ${item.word}`, rows };
    }
    case 'prefix_verbs': {
      const item = prefixVerb(key);
      if (!item) return null;
      return {
        title: item.verb,
        tag: item.separable ? 'trennbar' : 'untrennbar',
        aside: `${item.prefix} + ${item.base}`,
        rows: [
          { label: 'Meanings', value: item.meanings.join(', ') },
          { label: 'Example', value: item.exampleDe, italic: true, note: item.exampleEn },
        ],
      };
    }
    case 'irregular_verbs': {
      const item = irregularVerb(key);
      if (!item) return null;
      const rows: DetailRow[] = [
        { label: 'Forms', value: irregularForms(item) },
        { label: 'English', value: item.en },
      ];
      if (item.note) rows.push({ label: 'Note', value: item.note });
      return { title: item.infinitive, rows };
    }
    case 'vocabulary_en_de':
    case 'vocabulary_de_en': {
      const item = word(key);
      if (!item) return null;
      const rows: DetailRow[] = [];
      if (item.part === 'noun') {
        const plural = item.pluralOnly
          ? 'plural only'
          : item.plural === null
            ? 'no plural'
            : `die ${item.plural}`;
        rows.push({ label: 'Plural', value: plural });
      }
      if (item.alternatives.length > 0) {
        rows.push({ label: 'Also accepted', value: item.alternatives.join(', ') });
      }
      rows.push({ label: 'English', value: item.glosses.join('; ') });
      if (item.note) rows.push({ label: 'Note', value: item.note });
      for (const { column, value } of item.extra) rows.push({ label: column, value });
      const lessons = item.lessons.flatMap((id) => lessonById(id)?.title ?? []);
      if (lessons.length > 0) {
        rows.push({
          label: lessons.length === 1 ? 'Lesson' : 'Lessons',
          value: lessons.join(' · '),
          muted: true,
        });
      }
      return { title: german(item), tag: PART_TAGS[item.part], rows };
    }
    case 'lesson_review': {
      const item = reviewItem(key);
      if (!item) return null;
      const unit = item.lesson.unit.split('-')[0];
      const lesson: DetailRow = {
        label: 'Lesson',
        value: `${item.lesson.title} · Unit ${unit} · ${item.lesson.level}`,
        muted: true,
      };
      const entries = reviewEntries(item);
      const entry = entries[0];
      if (item.item === null) {
        const pairs = entries.flatMap((pair) =>
          pair.type === 'pair' ? [`${pair.left} = ${pair.right}`] : [],
        );
        return { title: 'Pairs', rows: [{ label: 'Matches', value: pairs.join('\n') }, lesson] };
      }
      if (entry?.type === 'typed' && entry.accepted.length > 1) {
        const others = entry.accepted.slice(1).join(' · ');
        return {
          title: entry.accepted[0]!,
          rows: [{ label: 'Also accepted', value: others }, lesson],
        };
      }
      return { title: answerText(item), rows: [lesson] };
    }
    case 'cases': {
      const item = question(key);
      if (!item) return null;
      const rows: DetailRow[] = chain(item).map(([label, value]) => ({ label, value }));
      const other = compare(item);
      if (other) rows.push({ label: 'Compare', value: other[0], italic: true, note: other[1] });
      return { title: filledSentence(item), aside: item.sentence.en, rows };
    }
  }
}

/**
 * The summary's line for a missed item: the item, and what to remember about it. `null` if the
 * content no longer has it.
 */
export function reviewLine(drill: Drill, key: string): [item: string, remember: string] | null {
  switch (drill) {
    case 'articles': {
      const item = noun(key);
      return item ? [`${item.article} ${item.word}`, item.en] : null;
    }
    case 'prefix_verbs': {
      const item = prefixVerb(key);
      return item ? [item.verb, item.meanings.join(', ')] : null;
    }
    case 'irregular_verbs': {
      const item = irregularVerb(key);
      if (!item) return null;
      return [
        item.infinitive,
        `${item.praeteritum}, ${auxiliaryLabel(item.auxiliary)} ${item.partizip2}`,
      ];
    }
    case 'vocabulary_en_de':
    case 'vocabulary_de_en': {
      const item = word(key);
      if (!item) return null;
      return direction(drill) === 'toGerman'
        ? [item.glosses[0] ?? item.key, german(item)]
        : [german(item), item.meanings.join(', ')];
    }
    case 'lesson_review': {
      const item = reviewItem(key);
      return item ? [promptText(item), answerText(item)] : null;
    }
    case 'cases': {
      const item = question(key);
      return item ? [filledSentence(item), reason(item)] : null;
    }
  }
}

// Checking answers, as each desktop drill view does.

export const ARTICLES: readonly Article[] = ['der', 'die', 'das'];

/** A typed answer's verdict, and for English → German whether only the article was wrong. */
export type TypedResult = { verdict: Verdict; wrongArticle: boolean };

/** Checks a prefix verb's or a word's typed answer. */
export function checkTyped(drill: Drill, key: string, answer: string): TypedResult | null {
  switch (drill) {
    case 'prefix_verbs': {
      const item = prefixVerb(key);
      return item ? { verdict: checkMeaning(answer, item.meanings), wrongArticle: false } : null;
    }
    case 'vocabulary_en_de': {
      const item = word(key);
      return item ? checkWord(answer, item.articles, wordForms(item)) : null;
    }
    case 'vocabulary_de_en': {
      const item = word(key);
      return item ? { verdict: checkMeaning(answer, item.meanings), wrongArticle: false } : null;
    }
    default:
      return null;
  }
}

/** An irregular verb's two fields, checked. */
export type IrregularResult = {
  praeteritum: boolean;
  /** The participle is right, and so is the auxiliary if one was typed. */
  partizip2: boolean;
  /** What's recorded for Progress. */
  parts: Parts;
};

export function checkIrregular(
  verb: IrregularVerb,
  praeteritum: string,
  partizip2: string,
): IrregularResult {
  const praeteritumOk = checkForm(praeteritum, praeteritumForms(verb)) === 'correct';
  const { participle, auxiliary } = checkPartizip2(partizip2, verb.auxiliary, partizip2Forms(verb));
  return {
    praeteritum: praeteritumOk,
    partizip2: participle && auxiliary !== false,
    parts: { praeteritum: praeteritumOk, partizip2: participle, auxiliary },
  };
}

/** The parts recorded when the learner says "I was right": it vouches for every part. */
export function vouchedParts(parts: Parts): Parts {
  return { praeteritum: true, partizip2: true, auxiliary: parts.auxiliary === null ? null : true };
}
