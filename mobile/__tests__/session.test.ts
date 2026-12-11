// The desktop's session tests (desktop/src/practice/session_tests.rs), ported, and the parity
// cases both apps run.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { Session } from '../lib/practice/session';
import { Store } from '../lib/store';
import { openTestDatabase } from '../test/sqlite';

type Answers = { item: string; correct: boolean; at: number }[];
type Expected = (string | string[] | { some: number; of: string[] })[];
type Built = { answers: Answers; now: number; keys: string[]; size: number };

/** The cases the desktop's session_tests.rs runs too. */
type Cases = {
  queues: (Built & { name: string; queue: Expected })[];
  sessions: (Built & {
    name: string;
    steps: { correct: boolean; queue: Expected }[];
    answered: number;
    right: number;
    firstTry: number;
    missed: string[];
    attempts: [item: string, firstTry: boolean][];
  })[];
};

const cases = JSON.parse(
  readFileSync(join(__dirname, '../../helpers/parity/session.json'), 'utf8'),
) as Cases;

/** A store with `answers` given outside any session, its clock pinned to `now`. */
async function answeredStore({ answers, now }: Built): Promise<Store> {
  const store = await Store.open(openTestDatabase());
  for (const { item, correct, at } of answers) {
    await store.recordAttemptAt('articles', item, { correct, answer: '' }, at);
  }
  store.setClock(now);
  return store;
}

/** Whether `queue` is the expected one, written as in helpers/parity/session.json. */
function queueMatches(queue: readonly string[], expected: Expected): boolean {
  let rest = [...queue];
  for (const part of expected) {
    const [count, allowed] =
      typeof part === 'string'
        ? [1, [part]]
        : Array.isArray(part)
          ? [part.length, part]
          : [part.some, part.of];
    if (rest.length < count) return false;
    const taken = rest.slice(0, count);
    rest = rest.slice(count);
    if (new Set(taken).size !== count || !taken.every((key) => allowed.includes(key))) {
      return false;
    }
  }
  return rest.length === 0;
}

describe('parity: the queue', () => {
  it.each(cases.queues.map((c) => [c.name, c] as const))('%s', async (_, c) => {
    const store = await answeredStore(c);
    const session = await Session.create('articles', c.keys, store, c.size);
    expect({ queue: session.queued(), matches: queueMatches(session.queued(), c.queue) }).toEqual({
      queue: session.queued(),
      matches: true,
    });
  });
});

describe('parity: answering', () => {
  it.each(cases.sessions.map((c) => [c.name, c] as const))('%s', async (_, c) => {
    const store = await answeredStore(c);
    const session = await Session.create('articles', c.keys, store, c.size);
    for (const step of c.steps) {
      await session.finishCurrent(store, { correct: step.correct, answer: 'x' });
      expect({
        step,
        queue: session.queued(),
        ok: queueMatches(session.queued(), step.queue),
      }).toEqual({ step, queue: session.queued(), ok: true });
    }
    expect([session.answered, session.correct, session.firstTry]).toEqual([
      c.answered,
      c.right,
      c.firstTry,
    ]);
    expect(session.missed()).toEqual(c.missed);
    const rows = (await store.attempts('articles', null)).filter((row) => row.session !== null);
    expect(rows.map((row) => [row.item, row.firstTry])).toEqual(c.attempts);
  });
});

describe('a session', () => {
  it('puts due items first and retries wrong ones', async () => {
    const store = await Store.open(openTestDatabase());
    await store.record('articles', 'b', false, 'x'); // box 1 → due now
    await store.record('articles', 'c', true, 'x'); // box 2 → due tomorrow

    const session = await Session.create('articles', ['a', 'b', 'c'], store, 10);
    expect(session.current()).toBe('b');
    expect(session.remaining()).toBe(3);

    const answer = (correct: boolean) => ({ correct, answer: 'x' });
    await session.finishCurrent(store, answer(false));
    expect(session.remaining()).toBe(3); // re-queued
    await session.finishCurrent(store, answer(true)); // a
    await session.finishCurrent(store, answer(true)); // c
    expect(session.current()).toBe('b');
    expect([session.answered, session.correct, session.firstTry]).toEqual([3, 2, 2]);
    expect(session.missed()).toEqual(['b']);

    // The retry of b is recorded as such, all in one store session.
    await session.finishCurrent(store, answer(true));
    const rows = (await store.attempts('articles', null)).slice(2);
    expect(rows.map((row) => [row.item, row.firstTry])).toEqual([
      ['b', true],
      ['a', true],
      ['c', true],
      ['b', false],
    ]);
    expect(rows[0]!.session).not.toBeNull();
    expect(rows.every((row) => row.session === rows[0]!.session)).toBe(true);
    expect(session.current()).toBeNull();
  });

  it('puts an item first', async () => {
    const store = await Store.open(openTestDatabase());
    const session = await Session.create('articles', ['a', 'b'], store, 10);
    session.putFirst('z');
    expect([session.current(), session.remaining()]).toEqual(['z', 3]);
    session.putFirst('b');
    expect([session.current(), session.remaining()]).toEqual(['b', 3]);
  });

  it('shuffles the never-seen items', async () => {
    const store = await Store.open(openTestDatabase());
    const keys = ['a', 'b', 'c', 'd'];
    // Fisher–Yates with a random of 0 moves each item to the front in turn.
    const session = await Session.create('articles', keys, store, 10, () => 0);
    expect(session.queued()).toEqual(['b', 'c', 'd', 'a']);
    expect(session.pool()).toEqual(keys);
  });

  it('leaves no store session until the first answer', async () => {
    const store = await Store.open(openTestDatabase());
    await Session.create('articles', ['a'], store, 10);
    expect((await store.sessionStarts()).size).toBe(0);
  });

  it('records one answer for a double tap', async () => {
    const store = await Store.open(openTestDatabase());
    const session = await Session.create('articles', ['a', 'b'], store, 10, () => 0.99);
    const first = session.current();
    await Promise.all([
      session.finishCurrent(store, { correct: true, answer: 'der' }),
      session.finishCurrent(store, { correct: true, answer: 'der' }),
    ]);
    expect(session.answered).toBe(1);
    expect((await store.attempts('articles', null)).map((row) => row.item)).toEqual([first]);
  });

  it('keeps the item queued when saving fails', async () => {
    const store = await Store.open(openTestDatabase());
    const session = await Session.create('articles', ['a'], store, 10);
    jest.spyOn(store, 'recordAttempt').mockRejectedValueOnce(new Error('disk full'));
    await expect(session.finishCurrent(store, { correct: true, answer: 'der' })).rejects.toThrow(
      'disk full',
    );
    expect([session.current(), session.answered]).toEqual(['a', 0]);
    await session.finishCurrent(store, { correct: true, answer: 'der' });
    expect([session.current(), session.answered]).toEqual([null, 1]);
  });
});
