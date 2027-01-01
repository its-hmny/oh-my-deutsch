// The cases drill: judging a picked cell of the declension grid, and the words that explain it:
// the hint, the chain from trigger to form, and what went wrong. A port of the desktop's
// desktop/src/practice/cases.rs; both run helpers/parity/cases.json. See docs/design/cases.md.

import {
  CASE_LABELS,
  capitalise,
  caseItems,
  caseOf,
  filled,
  form,
  GENDER_ENGLISH,
  genderIn,
  genderOf,
  pair,
  prepositions,
  sameCell,
  type CaseItem,
  type Cell,
  type Gender,
} from '@/lib/drills/cases';
import { drillContent } from '@/lib/drills/content';
import type { CaseSentence, Noun } from '@/lib/drills/types';

/**
 * How a picked cell was judged. A slip is the right form in another cell; `case` and `gender`
 * say whether the picked cell got them right.
 */
export type Judgement =
  | { type: 'correct' }
  | { type: 'slip'; case: boolean; gender: boolean }
  | { type: 'wrong'; case: boolean; gender: boolean };

/** One item of the drill: a sentence, its noun and the cue word in the gap. */
export type Question = { sentence: CaseSentence; noun: Noun; cue: string };

let items: Map<string, CaseItem> | undefined;
let nouns: Map<string, Noun> | undefined;

/** The drill's items, by key, read when first used. */
export function caseItemsByKey(): Map<string, CaseItem> {
  return (items ??= new Map(caseItems(drillContent.caseSentences).map((item) => [item.key, item])));
}

const nounByWord = (word: string) =>
  (nouns ??= new Map(drillContent.nouns.map((noun) => [noun.word, noun]))).get(word);

/** The item with key `key`, if the content still has it. */
export function question(key: string): Question | null {
  const item = caseItemsByKey().get(key);
  const noun = item && nounByWord(item.sentence.noun);
  return item && noun ? { sentence: item.sentence, noun, cue: item.cue } : null;
}

/** The right cell. */
export function expected(q: Question): Cell {
  return { case: caseOf(q.sentence), gender: genderIn(q.sentence, q.noun) };
}

/** The cue's form in `cell`, or `null` where it has none (*ein* in the plural). */
export function formAt(q: Question, cell: Cell): string | null {
  return form(q.cue, cell.case, cell.gender);
}

/** The right form. */
export function rightForm(q: Question): string {
  return formAt(q, expected(q)) ?? '';
}

/** The sentence with the right form in the gap. */
export function filledSentence(q: Question): string {
  return filled(q.sentence, rightForm(q));
}

export function judge(q: Question, picked: Cell): Judgement {
  const right = expected(q);
  const [kase, gender] = [picked.case === right.case, picked.gender === right.gender];
  if (sameCell(picked, right)) return { type: 'correct' };
  return formAt(q, picked) === rightForm(q)
    ? { type: 'slip', case: kase, gender }
    : { type: 'wrong', case: kase, gender };
}

/** The hint before answering: "Dativ · masculine". */
export function hint(q: Question): string {
  const right = expected(q);
  return `${CASE_LABELS[right.case]} · ${GENDER_ENGLISH[right.gender]}`;
}

/** Why the noun takes its case, without naming it: "auf + wo? (stehen: a position)". */
export function reason(q: Question): string {
  const { trigger } = q.sentence;
  const verb = q.sentence.verb ?? 'the verb';
  const prep = q.sentence.prep ?? 'the preposition';
  switch (trigger) {
    case 'subject':
      return 'the subject (wer? was?)';
    case 'predicate':
      return `after ${q.sentence.verb ?? 'sein'}, like the subject`;
    case 'object':
      return `the direct object of ${verb} (wen? was?)`;
    case 'dative-verb':
      return `${verb}: a verb with a wem? object`;
    case 'indirect-object':
      return `${verb}: the person who gets something (wem?)`;
    case 'akk-prep':
    case 'dat-prep':
    case 'gen-prep':
      return `${prep}: one of ${(prepositions(trigger) ?? []).join(', ')}`;
    case 'wo':
      return `${prep} + wo? (${verb}: a position)`;
    case 'wohin':
      return `${prep} + wohin? (${verb}: a movement)`;
    case 'genitive':
      return 'whose? (wessen?)';
  }
}

/** The noun with its article and its gender: "der Tisch · masculine", "die Tische · plural". */
export function genderLine(q: Question): string {
  const { noun } = q;
  if (q.sentence.number === 'plural' && noun.plural !== null) return `die ${noun.plural} · plural`;
  return `${noun.article} ${noun.word} · ${GENDER_ENGLISH[genderOf(noun.article)]}`;
}

/** The chain from trigger to form, as `[label, value]` rows for the details card. */
export function chain(q: Question): [label: string, value: string][] {
  return [
    ['Trigger', reason(q)],
    ['Case', CASE_LABELS[expected(q).case]],
    ['Gender', genderLine(q)],
    ['Form', `${q.cue} → ${rightForm(q)}`],
  ];
}

/** "Dativ masculine". */
const cellWords = (cell: Cell) => `${CASE_LABELS[cell.case]} ${GENDER_ENGLISH[cell.gender]}`;

/** Why `picked` is the wrong column: "Tisch is masculine: der Tisch." */
function genderMistake(q: Question, picked: Gender): string {
  const { word, article, plural, hint } = q.noun;
  if (q.sentence.number === 'plural') return `${word} is plural here: die ${plural ?? word}.`;
  if (picked === 'pl') return `${word} is singular here.`;
  const rule = hint ? ` (${hint})` : '';
  return `${word} is ${GENDER_ENGLISH[genderOf(article)]}: ${article} ${word}${rule}.`;
}

/** What went wrong with `picked`, one sentence per line; empty if it's right. */
export function diagnosis(q: Question, picked: Cell): string[] {
  const right = expected(q);
  const caseLine = `${reason(q)} → ${CASE_LABELS[right.case]}.`;
  const genderLine = genderMistake(q, picked.gender);
  const judgement = judge(q, picked);
  switch (judgement.type) {
    case 'correct':
      return [];
    case 'slip': {
      const lines = [`Here ${rightForm(q)} is ${cellWords(right)}, not ${cellWords(picked)}.`];
      if (!judgement.case) lines.push(capitalise(caseLine));
      if (!judgement.gender) lines.push(genderLine);
      return lines;
    }
    case 'wrong':
      if (judgement.case) return [`Right case, but ${genderLine}`];
      if (judgement.gender) return [`Right gender, but ${caseLine}`];
      return [capitalise(caseLine), genderLine];
  }
}

/**
 * The other half of the item's wo/wohin pair, filled in with its first cue, and why it takes its
 * case: `["Die Vase steht auf dem Tisch.", "wo? → Dativ"]`.
 */
export function compare(q: Question): [sentence: string, why: string] | null {
  const other = pair(drillContent.caseSentences, q.sentence);
  const noun = other && nounByWord(other.noun);
  const cue = other?.cues[0];
  if (!other || !noun || cue === undefined) return null;
  const word = other.trigger === 'wo' ? 'wo?' : 'wohin?';
  return [
    filledSentence({ sentence: other, noun, cue }),
    `${word} → ${CASE_LABELS[caseOf(other)]}`,
  ];
}
