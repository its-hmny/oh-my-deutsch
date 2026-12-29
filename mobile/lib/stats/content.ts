// What Progress needs to know about the content: item counts, levels, articles, prefixes,
// lesson titles. This is the one file that reads the content (the drills through lib/drills, the
// course through lib/course), so the stats logic works on these types and doesn't change when the
// content does.

import {
  course,
  exerciseName,
  reviewItemCount,
  shortTitle,
  unitById,
  unitLessons,
} from '@/lib/course';
import { answerText, promptText, reviewGroup, reviewItem } from '@/lib/course/review';
import { drillContent } from '@/lib/drills/content';

export type Level = 'A1' | 'A2' | 'B1' | 'B2' | 'C1';
export const LEVELS: readonly Level[] = ['A1', 'A2', 'B1', 'B2', 'C1'];

export type Article = 'der' | 'die' | 'das';
export const ARTICLES: readonly Article[] = ['der', 'die', 'das'];

export type VerbKind = 'strong' | 'mixed' | 'modal' | 'irregular';
export type Auxiliary = 'haben' | 'sein' | 'both';
export type PartOfSpeech = 'noun' | 'verb' | 'other';
export type LessonKind = 'grammar' | 'vocabulary' | 'conversation';

/** A noun of the articles drill; `word` is its key. */
export type Noun = { word: string; article: Article; level: Level; rule: string | null };

/** A verb of the prefix verbs drill; `verb` is its key. */
export type PrefixVerb = {
  verb: string;
  base: string;
  prefix: string;
  separable: boolean;
  /** Most common first. */
  meanings: string[];
  level: Level;
};

/** A verb of the irregular verbs drill; `infinitive` is its key. */
export type IrregularVerb = {
  infinitive: string;
  kind: VerbKind;
  /** Strong verbs only, e.g. `"ei–ie–ie"`. */
  ablaut: string | null;
  praeteritum: string;
  partizip2: string;
  auxiliary: Auxiliary;
  level: Level;
};

/** A word of the vocabulary drills; `key` is its key. */
export type Word = {
  key: string;
  /** With its article(s), e.g. `"der Hund"`. */
  german: string;
  /** Main one first. */
  meanings: string[];
  part: PartOfSpeech;
  level: Level;
  /** The label of its first topic, e.g. `"Food"`. */
  topic: string | null;
};

export type Lesson = { id: string; title: string; kind: LessonKind };

/** A lesson review item, as Progress shows it. */
export type ReviewItem = {
  level: Level;
  /** The exercise type's name, e.g. `"Lücke"`. */
  kind: string;
  /** Its unit's short title, e.g. `"Erste Schritte"`. */
  unit: string;
  /** The item without its answer, e.g. `"Du ___ Deutsch. (sprechen)"`. */
  prompt: string;
  answer: string;
};

/** The lesson review's items: how many there are, and one by key. */
export type ReviewContent = {
  readonly count: number;
  item: (key: string) => ReviewItem | undefined;
};

export type Unit = {
  /** E.g. `"01-erste-schritte"`. */
  id: string;
  /** E.g. `"Erste Schritte (first steps)"`. */
  title: string;
  lessons: Lesson[];
};

/** The content, by item key for each drill (in content order), and the course. */
export type StatsContent = {
  nouns: ReadonlyMap<string, Noun>;
  prefixVerbs: ReadonlyMap<string, PrefixVerb>;
  irregularVerbs: ReadonlyMap<string, IrregularVerb>;
  vocabulary: ReadonlyMap<string, Word>;
  review: ReviewContent;
  units: readonly Unit[];
};

/** The course's review items, read from a lesson only when one of its items is asked for. */
const reviewContent: ReviewContent = {
  get count() {
    return course.lessons.reduce((sum, lesson) => sum + reviewItemCount(lesson), 0);
  },
  item(key) {
    const item = reviewItem(key);
    if (!item) return undefined;
    const unit = unitById(item.lesson.unit);
    return {
      level: item.lesson.level,
      kind: exerciseName(reviewGroup(item).kind),
      unit: unit ? shortTitle(unit) : item.lesson.unit,
      prompt: promptText(item),
      answer: answerText(item),
    };
  },
};

const byKey = <T>(items: T[], key: (item: T) => string) =>
  new Map(items.map((item) => [key(item), item]));

let cached: StatsContent | null = null;

/** The app's content, read once. */
export function statsContent(): StatsContent {
  if (cached) return cached;
  const drills = drillContent;
  const topics = new Map(drills.topics.map((topic) => [topic.id, topic.label]));
  cached = {
    nouns: byKey(
      drills.nouns.map(({ word, article, level, rule }) => ({ word, article, level, rule })),
      (noun) => noun.word,
    ),
    prefixVerbs: byKey(
      drills.prefixVerbs.map(({ verb, base, prefix, separable, meanings, level }) => ({
        verb,
        base,
        prefix,
        separable,
        meanings,
        level,
      })),
      (verb) => verb.verb,
    ),
    irregularVerbs: byKey(
      drills.irregularVerbs.map(
        ({ infinitive, kind, ablaut, praeteritum, partizip2, auxiliary, level }) => ({
          infinitive,
          kind,
          ablaut,
          praeteritum,
          partizip2,
          auxiliary,
          level,
        }),
      ),
      (verb) => verb.infinitive,
    ),
    vocabulary: byKey(
      drills.vocabulary.map((word) => ({
        key: word.key,
        german: word.articles.length ? `${word.articles.join('/')} ${word.key}` : word.key,
        meanings: word.meanings,
        part: word.part,
        level: word.level,
        topic: (word.topics[0] !== undefined && topics.get(word.topics[0])) || null,
      })),
      (word) => word.key,
    ),
    review: reviewContent,
    units: course.units.map((unit) => ({
      id: unit.id,
      title: unit.title,
      lessons: unitLessons(unit).map(({ id, title, kind }) => ({ id, title, kind })),
    })),
  };
  return cached;
}
