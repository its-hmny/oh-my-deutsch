// A practice session: an ordered queue of item keys drawn from one drill. A port of the desktop's
// desktop/src/practice/session.rs. Both apps run the cases in helpers/parity/session.json.
//
// A `Session` is changed in place, as on the desktop: a screen keeps one and re-renders after
// each answer.

import type { Attempt, Store } from '@/lib/store';

import type { Drill } from './drill';
import { compareCodePoints } from './setup';

/** Wrong answers come back after this many other items (or at the end, if fewer remain). */
export const RETRY_GAP = 3;

/** What a drill fills in of an answer; the session adds its store session and `firstTry`. */
export type Answer = Omit<Attempt, 'session' | 'firstTry'>;

export class Session {
  /** Answers recorded, retries included. */
  answered = 0;
  correct = 0;
  /** Distinct items answered correctly on their first attempt. */
  firstTry = 0;
  /** Keys answered wrong at least once, in the order they were first missed. */
  private readonly missedKeys: string[] = [];
  /** The store's session id, created with the first answer so unanswered sessions leave none. */
  private storeSession: number | null = null;
  /** The answer being saved, so a second tap doesn't record the next item too. */
  private saving: Promise<void> | null = null;

  private constructor(
    readonly drill: Drill,
    /** The keys the session was drawn from, e.g. the drill's items that match its setup. */
    private readonly poolKeys: readonly string[],
    private readonly queue: string[],
    private readonly startedAt: number,
  ) {}

  /**
   * Picks up to `size` items from `keys`: due items first (most overdue first), then never-seen
   * items in random order, then the weakest of the rest. `random` stands in for `Math.random`.
   */
  static create(
    drill: Drill,
    keys: Iterable<string>,
    store: Store,
    size: number,
    random: () => number = Math.random,
  ): Promise<Session> {
    return Session.withUnseenOrder(drill, keys, store, size, (unseen) => shuffle(unseen, random));
  }

  /**
   * {@link Session.create}, with the never-seen items put in order by `orderUnseen` instead of
   * shuffled, e.g. weighted towards the items that need it most.
   */
  static async withUnseenOrder(
    drill: Drill,
    keys: Iterable<string>,
    store: Store,
    size: number,
    orderUnseen: (unseen: string[]) => string[] | void,
  ): Promise<Session> {
    const states = await store.itemStates(drill);
    const now = store.now();

    const pool = [...keys];
    const due: { dueAt: number; key: string }[] = [];
    const unseen: string[] = [];
    const rest: { leitnerBox: number; dueAt: number; key: string }[] = [];
    for (const key of pool) {
      const state = states.get(key);
      if (!state) unseen.push(key);
      else if (state.dueAt <= now) due.push({ dueAt: state.dueAt, key });
      else rest.push({ ...state, key });
    }
    due.sort((a, b) => a.dueAt - b.dueAt || compareCodePoints(a.key, b.key));
    const ordered = orderUnseen(unseen) ?? unseen;
    rest.sort(
      (a, b) => a.leitnerBox - b.leitnerBox || a.dueAt - b.dueAt || compareCodePoints(a.key, b.key),
    );

    const queue = [...due.map(({ key }) => key), ...ordered, ...rest.map(({ key }) => key)];
    return new Session(drill, pool, queue.slice(0, Math.max(0, size)), now);
  }

  /**
   * Moves `key` to the front of the queue, adding it if it wasn't drawn, e.g. to practise a word
   * the learner just got wrong elsewhere.
   */
  putFirst(key: string) {
    const ix = this.queue.indexOf(key);
    if (ix >= 0) this.queue.splice(ix, 1);
    this.queue.unshift(key);
  }

  /** Shuffles the queue, so a session drawn from several sources comes mixed. */
  shuffle(random: () => number = Math.random) {
    shuffle(this.queue, random);
  }

  /** The keys the session was drawn from. */
  pool(): readonly string[] {
    return this.poolKeys;
  }

  /** Key of the item to show, or `null` once the session is over. */
  current(): string | null {
    return this.queue[0] ?? null;
  }

  remaining(): number {
    return this.queue.length;
  }

  /** The queue, current item first. */
  queued(): readonly string[] {
    return this.queue;
  }

  /** Keys answered wrong at least once in this session. */
  missed(): readonly string[] {
    return this.missedKeys;
  }

  /**
   * Records the final outcome of the current item and moves on.
   *
   * Call this once the learner has seen the feedback, so an "I was right" override can flip
   * `correct` first. Wrong items are re-queued in this session. While an answer is being saved,
   * another call waits for it and records nothing.
   */
  finishCurrent(store: Store, answer: Answer): Promise<void> {
    if (this.saving) return this.saving;
    this.saving = this.record(store, answer).finally(() => {
      this.saving = null;
    });
    return this.saving;
  }

  private async record(store: Store, answer: Answer): Promise<void> {
    const key = this.queue[0];
    if (key === undefined) return;
    this.storeSession ??= await store.startSession(this.drill, this.startedAt);
    const firstAttempt = !this.missedKeys.includes(key);
    // Save first, so a failed write leaves the item queued and the score untouched.
    await store.recordAttempt(this.drill, key, {
      ...answer,
      session: this.storeSession,
      firstTry: firstAttempt,
    });
    this.queue.shift();

    this.answered += 1;
    if (answer.correct) {
      this.correct += 1;
      if (firstAttempt) this.firstTry += 1;
    } else {
      if (firstAttempt) this.missedKeys.push(key);
      this.queue.splice(Math.min(RETRY_GAP, this.queue.length), 0, key);
    }
  }
}

/** Shuffles `items` in place (Fisher–Yates), as the desktop's `fastrand::shuffle`. */
function shuffle<T>(items: T[], random: () => number) {
  for (let i = items.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [items[i], items[j]] = [items[j]!, items[i]!];
  }
}
