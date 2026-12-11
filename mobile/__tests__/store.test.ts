// The desktop's store tests (desktop/src/store/tests.rs and stats_tests.rs), ported.

import { MAX_BOX, now, Store, type Attempt, type GroupScore, type Parts } from '../lib/store';
import { openTestDatabase, type TestDatabase } from '../test/sqlite';

async function openStore(): Promise<[Store, TestDatabase]> {
  const db = openTestDatabase();
  return [await Store.open(db), db];
}

const score = (correct: number, total: number): GroupScore[] => [
  { kind: 'luecke', correct, total },
];

describe('the store', () => {
  it('moves items through the Leitner boxes', async () => {
    const [store] = await openStore();
    expect(await store.itemState('articles', 'Tisch')).toBeNull();

    expect((await store.record('articles', 'Tisch', true, 'der')).leitnerBox).toBe(2);
    expect((await store.record('articles', 'Tisch', true, 'der')).leitnerBox).toBe(3);
    expect((await store.record('articles', 'Tisch', false, 'die')).leitnerBox).toBe(1);
    for (let i = 0; i < 10; i++) {
      await store.record('articles', 'Tisch', true, 'der');
    }
    expect((await store.itemState('articles', 'Tisch'))?.leitnerBox).toBe(MAX_BOX);

    const stats = await store.stats('articles');
    expect([stats.attempts, stats.correct, stats.seen, stats.mastered]).toEqual([13, 12, 1, 1]);
    expect((await store.stats('prefix_verbs')).attempts).toBe(0);
  });

  it('lists item states by key', async () => {
    const [store] = await openStore();
    await store.recordAttemptAt('articles', 'Tisch', { correct: true, answer: 'der' }, 100);
    await store.recordAttemptAt('articles', 'Lampe', { correct: false, answer: 'der' }, 200);
    await store.record('prefix_verbs', 'umbringen', true, 'to kill');
    const states = await store.itemStates('articles');
    expect([...states.entries()].sort()).toEqual([
      ['Lampe', { leitnerBox: 1, dueAt: 200 }],
      ['Tisch', { leitnerBox: 2, dueAt: 100 + 86400 }],
    ]);
  });

  it('records lesson runs and their best score', async () => {
    const [store] = await openStore();
    await store.recordLessonRun('01/a', 0, score(10, 20));
    await store.recordLessonRun('01/a', 0, score(18, 20));
    await store.recordLessonRun('01/a', 0, score(12, 20));
    const progress = await store.lessonProgress();
    const a = progress.get('01/a');
    expect([a?.runs, a?.best]).toEqual([3, [18, 20]]);
    expect(progress.has('01/b')).toBe(false);
  });

  it('records sessions, ending them at the last answer', async () => {
    const [store, db] = await openStore();
    const session = await store.startSession('articles', 100);
    const parts: Parts = { praeteritum: true, partizip2: false, auxiliary: null };
    const attempt: Attempt = { correct: false, answer: 'ging | gegehen', session, parts };
    await store.recordAttemptAt('irregular_verbs', 'gehen', attempt, 130);
    expect(db.sqlite.prepare('SELECT ended_at FROM sessions').get()?.['ended_at']).toBe(130);
    // As the desktop writes it, so a backup reads the same in both apps.
    expect(db.sqlite.prepare('SELECT parts, first_try, hinted FROM attempts').get()).toEqual({
      parts: '{"praeteritum":true,"partizip2":false,"auxiliary":null}',
      first_try: 0,
      hinted: 0,
    });
  });

  it('remembers drill setups', async () => {
    const [store] = await openStore();
    expect(await store.drillSetup('articles')).toBeNull();
    await store.setDrillSetup('articles', '{"a":1}');
    await store.setDrillSetup('articles', '{"a":2}');
    expect(await store.drillSetup('articles')).toBe('{"a":2}');
    expect(await store.drillSetup('prefix_verbs')).toBeNull();
  });

  it('keeps settings', async () => {
    const [store] = await openStore();
    expect(await store.setting('voice')).toBeNull();
    await store.setSetting('voice', 'a');
    await store.setSetting('voice', 'b');
    expect(await store.setting('voice')).toBe('b');
    await store.removeSetting('voice');
    expect(await store.setting('voice')).toBeNull();
  });

  it('bumps the revision and tells subscribers on writes', async () => {
    const [store] = await openStore();
    const before = store.revision();
    const listener = jest.fn();
    const stop = store.subscribe(listener);
    await store.record('articles', 'Tisch', true, 'der');
    expect(store.revision()).toBeGreaterThan(before);
    expect(listener).toHaveBeenCalledTimes(1);
    stop();
    await store.setSetting('a', 'b');
    expect(listener).toHaveBeenCalledTimes(1);
  });

  it('counts due items by its clock', async () => {
    const [store] = await openStore();
    await store.recordAttemptAt('articles', 'Tisch', { correct: true, answer: 'der' }, 1000);
    store.setClock(1000 + 86400 - 1);
    expect((await store.stats('articles')).due).toBe(0);
    store.setClock(1000 + 86400);
    expect((await store.stats('articles')).due).toBe(1);
    expect(store.now()).toBe(1000 + 86400);
    store.setClock(null);
    expect(Math.abs(store.now() - Date.now() / 1000)).toBeLessThan(2);
  });

  it('leaves the database as it was when a write fails', async () => {
    const [store, db] = await openStore();
    const before = store.revision();
    // The Leitner update fails, after the attempt's insert in the same transaction.
    db.sqlite.exec("CREATE TRIGGER fail BEFORE INSERT ON srs BEGIN SELECT RAISE(ABORT, 'no'); END");
    await expect(store.record('articles', 'Tisch', true, 'der')).rejects.toThrow('no');
    expect((await store.stats('articles')).attempts).toBe(0);
    expect(store.revision()).toBe(before);
  });
});

