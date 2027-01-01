// The drill ids, as the desktop's `practice::Drill` has them (desktop/src/practice/mod.rs).

/**
 * Identifies a drill in the progress store. These strings are stored in the database, the same
 * as on the desktop, so a backup moves between the apps: never rename one.
 */
export type Drill =
  | 'articles'
  | 'prefix_verbs'
  | 'irregular_verbs'
  /** Vocabulary, English → German: type the German word. */
  | 'vocabulary_en_de'
  /** Vocabulary, German → English: type the English meaning. */
  | 'vocabulary_de_en'
  /** Lesson review (Wiederholung): single exercise items from the lessons done. */
  | 'lesson_review'
  /** Cases (Kasus): a cue word declined for the gap in a sentence, picked from a grid. */
  | 'cases';

/** Every drill, in the desktop's order. */
export const DRILLS: readonly Drill[] = [
  'articles',
  'prefix_verbs',
  'irregular_verbs',
  'vocabulary_en_de',
  'vocabulary_de_en',
  'lesson_review',
  'cases',
];

/** The drill whose id is `name`, or `null` for one this build doesn't know. */
export function parseDrill(name: string): Drill | null {
  return DRILLS.find((drill) => drill === name) ?? null;
}
