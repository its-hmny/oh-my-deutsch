import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { nextBox, Store } from '../lib/store';
import { openTestDatabase } from '../test/sqlite';

/** The cases the desktop's store tests run too. */
type Cases = {
  nextBox: { current: number | null; correct: boolean; box: number }[];
  sequences: {
    name: string;
    answers: { at: number; correct: boolean; box: number; dueAt: number }[];
    due: { now: number; due: boolean }[];
    mastered: boolean;
  }[];
};

const cases = JSON.parse(
  readFileSync(join(__dirname, '../../helpers/parity/leitner.json'), 'utf8'),
) as Cases;

describe('nextBox', () => {
  it.each(cases.nextBox)('from $current, correct: $correct → $box', (c) => {
    expect(nextBox(c.current, c.correct)).toBe(c.box);
  });
});

describe('an item answered over time', () => {
  it.each(cases.sequences.map((s) => [s.name, s] as const))('%s', async (_, sequence) => {
    const store = await Store.open(openTestDatabase());
    for (const answer of sequence.answers) {
      const attempt = { correct: answer.correct, answer: '', firstTry: true };
      const expected = { leitnerBox: answer.box, dueAt: answer.dueAt };
      expect(await store.recordAttemptAt('articles', 'Tisch', attempt, answer.at)).toEqual(
        expected,
      );
      expect(await store.itemState('articles', 'Tisch')).toEqual(expected);
    }
    for (const check of sequence.due) {
      store.setClock(check.now);
      expect({ now: check.now, due: (await store.stats('articles')).due === 1 }).toEqual(check);
    }
    expect((await store.stats('articles')).mastered === 1).toBe(sequence.mastered);
  });
});