describe('the Progress queries', () => {
  it('give attempts with their details', async () => {
    const [store] = await openStore();
    const session = await store.startSession('irregular_verbs', 1_000);
    const parts: Parts = { praeteritum: true, partizip2: false, auxiliary: false };
    await store.recordAttemptAt(
      'irregular_verbs',
      'gehen',
      {
        correct: false,
        answer: 'ging | hat gegangen',
        session,
        firstTry: false,
        hinted: true,
        parts,
      },
      1_060,
    );
    await store.record('articles', 'Tisch', true, 'der');

    const rows = await store.attempts('irregular_verbs', null);
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({
      session,
      firstTry: false,
      hinted: true,
      parts,
      correct: false,
    });
    expect((await store.sessionStarts()).get(session)).toBe(1_000);

    const all = await store.attempts(null, null);
    expect(all).toHaveLength(2);
    expect(all[1]).toMatchObject({ drill: 'articles', firstTry: true, parts: null, correct: true });

    // Only today's attempt is on or after today.
    const today = await store.today();
    expect(await store.attempts(null, today)).toHaveLength(1);
    expect((await store.activeDays()).at(-1)).toBe(today);
  });

  it('read rows from before sessions as first tries, and skip unknown drills', async () => {
    const [store, db] = await openStore();
    db.sqlite.exec(`INSERT INTO attempts (drill, item, correct, answer, at) VALUES
      ('articles', 'Tisch', 1, 'der', 0), ('plurals', 'Tisch', 1, 'Tische', 0)`);
    expect(await store.attempts(null, null)).toEqual([
      {
        drill: 'articles',
        item: 'Tisch',
        correct: true,
        answer: 'der',
        at: 0,
        day: expect.any(Number),
        session: null,
        firstTry: true,
        hinted: false,
        parts: null,
      },
    ]);
  });

  it('give lesson runs and their group scores', async () => {
    const [store] = await openStore();
    const groups: GroupScore[] = [
      { kind: 'luecke', correct: 4, total: 5 },
      { kind: 'uebersetze', correct: 1, total: 3 },
    ];
    const t = now();
    await store.recordLessonRunAt('01/a', t - 300, groups, t);
    await store.recordLessonRunAt('01/a', t - 100, groups.slice(0, 1), t);

    const runs = await store.lessonRuns(null);
    expect(runs).toHaveLength(2);
    expect([runs[0]?.correct, runs[0]?.total, runs[0]?.seconds]).toEqual([5, 8, 300]);

    const scores = (await store.lessonGroupScores(null)).sort();
    // Stored under the desktop's names.
    expect(scores).toEqual([
      ['Lücke', 8, 10],
      ['Übersetze', 1, 3],
    ]);
    expect(await store.firstDay()).toBe(await store.today());
  });

  it('have no first day before any practice', async () => {
    const [store] = await openStore();
    expect(await store.firstDay()).toBeNull();
    expect(await store.activeDays()).toEqual([]);
  });

  it('count days in local time', async () => {
    const [store, db] = await openStore();
    // What SQLite takes as this machine's offset at that moment, as the store's days do.
    const at = 1_765_400_000;
    const local = db.sqlite
      .prepare("SELECT CAST(strftime('%s', ?, 'unixepoch', 'localtime') AS INTEGER) AS t")
      .get(at)?.['t'] as number;
    store.setClock(at);
    expect(await store.today()).toBe(Math.floor(local / 86400));
    // And JavaScript's idea of the offset agrees, so screens can compute days the same way.
    expect(local - at + new Date(at * 1000).getTimezoneOffset() * 60).toBe(0);
  });
});
