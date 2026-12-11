// Answer checking for typed answers: a port of the desktop's desktop/src/practice/check.rs.
//
// It must decide exactly as the desktop does, so both apps run the cases in
// helpers/parity/check.json. Change the two together, and add a case for what changed.
//
// Rust's string functions differ from JavaScript's in places, so this file spells them out:
// whitespace is Rust's `char::is_whitespace` (JavaScript's `\s` adds U+FEFF and lacks U+0085),
// "alphanumeric" is `char::is_alphanumeric`, and strings are walked by code point.

import type { Auxiliary } from '@/lib/drills/types';

/**
 * Outcome of checking a typed answer.
 *
 * There is no typo tolerance: a near miss is often a different word ("einen" for "keinen",
 * "house" for "mouse"), so it's `wrong`, and the views offer "I was right" for a real slip.
 */
export type Verdict = 'correct' | 'wrong';

export function isCorrect(verdict: Verdict): boolean {
  return verdict === 'correct';
}

/**
 * Checks a German word form (e.g. a Präteritum) against the accepted forms.
 *
 * Case and surrounding whitespace are ignored, and umlauts/ß may be typed as ae/oe/ue/ss.
 * Spelling must otherwise be exact: `gang` for `ging` is wrong.
 */
export function checkForm(answer: string, accepted: Iterable<string>): Verdict {
  return matchesAny(foldGerman(answer), map(accepted, foldGerman));
}

/** Result of {@link checkWord}. */
export type WordCheck = {
  verdict: Verdict;
  /** The word was right, but its article isn't one of the noun's. */
  wrongArticle: boolean;
};

/**
 * Checks a German word, as {@link checkForm} does, with an optional article in front.
 *
 * For a noun (`articles` not empty), `Hund` and `der Hund` are both right, but `die Hund` is
 * wrong. For other words a leading article is part of the answer.
 */
export function checkWord(
  answer: string,
  articles: readonly string[],
  accepted: Iterable<string>,
): WordCheck {
  const trimmed = trim(answer);
  const split = splitOnce(trimmed);
  let article: string | null = null;
  let rest = trimmed;
  if (split && articles.length > 0 && ['der', 'die', 'das'].includes(split[0].toLowerCase())) {
    article = split[0].toLowerCase();
    rest = split[1];
  }
  const articleOk = article === null || articles.includes(article);
  if (checkForm(rest, accepted) === 'wrong') {
    return { verdict: 'wrong', wrongArticle: false };
  }
  return articleOk
    ? { verdict: 'correct', wrongArticle: false }
    : { verdict: 'wrong', wrongArticle: true };
}

/** Result of {@link checkPartizip2}; the desktop returns the two as a tuple. */
export type Partizip2Check = {
  /** The participle is one of the accepted forms. */
  participle: boolean;
  /** Whether the typed auxiliary is the verb's; `null` when none was typed. */
  auxiliary: boolean | null;
};

/**
 * Checks a Partizip II answer: whether the participle is one of `accepted`, and whether the
 * auxiliary is right, if one was given. The auxiliary is optional ("gegangen" or "ist
 * gegangen"), but if given it must be the right one.
 */
export function checkPartizip2(
  answer: string,
  auxiliary: Auxiliary,
  accepted: Iterable<string>,
): Partizip2Check {
  const trimmed = trim(answer);
  const split = splitOnce(trimmed);
  let auxiliaryOk: boolean | null = null;
  let participle = trimmed;
  const first = split?.[0].toLowerCase();
  if (split && (first === 'hat' || first === 'ist')) {
    auxiliaryOk =
      auxiliary === 'haben' ? first === 'hat' : auxiliary === 'sein' ? first === 'ist' : true;
    participle = split[1];
  }
  return { participle: isCorrect(checkForm(participle, accepted)), auxiliary: auxiliaryOk };
}

/**
 * Checks an English meaning against the accepted meanings.
 *
 * A leading "to", punctuation, parentheses and filler words like "something"/"sb" are
 * ignored on both sides.
 */
