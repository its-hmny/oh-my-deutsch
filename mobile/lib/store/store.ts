// Persistent progress: every attempt plus a Leitner box per item. A port of the desktop's
// desktop/src/store/mod.rs and stats.rs, without the chat history, on the same tables
// (migrations/), so a backup moves between the apps.
//
// Items are identified by `(drill, key)`, where `key` is the entry's unique field in the
// content (noun `word`, prefix `verb`, irregular `infinitive`, vocabulary `key`). Times are Unix
// seconds. Drill attempts belong to a session; lesson runs get one too, so Progress can tell
// first tries from retries and estimate time practised.
//
// Days are *local* calendar days, numbered from 1970-01-01: the local wall-clock time read as
// if it were UTC, divided by a day. SQLite applies the time zone, as on the desktop, so day
// boundaries follow the learner's clock.

import type { ExerciseKind } from '@/lib/course/types';

import { migrate, type Database } from '@/lib/db';
import { parseDrill, type Drill } from '@/lib/practice/drill';

import { dueAt, MAX_BOX, nextBox } from './leitner';

/** Aggregate numbers for one drill. */
export type DrillStats = {
  attempts: number;
  correct: number;
  /** Distinct items answered at least once. */
  seen: number;
  /** Items in the top Leitner box. */
  mastered: number;
  /** Seen items whose review is due now. */
  due: number;
};

/** Results of a lesson's exercises across all runs. */
export type LessonProgress = {
  runs: number;
  /** Best score so far, as `[correct, total]`. */
  best: [correct: number, total: number];
  lastAt: number;
};

/** One answer to record, see {@link Store.recordAttempt}. Missing fields are `false` or `null`. */
export type Attempt = {
  correct: boolean;
  answer: string;
  /** The session it belongs to, from {@link Store.startSession}. */
  session?: number | null;
  /** `false` for an in-session retry of an item answered wrong earlier. */
  firstTry?: boolean;
  /** The hint was revealed before answering. */
  hinted?: boolean;
  /** Per-part results of an irregular verbs answer. */
  parts?: Parts | null;
};

/** Which parts of an irregular verbs answer were right. */
export type Parts = {
  praeteritum: boolean;
  partizip2: boolean;
  /** `null` when no auxiliary was typed (it's optional). */
  auxiliary: boolean | null;
};

/** Score of one exercise group in a lesson run. */
export type GroupScore = {
  kind: ExerciseKind;
  correct: number;
  total: number;
};

/** Leitner state of one item. */
export type ItemState = {
  leitnerBox: number;
  dueAt: number;
};

/** One drill attempt, for Progress. */
export type AttemptRow = {
  drill: Drill;
  item: string;
  correct: boolean;
  answer: string;
  at: number;
  day: number;
  session: number | null;
  /** Attempts from before sessions were tracked count as first tries. */
  firstTry: boolean;
  hinted: boolean;
  parts: Parts | null;
};

/** One scored lesson run, for Progress. */
export type LessonRunRow = {
  lesson: string;
  correct: number;
  total: number;
  day: number;
  /** Seconds from starting the exercises to finishing them; `null` for runs from before sessions. */
  seconds: number | null;
};

/**
 * The name each exercise kind is stored under in `lesson_run_groups.kind`, as the desktop's
 * `ExerciseKind::name()` writes it. `lessonGroupScores` returns these names.
 */
export const EXERCISE_KIND_NAMES: Readonly<Record<ExerciseKind, string>> = {
  luecke: 'Lücke',
  auswahl: 'Auswahl',
  uebersetze: 'Übersetze',
  ordne: 'Ordne',
  umformen: 'Umformen',
  konjugiere: 'Konjugiere',
  zuordnen: 'Zuordnen',
  lesen: 'Lesen',
};

/** The current time in Unix seconds, from the system clock. */
export function now(): number {
  return Math.floor(Date.now() / 1000);
}

/** The local day of a Unix timestamp column or value, as an SQL expression. */
const localDay = (at: string) =>
  `(CAST(strftime('%s', ${at}, 'unixepoch', 'localtime') AS INTEGER) / 86400)`;

/** SQLite has no booleans: they're stored as 0 and 1. */
const bit = (value: boolean) => (value ? 1 : 0);

/** The JSON the desktop stores in `attempts.parts`, keys in its order. */
const partsJson = ({ praeteritum, partizip2, auxiliary }: Parts) =>
  JSON.stringify({ praeteritum, partizip2, auxiliary });

export class Store {
  /** Bumped on every write, so screens can reload what they derive from the store. */
  private writes = 0;
  /** A fixed "now" instead of the system clock, see {@link Store.setClock}. */
  private clock: number | null = null;
  private readonly listeners = new Set<() => void>();

