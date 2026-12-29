import { useCallback, useEffect, useReducer, useState } from 'react';

import { catalog } from '@/lib/drills';
import type { Drill } from '@/lib/practice/drill';
import { reviewSession } from '@/lib/practice/review';
import { Session, type Answer } from '@/lib/practice/session';
import { setupKeys, type Setup } from '@/lib/practice/setup';
import { useStore } from '@/lib/store';

/** One drill's sessions with `setup`, one after another, as a drill screen runs them. */
export type DrillSession = {
  /** `null` while the first session loads, or if it couldn't. */
  session: Session | null;
  /** Counts sessions, so each one starts fresh. */
  round: number;
  /** A failed load or save, to show above the drill. */
  error: string | null;
  /** An answer is being saved. */
  saving: boolean;
  /** Starts a new session with the same setup. */
  restart: () => void;
  /**
   * Records the current item's final outcome and moves on; resolves to whether it was saved. If
   * it wasn't, the item stays and `error` says why.
   */
  finish: (answer: Answer) => Promise<boolean>;
};

export function useDrillSession(drill: Drill, setup: Setup): DrillSession {
  const store = useStore();
  const [session, setSession] = useState<Session | null>(null);
  const [round, setRound] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  // A session is changed in place, as on the desktop; this re-renders after each answer.
  const [, changed] = useReducer((count: number) => count + 1, 0);

  const restart = useCallback(() => {
    setSession(null);
    setRound((round) => round + 1);
  }, []);

  useEffect(() => {
    let current = true;
    // The lesson review weights the items it hasn't seen and mixes its session.
    const start =
      drill === 'lesson_review'
        ? reviewSession(store, setup)
        : Session.create(drill, setupKeys(setup, catalog(drill)), store, setup.length);
    start.then(
      (next) => {
        if (!current) return;
        setSession(next);
        setError(null);
      },
      (err: unknown) => {
        if (!current) return;
        setSession(null);
        setError(`Couldn't load your progress: ${String(err)}`);
      },
    );
    return () => {
      current = false;
    };
  }, [drill, setup, store, round]);

  const finish = async (answer: Answer) => {
    if (!session) return false;
    setSaving(true);
    try {
      await session.finishCurrent(store, answer);
      setError(null);
      return true;
    } catch (err) {
      setError(`Couldn't save your answer: ${String(err)}`);
      return false;
    } finally {
      setSaving(false);
      changed();
    }
  };

  return { session, round, error, saving, restart, finish };
}
