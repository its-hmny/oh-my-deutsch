// The cases drill (lib/drills/cases.ts, lib/practice/cases.ts): the parity cases in
// helpers/parity/cases.json, which the desktop's content and practice tests run too, the content
// itself, and the drill id across Drills, Progress and the summaries.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { catalog, details, prompt, reviewLine } from '@/lib/drills';
import {
  caseOf,
  form,
  GAP,
  genderIn,
  parseCell,
  prepositions,
  split,
  TRIGGER_CASES,
  TRIGGER_GROUP,
  filled,
} from '@/lib/drills/cases';
import { drillContent } from '@/lib/drills/content';
import type { CaseSentence, Noun, Trigger } from '@/lib/drills/types';
import {
  caseItemsByKey,
  chain,
  compare,
  diagnosis,
  filledSentence,
  hint,
  judge,
  question,
  type Question,
} from '@/lib/practice/cases';
import { DRILLS } from '@/lib/practice/drill';
import { drillReport, statsContent } from '@/lib/stats';
import { Store } from '@/lib/store';

import { openTestDatabase } from '../test/sqlite';

type Judge = {
  sentence: {
    text: string;
    noun: string;
    trigger: Trigger;
    prep: string | null;
    verb: string | null;
    number: 'singular' | 'plural';
  };
  noun: Pick<Noun, 'word' | 'article' | 'plural' | 'hint'>;
  cue: string;
  picked: string;
  judgement: 'correct' | 'slip' | 'wrong';
  diagnosis: string[];
  hint?: string;
  chain?: [string, string][];
  filled?: string;
};

const parity = JSON.parse(
  readFileSync(join(__dirname, '../../helpers/parity/cases.json'), 'utf8'),
) as {
  forms: { cue: string; cell: string; form: string | null }[];
  triggers: { trigger: Trigger; case: string; group: string }[];
  filled: { text: string; form: string; filled: string }[];
  judge: Judge[];
};

const sentence = (text: string, rest: Partial<CaseSentence> = {}): CaseSentence => ({
  text,
  noun: '',
  trigger: 'subject',
  prep: null,
  verb: null,
  cues: [],
  number: 'singular',
  en: '',
  level: 'A1',
  ...rest,
});

describe('parity: helpers/parity/cases.json', () => {
  it.each(parity.forms.map((c) => [c.cue, c.cell, c] as const))('%s in %s', (cue, cell, c) => {
    const { case: kase, gender } = parseCell(cell)!;
    expect(form(cue, kase, gender)).toBe(c.form);
  });

  it.each(parity.triggers.map((c) => [c.trigger, c] as const))('%s', (trigger, c) => {
    expect(TRIGGER_CASES[trigger]).toBe(c.case);
    expect(TRIGGER_GROUP[trigger]).toBe(c.group);
  });

  it.each(parity.filled.map((c) => [c.filled, c] as const))('fills %s', (_, c) => {
    expect(filled(sentence(c.text), c.form)).toBe(c.filled);
  });

  it.each(parity.judge.map((c) => [`${c.sentence.text} (${c.cue}) at ${c.picked}`, c] as const))(
    'judges %s',
    (_, c) => {
      const q: Question = {
        sentence: sentence(c.sentence.text, { ...c.sentence, noun: c.sentence.noun }),
        noun: { ...c.noun, en: '', topic: '', level: 'A1', rule: null },
        cue: c.cue,
      };
      const picked = parseCell(c.picked)!;
      expect(judge(q, picked).type).toBe(c.judgement);
      expect(diagnosis(q, picked)).toEqual(c.diagnosis);
      if (c.hint) expect(hint(q)).toBe(c.hint);
      if (c.filled) expect(filledSentence(q)).toBe(c.filled);
      if (c.chain) expect(chain(q)).toEqual(c.chain);
    },
  );
});

/** The forms German contracts with a preposition, which the content doesn't ask for. */
const CONTRACTIONS = new Set([
  'an dem',
  'an das',
  'in dem',
  'in das',
  'zu dem',
  'zu der',
  'von dem',
  'bei dem',
]);