export function checkMeaning(answer: string, accepted: Iterable<string>): Verdict {
  return matchesAny(normalizeMeaning(answer), map(accepted, normalizeMeaning));
}

/**
 * Checks a German sentence (or a list of gap answers) against the accepted ones.
 *
 * Like {@link checkForm}, plus punctuation is ignored.
 */
export function checkSentence(answer: string, accepted: Iterable<string>): Verdict {
  return matchesAny(normalizeSentence(answer), map(accepted, normalizeSentence));
}

/** `correct` if the normalized `answer` isn't empty and equals one of `accepted`. */
function matchesAny(answer: string, accepted: Iterable<string>): Verdict {
  if (answer === '') {
    return 'wrong';
  }
  for (const candidate of accepted) {
    if (candidate === answer) {
      return 'correct';
    }
  }
  return 'wrong';
}

function normalizeSentence(s: string): string {
  return foldGerman(mapChars(s, (c) => (isAlphanumeric(c) ? c : ' ')));
}

function foldGerman(s: string): string {
  const folded = trim(foldApostrophes(s))
    .toLowerCase()
    .replaceAll('ä', 'ae')
    .replaceAll('ö', 'oe')
    .replaceAll('ü', 'ue')
    .replaceAll('ß', 'ss');
  return splitWhitespace(folded).join(' ');
}

/** Typographic apostrophes (’ ‘) as '. Phones type ’ for ' (iOS smart punctuation). */
function foldApostrophes(s: string): string {
  return s.replaceAll(/[\u2018\u2019]/g, "'");
}

const FILLER_WORDS = [
  'something',
  'someone',
  'somebody',
  'sth',
  'sb',
  'oneself',
  "one's",
  'a',
  'an',
  'the',
];

function normalizeMeaning(s: string): string {
  const cleaned = mapChars(foldApostrophes(s).toLowerCase(), (c) =>
    isAlphanumeric(c) || c === "'" ? c : ' ',
  );
  const words = splitWhitespace(cleaned).filter((word) => !FILLER_WORDS.includes(word));
  if (words[0] === 'to') {
    words.shift();
  }
  return words.join(' ');
}

// Rust's string primitives.

/** Rust's `char::is_whitespace`: the Unicode White_Space property. */
const WHITESPACE = /^[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]$/;

/** Rust's `char::is_alphanumeric`: Alphabetic, or a number (Nd, Nl, No). */
const ALPHANUMERIC = /^[\p{Alphabetic}\p{N}]$/u;

function isWhitespace(c: string): boolean {
  return WHITESPACE.test(c);
}

function isAlphanumeric(c: string): boolean {
  return ALPHANUMERIC.test(c);
}

/** Rust's `str::trim`. */
function trim(s: string): string {
  const chars = [...s];
  let start = 0;
  let end = chars.length;
  while (start < end && isWhitespace(chars[start]!)) start++;
  while (end > start && isWhitespace(chars[end - 1]!)) end--;
  return chars.slice(start, end).join('');
}

/** Rust's `str::split_whitespace`. */
function splitWhitespace(s: string): string[] {
  const words: string[] = [];
  let word = '';
  for (const c of s) {
    if (isWhitespace(c)) {
      if (word !== '') words.push(word);
      word = '';
    } else {
      word += c;
    }
  }
  if (word !== '') words.push(word);
  return words;
}

/** Rust's `s.split_once(char::is_whitespace)`: around the first whitespace character. */
function splitOnce(s: string): [string, string] | null {
  const chars = [...s];
  const ix = chars.findIndex(isWhitespace);
  return ix < 0 ? null : [chars.slice(0, ix).join(''), chars.slice(ix + 1).join('')];
}

function mapChars(s: string, f: (c: string) => string): string {
  let out = '';
  for (const c of s) out += f(c);
  return out;
}

function* map(values: Iterable<string>, f: (value: string) => string): Iterable<string> {
  for (const value of values) yield f(value);
}