  /**
   * A store on a database that's already migrated, as `SQLiteProvider`'s `onInit` does in
   * app/_layout.tsx. Use {@link Store.open} for one that may not be.
   */
  constructor(private readonly db: Database) {}

  /** Brings `db` up to the latest schema and opens a store on it. */
  static async open(db: Database): Promise<Store> {
    await migrate(db);
    return new Store(db);
  }

  /** Pins the store's clock to `now` (Unix seconds), for tests. */
  setClock(now: number | null) {
    this.clock = now;
  }

  /** The current time in Unix seconds: the system clock, or the one set with {@link setClock}. */
  now(): number {
    return this.clock ?? now();
  }

  /** Changes whenever the store is written to. */
  revision = (): number => this.writes;

  /** Calls `listener` after every write; returns the function that stops it. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  private changed() {
    this.writes += 1;
    for (const listener of this.listeners) listener();
  }

  // Drill answers.

  /** Opens a session for `source` (a drill's id), started at `startedAt`; returns its id. */
  async startSession(source: string, startedAt: number): Promise<number> {
    const { lastInsertRowId } = await this.db.runAsync(
      'INSERT INTO sessions (source, started_at, ended_at) VALUES (?, ?, ?)',
      [source, startedAt, startedAt],
    );
    this.changed();
    return lastInsertRowId;
  }

  /** Records a first-try attempt outside any session and updates the item's Leitner box. */
  record(drill: Drill, item: string, correct: boolean, answer: string): Promise<ItemState> {
    return this.recordAttempt(drill, item, { correct, answer, firstTry: true });
  }

  /** Records an attempt, updates the item's Leitner box and the session's end time. */
  recordAttempt(drill: Drill, item: string, attempt: Attempt): Promise<ItemState> {
    return this.recordAttemptAt(drill, item, attempt, this.now());
  }

