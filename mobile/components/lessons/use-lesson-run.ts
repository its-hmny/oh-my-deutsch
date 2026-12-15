import { useReducer, useState } from 'react';

import type { Lesson } from '@/lib/course';
import { groupCorrect, Run } from '@/lib/practice/lesson';
import { useStore } from '@/lib/store';

export type Step = 'reading' | 'exercises' | 'summary';

/** One open lesson's runs, as its screen steps through them: read, the exercises, the summary. */
export type LessonRun = {
  step: Step;
  /** `null` until the first run starts. */
  run: Run | null;
  /** Counts runs, so each run's pages start fresh. */
  round: number;
  /** What's typed in each field of the run, by `"<group>-<item>"`, kept across pages. */
  texts: Map<string, string>;
  /** The run was started and hasn't reached its summary yet. */
  inProgress: boolean;
  /** The last scored run's correct answers and total. */
  scored: [number, number] | null;
  /** Saving the last scored run failed. */
  error: string | null;
  /** Goes back to the lesson's body; a run in progress waits. */
  read: () => void;
  /** From the body: back to the run in progress, or a new full run. */
  practise: () => void;
  /** A new full run. */
  startOver: () => void;
  /** A practice run of the items the run missed. */
  retryMissed: () => void;
  /** Runs `change` on the run, then re-renders. */
  update: (change: (run: Run) => void) => void;
  /** Checks what's typed in item `i` of group `g`. */
  check: (g: number, i: number, text: string) => void;
  /** Shows the summary, saving the run if it's scored. */
  finish: () => void;
};

export function useLessonRun(lesson: Lesson): LessonRun {
  const [step, setStep] = useState<Step>('reading');
  const [run, setRun] = useState<Run | null>(null);
  // A run is changed in place, as on the desktop; this re-renders after each change.
  const [, changed] = useReducer((count: number) => count + 1, 0);
  const [round, setRound] = useState(0);
  const [texts, setTexts] = useState(() => new Map<string, string>());
  const [inProgress, setInProgress] = useState(false);
  const [scored, setScored] = useState<[number, number] | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** When the current run started (Unix seconds), for the time practised in Progress. */
  const [startedAt, setStartedAt] = useState(0);
  const store = useStore();

  const start = (next: Run) => {
    setTexts(new Map());
    setRun(next);
    setRound((round) => round + 1);
    setStep('exercises');
    setInProgress(true);
    setStartedAt(store.now());
  };

  const update = (change: (run: Run) => void) => {
    if (!run) return;
    change(run);
    changed();
  };

  const finish = () => {
    if (!run) return;
    if (run.scored) {
      setScored([run.correct(), run.total()]);
      setError(null);
      const groups = run.groups.map((group) => ({
        kind: group.group.kind,
        correct: groupCorrect(group),
        total: group.items.length,
      }));
      store
        .recordLessonRun(lesson.id, startedAt, groups)
        .catch((err: unknown) => setError(`Couldn't save the result: ${String(err)}`));
    }
    setStep('summary');
    setInProgress(false);
  };

  return {
    step,
    run,
    round,
    texts,
    inProgress,
    scored,
    error,
    read: () => setStep('reading'),
    practise: () => (inProgress ? setStep('exercises') : start(Run.full(lesson))),
    startOver: () => start(Run.full(lesson)),
    retryMissed: () => {
      if (run) start(run.missed());
    },
    update,
    check: (g, i, text) => update((run) => run.checkTyped(g, i, text)),
    finish,
  };
}