describe('content/drills/cases.toml', () => {
  const sentences = drillContent.caseSentences;
  const nouns = new Map(drillContent.nouns.map((noun) => [noun.word, noun]));

  it('reads sensibly with every cue', () => {
    const problems: string[] = [];
    for (const s of sentences) {
      const fail = (problem: string) => problems.push(`${s.text}: ${problem}`);
      const noun = nouns.get(s.noun);
      if (!noun) {
        fail(`no noun ${s.noun} in nouns.toml`);
        continue;
      }
      if (s.text.split(GAP).length !== 2) fail('needs exactly one ___');
      const [, after] = split(s);
      if (!after.startsWith(' ')) fail('needs a space after ___');
      const allowed = prepositions(s.trigger);
      if (allowed && (!s.prep || !allowed.includes(s.prep))) fail(`a wrong prep: ${s.prep}`);
      if (!allowed && s.prep) fail(`${s.trigger} takes no prep`);
      if (s.cues.length === 0) fail('has no cues');
      for (const cue of s.cues) {
        const word = form(cue, caseOf(s), genderIn(s, noun));
        if (word === null) fail(`${cue} has no form here`);
        else if (s.prep && CONTRACTIONS.has(`${s.prep} ${word}`))
          fail(`${s.prep} ${word} contracts`);
      }
    }
    expect(problems).toEqual([]);
  });

  it('gives every item a question, a form and unique keys', () => {
    const items = [...caseItemsByKey().values()];
    expect(items).toHaveLength(sentences.reduce((sum, s) => sum + s.cues.length, 0));
    for (const item of items) {
      const q = question(item.key);
      expect(q).not.toBeNull();
      expect(filledSentence(q!)).not.toContain(GAP);
    }
  });

  it('compares a wo sentence with its wohin pair', () => {
    const q = question('Die Vase steht auf ___ Tisch.#der')!;
    expect(compare(q)).toEqual(['Ich stelle die Vase auf den Tisch.', 'wohin? → Akkusativ']);
  });
});

describe('the drill', () => {
  const key = 'Die Vase steht auf ___ Tisch.#der';

  it('is listed after the lesson review, as on the desktop', () => {
    expect(DRILLS.at(-1)).toBe('cases');
  });

  it('has a catalog by case, trigger and cue', () => {
    const { items, facets } = catalog('cases');
    expect(items).toHaveLength(caseItemsByKey().size);
    expect(facets.map((facet) => facet.id)).toEqual(['case', 'trigger', 'cue']);
    expect(facets[0]!.options.map((option) => option.id)).toEqual(['nom', 'akk', 'dat']);
    expect(items.find((item) => item.key === key)?.facets).toEqual([
      ['case', 'dat'],
      ['trigger', 'two-way'],
      ['cue', 'der'],
    ]);
  });

  it('shows the sentence, its hint, its details and its summary line', () => {
    expect(prompt('cases', key)).toEqual({
      text: 'Die Vase steht auf ___ Tisch.',
      level: 'A2',
      hint: 'Dativ · masculine',
    });
    const card = details('cases', key)!;
    expect(card.title).toBe('Die Vase steht auf dem Tisch.');
    expect(card.rows.map((row) => row.label)).toEqual([
      'Trigger',
      'Case',
      'Gender',
      'Form',
      'Compare',
    ]);
    expect(reviewLine('cases', key)).toEqual([
      'Die Vase steht auf dem Tisch.',
      'auf + wo? (stehen: a position)',
    ]);
  });

  it('reports weak spots, mix-ups and slips from the picked cells', async () => {
    const store = await Store.open(openTestDatabase());
    const attempt = (correct: boolean, answer: string) => ({
      correct,
      answer,
      session: null,
      firstTry: true,
      hinted: false,
      parts: null,
    });
    await store.recordAttempt('cases', key, attempt(false, 'dat.n'));
    await store.recordAttempt('cases', key, attempt(false, 'akk.m'));
    const report = await drillReport(store, statsContent(), 'cases', 'all');
    if (report.detail.kind !== 'cases') throw new Error(report.detail.kind);
    expect(report.detail.grid[2]![0]).toEqual({ answers: 2, correct: 0 });
    expect(report.detail.confusion[2]).toEqual([0, 1, 1, 0]);
    expect(report.detail.slips).toEqual({ answers: 2, correct: 1 });
    expect(report.trouble[0]).toMatchObject({
      item: 'Die Vase steht auf ___ Tisch. (der)',
      expected: 'dem · Dativ m',
      lastWrong: 'den · Akkusativ m',
    });
  });
});
