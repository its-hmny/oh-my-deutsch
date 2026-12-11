import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import type { Auxiliary } from '@/lib/drills/types';

import {
  checkForm,
  checkMeaning,
  checkPartizip2,
  checkSentence,
  checkWord,
  type Verdict,
} from '../lib/practice/check';

/** The cases the desktop's check_tests.rs runs too. */
type Cases = {
  checkForm: { answer: string; accepted: string[]; verdict: Verdict }[];
  checkWord: {
    answer: string;
    articles: string[];
    accepted: string[];
    verdict: Verdict;
    wrongArticle: boolean;
  }[];
  checkPartizip2: {
    answer: string;
    auxiliary: Auxiliary;
    accepted: string[];
    participle: boolean;
    auxiliaryOk: boolean | null;
  }[];
  checkMeaning: { answer: string; accepted: string[]; verdict: Verdict }[];
  checkSentence: { answer: string; accepted: string[]; verdict: Verdict }[];
};

const cases = JSON.parse(
  readFileSync(join(__dirname, '../../helpers/parity/check.json'), 'utf8'),
) as Cases;

// `JSON.stringify` names each case, so invisible characters show as escapes.
const name = (answer: string, accepted: string[]) =>
  `${JSON.stringify(answer)} against ${JSON.stringify(accepted)}`;

describe('checkForm', () => {
  it.each(cases.checkForm.map((c) => [name(c.answer, c.accepted), c] as const))('%s', (_, c) => {
    expect(checkForm(c.answer, c.accepted)).toBe(c.verdict);
  });
});

describe('checkWord', () => {
  it.each(cases.checkWord.map((c) => [name(c.answer, c.accepted), c] as const))('%s', (_, c) => {
    expect(checkWord(c.answer, c.articles, c.accepted)).toEqual({
      verdict: c.verdict,
      wrongArticle: c.wrongArticle,
    });
  });
});

describe('checkPartizip2', () => {
  it.each(cases.checkPartizip2.map((c) => [name(c.answer, c.accepted), c] as const))(
    '%s',
    (_, c) => {
      expect(checkPartizip2(c.answer, c.auxiliary, c.accepted)).toEqual({
        participle: c.participle,
        auxiliary: c.auxiliaryOk,
      });
    },
  );
});

describe('checkMeaning', () => {
  it.each(cases.checkMeaning.map((c) => [name(c.answer, c.accepted), c] as const))('%s', (_, c) => {
    expect(checkMeaning(c.answer, c.accepted)).toBe(c.verdict);
  });
});

describe('checkSentence', () => {
  it.each(cases.checkSentence.map((c) => [name(c.answer, c.accepted), c] as const))(
    '%s',
    (_, c) => {
      expect(checkSentence(c.answer, c.accepted)).toBe(c.verdict);
    },
  );
});
