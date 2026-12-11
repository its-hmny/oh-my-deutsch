import { useReducer, useState } from 'react';
import { KeyboardAvoidingView, Platform } from 'react-native';

import { Exercises } from '@/components/lessons/exercises';
import { Reader } from '@/components/lessons/reader';
import { Summary } from '@/components/lessons/summary';
import type { Lesson } from '@/lib/course';
import { groupCorrect, Run } from '@/lib/practice/lesson';
import { useStore } from '@/lib/store';

type Step = 'reading' | 'exercises' | 'summary';

/**
 * One open lesson, in three steps: read the body, work through the exercise groups one page at a
 * time, then see the summary.
 */
export function LessonView({
  lesson,
  hasNext,
  onNext,
}: {
  lesson: Lesson;
  hasNext: boolean;
  onNext: () => void;
}) {
  const [step, setStep] = useState<Step>('reading');
  const [run, setRun] = useState<Run | null>(null);
  // A run is changed in place, as on the desktop; this re-renders after each change.
  const [, changed] = useReducer((count: number) => count + 1, 0);
  /** Counts runs, so each run's pages start fresh. */
  const [round, setRound] = useState(0);
  const [texts, setTexts] = useState(() => new Map<string, string>());
  /** The run was started and hasn't reached its summary yet. */
  const [inProgress, setInProgress] = useState(false);
  const [scored, setScored] = useState<[number, number] | null>(null);
  /** Saving the last scored run failed. */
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

  switch (step) {
    case 'reading':
      return (
        <Reader
          lesson={lesson}
          inProgress={inProgress}
          onStart={() => (inProgress ? setStep('exercises') : start(Run.full(lesson)))}
        />
      );
    case 'exercises':
      if (!run) return null;
      return (
        <KeyboardAvoidingView
          className="flex-1"
          behavior={Platform.OS === 'ios' ? 'padding' : 'height'}
        >
          <Exercises
            key={`${round}-${run.current}`}
            run={run}
            texts={texts}
            update={update}
            onCheck={(g, i, text) => update((run) => run.checkTyped(g, i, text))}
            onReading={() => setStep('reading')}
            onFinish={finish}
          />
        </KeyboardAvoidingView>
      );
    case 'summary':
      if (!run) return null;
      return (
        <Summary
          run={run}
          scored={scored}
          error={error}
          hasNext={hasNext}
          onReading={() => setStep('reading')}
          onStartOver={() => start(Run.full(lesson))}
          onRetryMissed={() => start(run.missed())}
          onNext={onNext}
        />
      );
  }
}
