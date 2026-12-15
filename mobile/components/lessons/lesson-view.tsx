import { KeyboardAvoidingView, Platform } from 'react-native';

import { Exercises } from '@/components/lessons/exercises';
import { Reader } from '@/components/lessons/reader';
import { Summary } from '@/components/lessons/summary';
import { useLessonRun } from '@/components/lessons/use-lesson-run';
import type { Lesson } from '@/lib/course';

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
  const lessonRun = useLessonRun(lesson);
  const { run } = lessonRun;

  switch (lessonRun.step) {
    case 'reading':
      return (
        <Reader lesson={lesson} inProgress={lessonRun.inProgress} onStart={lessonRun.practise} />
      );
    case 'exercises':
      if (!run) return null;
      return (
        <KeyboardAvoidingView
          className="flex-1"
          behavior={Platform.OS === 'ios' ? 'padding' : 'height'}
        >
          <Exercises
            key={`${lessonRun.round}-${run.current}`}
            run={run}
            texts={lessonRun.texts}
            update={lessonRun.update}
            onCheck={lessonRun.check}
            onReading={lessonRun.read}
            onFinish={lessonRun.finish}
          />
        </KeyboardAvoidingView>
      );
    case 'summary':
      if (!run) return null;
      return (
        <Summary
          run={run}
          scored={lessonRun.scored}
          error={lessonRun.error}
          hasNext={hasNext}
          onReading={lessonRun.read}
          onStartOver={lessonRun.startOver}
          onRetryMissed={lessonRun.retryMissed}
          onNext={onNext}
        />
      );
  }
}
