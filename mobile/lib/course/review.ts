// The lesson review drill's items: every exercise item of every lesson, each with a stable key
// for the progress database. A port of the desktop's content/src/review.rs; both apps build the
// keys in helpers/parity/review.json. See docs/design/lesson-review.md.
//
// An item is one numbered line of a lesson's exercises, except that a whole `Zuordnen` group is
// one item, since matching needs the other pairs. Its key is the lesson id and the item's text, so
// an edited item becomes a new one.

import { lessonById } from './index';
import type { ExerciseGroup, Inline, Item, Lesson } from './types';

/** Separates the lesson id from the item's text in a key. */
export const KEY_SEPARATOR = '#';

/** One review item, pointing into its lesson. */
export type ReviewItem = {
  /** The item's key in the progress database: `"<lesson id>#<item text>"`. */
  key: string;
  lesson: Lesson;
  /** The exercise group's position in the lesson. */
  group: number;
  /** The item's position in the group; `null` for a whole `Zuordnen` group. */
  item: number | null;
};

/** The item's exercise group. */
export const reviewGroup = (review: ReviewItem): ExerciseGroup =>
  review.lesson.exercises[review.group]!;

/** The items the learner answers: one, or every pair of a `Zuordnen` group. */
export function reviewEntries(review: ReviewItem): Item[] {
  const items = reviewGroup(review).items;
  return review.item === null ? items : [items[review.item]!];
}

/**
 * An item's text for its key, rebuilt from the parsed item as its lesson line writes it, without
 * a typed item's `(hint)`: `"Du ___ Deutsch. → sprichst"`, `"___ Apfel → **der** / die / das"`.
 */
export function itemText(item: Item): string {
  switch (item.type) {
    case 'typed':
      return `${item.prompt} → ${item.accepted.join(' | ')}`;
    case 'choice': {
      const options = item.options.map((option, ix) =>
        ix === item.correct ? `**${option}**` : option,
      );
      return `${item.prompt} → ${options.join(' / ')}`;
    }
    case 'trueFalse':
      return `${item.prompt} → ${item.answer ? 'richtig' : 'falsch'}`;
    case 'pair':
      return `${item.left} = ${item.right}`;
  }
}

/** A `Zuordnen` group's pairs in one line: `"das Brot = bread · die Milch = milk"`. */
const pairsText = (items: readonly Item[]) => items.map(itemText).join(' · ');

const ITEMS = new WeakMap<Lesson, ReviewItem[]>();

/** A lesson's review items, in order. */
export function lessonReviewItems(lesson: Lesson): ReviewItem[] {
  let items = ITEMS.get(lesson);
  if (items) return items;
  items = [];
  for (const [group, exercise] of lesson.exercises.entries()) {
    const key = (text: string) => `${lesson.id}${KEY_SEPARATOR}${text}`;
    if (exercise.kind === 'zuordnen') {
      items.push({ key: key(pairsText(exercise.items)), lesson, group, item: null });
      continue;
    }
    for (const [ix, entry] of exercise.items.entries()) {
      const text =
        exercise.kind === 'konjugiere'
          ? `${exercise.instructions}: ${itemText(entry)}`
          : itemText(entry);
      items.push({ key: key(text), lesson, group, item: ix });
    }
  }
  ITEMS.set(lesson, items);
  return items;
}

/** The lesson id of a review key: everything before the first `#`. */
export function lessonOfKey(key: string): string {
  const ix = key.indexOf(KEY_SEPARATOR);
  return ix < 0 ? key : key.slice(0, ix);
}

/** The review item whose key is `key`, if the course still has it. */
export function reviewItem(key: string): ReviewItem | undefined {
  const lesson = lessonById(lessonOfKey(key));
  return lesson && lessonReviewItems(lesson).find((item) => item.key === key);
}

/** Inline Markdown as plain text. */
function inlineText(content: readonly Inline[]): string {
  return content
    .map((inline) =>
      typeof inline === 'string'
        ? inline
        : inline.type === 'break'
          ? ' '
          : inlineText(inline.content),
    )
    .join('');
}

/**
 * The prompt of a review item without its answer, for lists such as the session summary and
 * Progress: `"Du ___ Deutsch. (sprechen)"`, `"sein (Präsens): du"`.
 */
export function promptText(review: ReviewItem): string {
  const group = reviewGroup(review);
  if (review.item === null) return group.instructions;
  const entry = group.items[review.item]!;
  let prompt: string;
  switch (entry.type) {
    case 'typed':
      prompt = entry.hint ? `${entry.prompt} (${inlineText(entry.hint)})` : entry.prompt;
      break;
    case 'choice':
    case 'trueFalse':
      prompt = entry.prompt;
      break;
    case 'pair':
      prompt = entry.left;
  }
  return group.kind === 'konjugiere' ? `${group.instructions}: ${prompt}` : prompt;
}

/** The right answer of a review item, for lists: `"sprichst"`, `"der"`, or a group's pairs. */
export function answerText(review: ReviewItem): string {
  const group = reviewGroup(review);
  if (review.item === null) return pairsText(group.items);
  const entry = group.items[review.item]!;
  switch (entry.type) {
    case 'typed':
      return entry.accepted.join(' / ');
    case 'choice':
      return entry.options[entry.correct] ?? '';
    case 'trueFalse':
      return entry.answer ? 'richtig' : 'falsch';
    case 'pair':
      return entry.right;
  }
}