  /** {@link recordAttempt} at a given time, for tests. */
  async recordAttemptAt(
    drill: Drill,
    item: string,
    attempt: Attempt,
    now: number,
  ): Promise<ItemState> {
    let state: ItemState | undefined;
    await this.db.withExclusiveTransactionAsync(async (txn) => {
      const current = await txn.getFirstAsync<{ box: number }>(
        'SELECT box FROM srs WHERE drill = ? AND item = ?',
        [drill, item],
      );
      const leitnerBox = nextBox(current?.box ?? null, attempt.correct);
      state = { leitnerBox, dueAt: dueAt(leitnerBox, now) };
      const session = attempt.session ?? null;
      await txn.runAsync(
        `INSERT INTO attempts (drill, item, correct, answer, at, session_id, first_try, hinted, parts)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        [
          drill,
          item,
          bit(attempt.correct),
          attempt.answer,
          now,
          session,
          bit(attempt.firstTry ?? false),
          bit(attempt.hinted ?? false),
          attempt.parts ? partsJson(attempt.parts) : null,
        ],
      );
      if (session !== null) {
        await txn.runAsync('UPDATE sessions SET ended_at = ? WHERE id = ?', [now, session]);
      }
      await txn.runAsync(
        `INSERT INTO srs (drill, item, box, due_at) VALUES (?, ?, ?, ?)
         ON CONFLICT (drill, item) DO UPDATE SET box = excluded.box, due_at = excluded.due_at`,
        [drill, item, state.leitnerBox, state.dueAt],
      );
    });
    this.changed();
    return state!;
  }

  /** Leitner state of an item, or `null` if it was never answered. */
  async itemState(drill: Drill, item: string): Promise<ItemState | null> {
    const row = await this.db.getFirstAsync<{ box: number; due_at: number }>(
      'SELECT box, due_at FROM srs WHERE drill = ? AND item = ?',
      [drill, item],
    );
    return row && { leitnerBox: row.box, dueAt: row.due_at };
  }

  /** Every item of the drill that has been answered at least once, with its state, by key. */
  async itemStates(drill: Drill): Promise<Map<string, ItemState>> {
    const rows = await this.db.getAllAsync<{ item: string; box: number; due_at: number }>(
      'SELECT item, box, due_at FROM srs WHERE drill = ?',
      [drill],
    );
    return new Map(rows.map((row) => [row.item, { leitnerBox: row.box, dueAt: row.due_at }]));
  }

  async stats(drill: Drill): Promise<DrillStats> {
    const answers = await this.db.getFirstAsync<{ attempts: number; correct: number }>(
      'SELECT COUNT(*) AS attempts, COALESCE(SUM(correct), 0) AS correct FROM attempts WHERE drill = ?',
      [drill],
    );
    const items = await this.db.getFirstAsync<{ seen: number; mastered: number; due: number }>(
      `SELECT COUNT(*) AS seen,
              COALESCE(SUM(box = ?), 0) AS mastered,
              COALESCE(SUM(due_at <= ?), 0) AS due
       FROM srs WHERE drill = ?`,
      [MAX_BOX, this.now(), drill],
    );
    return {
      attempts: answers?.attempts ?? 0,
      correct: answers?.correct ?? 0,
      seen: items?.seen ?? 0,
      mastered: items?.mastered ?? 0,
      due: items?.due ?? 0,
    };
  }

  // Lessons.

  /**
   * Records a completed run through a lesson's exercises, started at `startedAt`, with one
   * score per exercise group. `lesson` is the lesson's `id`.
   */
  recordLessonRun(lesson: string, startedAt: number, groups: readonly GroupScore[]) {
    return this.recordLessonRunAt(lesson, startedAt, groups, this.now());
  }

  /** {@link recordLessonRun} finished at a given time, for tests. */
  async recordLessonRunAt(
    lesson: string,
    startedAt: number,
    groups: readonly GroupScore[],
    now: number,
  ): Promise<void> {
    const correct = groups.reduce((sum, group) => sum + group.correct, 0);
    const total = groups.reduce((sum, group) => sum + group.total, 0);
    await this.db.withExclusiveTransactionAsync(async (txn) => {
      const session = await txn.runAsync(
        "INSERT INTO sessions (source, started_at, ended_at) VALUES ('lesson', ?, ?)",
        [Math.min(startedAt, now), now],
      );
      const run = await txn.runAsync(
        'INSERT INTO lesson_runs (lesson, correct, total, at, session_id) VALUES (?, ?, ?, ?, ?)',
        [lesson, correct, total, now, session.lastInsertRowId],
      );
      for (const [ix, group] of groups.entries()) {
        await txn.runAsync(
          'INSERT INTO lesson_run_groups (run_id, group_ix, kind, correct, total) VALUES (?, ?, ?, ?, ?)',
          [run.lastInsertRowId, ix, EXERCISE_KIND_NAMES[group.kind], group.correct, group.total],
        );
      }
    });
    this.changed();
  }

  /** Progress of every lesson that has been run at least once, by lesson id. */
  async lessonProgress(): Promise<Map<string, LessonProgress>> {
    const rows = await this.db.getAllAsync<{
      lesson: string;
      runs: number;
      last_at: number;
      best_correct: number;
      best_total: number;
    }>(
      `SELECT lesson, COUNT(*) AS runs, MAX(at) AS last_at,
              (SELECT correct FROM lesson_runs b WHERE b.lesson = a.lesson
               ORDER BY CAST(correct AS REAL) / MAX(total, 1) DESC, at DESC LIMIT 1) AS best_correct,
              (SELECT total FROM lesson_runs b WHERE b.lesson = a.lesson
               ORDER BY CAST(correct AS REAL) / MAX(total, 1) DESC, at DESC LIMIT 1) AS best_total
       FROM lesson_runs a GROUP BY lesson`,
      [],
    );
    return new Map(
      rows.map((row) => [
        row.lesson,
        { runs: row.runs, best: [row.best_correct, row.best_total], lastAt: row.last_at },
      ]),
    );
  }

  // Setups and settings.

  /** The setup `drill` last started with, as saved by {@link setDrillSetup}. */
  async drillSetup(drill: Drill): Promise<string | null> {
    const row = await this.db.getFirstAsync<{ setup: string }>(
      'SELECT setup FROM drill_setups WHERE drill = ?',
      [drill],
    );
    return row?.setup ?? null;
  }

  /** Remembers `drill`'s setup, an opaque JSON string owned by the drill setup code. */
  async setDrillSetup(drill: Drill, setup: string): Promise<void> {
    await this.db.runAsync(
      `INSERT INTO drill_setups (drill, setup) VALUES (?, ?)
       ON CONFLICT (drill) DO UPDATE SET setup = excluded.setup`,
      [drill, setup],
    );
    this.changed();
  }

  /** A setting saved with {@link setSetting}. */
  async setting(key: string): Promise<string | null> {
    const row = await this.db.getFirstAsync<{ value: string }>(
      'SELECT value FROM settings WHERE key = ?',
      [key],
    );
    return row?.value ?? null;
  }

  async setSetting(key: string, value: string): Promise<void> {
    await this.db.runAsync(
      `INSERT INTO settings (key, value) VALUES (?, ?)
       ON CONFLICT (key) DO UPDATE SET value = excluded.value`,
      [key, value],
    );
    this.changed();
  }

  async removeSetting(key: string): Promise<void> {
    await this.db.runAsync('DELETE FROM settings WHERE key = ?', [key]);
    this.changed();
  }

  // Progress: read-only rows, which the Progress screens group and bucket, since content
  // (levels, articles, prefixes, …) isn't in the database. The desktop's store/stats.rs.

  /** Today's local day. */
  async today(): Promise<number> {
    const row = await this.db.getFirstAsync<{ day: number }>(`SELECT ${localDay('?')} AS day`, [
      this.now(),
    ]);
    return row!.day;
  }

  /** The first local day with any practice, or `null` before the first answer. */
  async firstDay(): Promise<number | null> {
    const row = await this.db.getFirstAsync<{ day: number | null }>(
      `SELECT MIN(day) AS day FROM (SELECT ${localDay('MIN(at)')} AS day FROM attempts
                                   UNION ALL SELECT ${localDay('MIN(at)')} FROM lesson_runs)`,
      [],
    );
    return row?.day ?? null;
  }

  /** Every local day with at least one drill answer or lesson run, ascending. */
  async activeDays(): Promise<number[]> {
    const rows = await this.db.getAllAsync<{ day: number }>(
      `SELECT ${localDay('at')} AS day FROM attempts
       UNION SELECT ${localDay('at')} FROM lesson_runs ORDER BY day`,
      [],
    );
    return rows.map((row) => row.day);
  }

  /**
   * Attempts of one drill (or all, for `null`), on or after local day `from` (or all time, for
   * `null`), oldest first. Rows of a drill this build doesn't know are skipped.
   */
  async attempts(drill: Drill | null, from: number | null): Promise<AttemptRow[]> {
    const rows = await this.db.getAllAsync<{
      drill: string;
      item: string;
      correct: number;
      answer: string;
      at: number;
      day: number;
      session_id: number | null;
      first_try: number;
      hinted: number;
      praeteritum: number | null;
      partizip2: number | null;
      auxiliary: number | null;
    }>(
      `SELECT drill, item, correct, answer, at, ${localDay('at')} AS day, session_id,
              COALESCE(first_try, 1) AS first_try, COALESCE(hinted, 0) AS hinted,
              json_extract(parts, '$.praeteritum') AS praeteritum,
              json_extract(parts, '$.partizip2') AS partizip2,
              json_extract(parts, '$.auxiliary') AS auxiliary
       FROM attempts
       WHERE (? IS NULL OR drill = ?) AND (? IS NULL OR day >= ?)
       ORDER BY id`,
      [drill, drill, from, from],
    );
    return rows.flatMap((row) => {
      const known = parseDrill(row.drill);
      if (!known) return [];
      const parts =
        row.praeteritum === null || row.partizip2 === null
          ? null
          : {
              praeteritum: Boolean(row.praeteritum),
              partizip2: Boolean(row.partizip2),
              auxiliary: row.auxiliary === null ? null : Boolean(row.auxiliary),
            };
      return [
        {
          drill: known,
          item: row.item,
          correct: Boolean(row.correct),
          answer: row.answer,
          at: row.at,
          day: row.day,
          session: row.session_id,
          firstTry: Boolean(row.first_try),
          hinted: Boolean(row.hinted),
          parts,
        },
      ];
    });
  }

  /** When each drill session started, by session id. */
  async sessionStarts(): Promise<Map<number, number>> {
    const rows = await this.db.getAllAsync<{ id: number; started_at: number }>(
      "SELECT id, started_at FROM sessions WHERE source != 'lesson'",
      [],
    );
    return new Map(rows.map((row) => [row.id, row.started_at]));
  }

  /** Scored lesson runs on or after local day `from` (or all time, for `null`), oldest first. */
  async lessonRuns(from: number | null): Promise<LessonRunRow[]> {
    const rows = await this.db.getAllAsync<{
      lesson: string;
      correct: number;
      total: number;
      day: number;
      seconds: number | null;
    }>(
      `SELECT r.lesson, r.correct, r.total, ${localDay('r.at')} AS day,
              s.ended_at - s.started_at AS seconds
       FROM lesson_runs r LEFT JOIN sessions s ON s.id = r.session_id
       WHERE ? IS NULL OR day >= ?
       ORDER BY r.id`,
      [from, from],
    );
    return rows.map(({ lesson, correct, total, day, seconds }) => ({
      lesson,
      correct,
      total,
      day,
      seconds,
    }));
  }

  /**
   * `[exercise kind name, correct, total]` per exercise kind of the lesson runs on or after
   * local day `from` (or all time, for `null`). The names are {@link EXERCISE_KIND_NAMES}'.
   */
  async lessonGroupScores(
    from: number | null,
  ): Promise<[kind: string, correct: number, total: number][]> {
    const rows = await this.db.getAllAsync<{ kind: string; correct: number; total: number }>(
      `SELECT g.kind, SUM(g.correct) AS correct, SUM(g.total) AS total
       FROM lesson_run_groups g JOIN lesson_runs r ON r.id = g.run_id
       WHERE ? IS NULL OR ${localDay('r.at')} >= ?
       GROUP BY g.kind`,
      [from, from],
    );
    return rows.map((row) => [row.kind, row.correct, row.total]);
  }
}
