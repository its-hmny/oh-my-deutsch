import { useMemo, useReducer, useRef, useState } from 'react';
import { ScrollView, View, type ScrollViewInstance } from 'react-native';

import { AnswerInput, type AnswerInputHandle } from '@/components/answer-input';
import {
  DetailsCard,
  FeedbackActions,
  HintRow,
  SessionHeader,
  VerdictLine,
} from '@/components/drills/kit';
import { useAnswerStep } from '@/components/drills/use-answer-step';
import type { DrillSession } from '@/components/drills/use-drill-session';
import { Footer } from '@/components/footer';
import { Blocks, Inlines } from '@/components/lessons/blocks';
import { ChoiceExercise, MatchingExercise } from '@/components/lessons/choices';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { answerLanguage, exerciseName } from '@/lib/course';
import { reviewEntries, reviewGroup, reviewItem } from '@/lib/course/review';
import { details } from '@/lib/drills';
import { gapCount, isComplete, isCorrect, Run } from '@/lib/practice/lesson';
import { reviewHint } from '@/lib/practice/review';
import type { Session } from '@/lib/practice/session';

/** What the answer was, for the attempt; whether it was right is in the run. */
type Feedback = { answer: string };

/**
 * The lesson review: one exercise item from a lesson done, with its group's context (type,
 * instructions, a Lesen text), answered as in the lesson: typed, picked, or a whole Zuordnen board.
 * The lesson checker (`lib/practice/lesson.ts`) judges it. Then the details, and Next.
 */
export function ReviewSession({ session, drill }: { session: Session; drill: DrillSession }) {
  const key = session.current()!;
  // A fresh run per item, which checks the answer; it changes in place, so `changed` re-renders.
  const item = reviewItem(key);
  const run = useMemo(
    () => (item ? new Run(false, [[reviewGroup(item), reviewEntries(item)]]) : null),
    // A retry of the same key later in the session gets a fresh run: `answered` changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [key, session.answered],
  );
  const [, changed] = useReducer((count: number) => count + 1, 0);
  const [text, setText] = useState('');
  const input = useRef<AnswerInputHandle>(null);
  const scroll = useRef<ScrollViewInstance>(null);
  const step = useAnswerStep<Feedback>(drill, scroll, () => {
    setText('');
    input.current?.focus();
  });
  const { phase } = step;
  if (!item || !run) return null;

  const group = reviewGroup(item);
  const runGroup = run.groups[0]!;
  const entry = runGroup.items[0]!;
  const correct = runGroup.items.every(isCorrect);
  const typed = entry.item.type === 'typed';

  const check = () => {
    if (phase.type !== 'answering') return;
    const answer = text.trim();
    if (!run.checkTyped(0, 0, answer)) return;
    step.answer({ answer });
    changed();
    // Keep the keyboard up, so the return key goes on (React Native for the web blurs on submit).
    requestAnimationFrame(() => input.current?.focus());
  };

  const pick = (option: number) => {
    if (phase.type !== 'answering') return;
    run.pick(0, 0, option);
    const label =
      entry.item.type === 'choice' ? entry.item.options[option] : ['richtig', 'falsch'][option];
    step.answer({ answer: label ?? '' });
    changed();
  };

  const matchRight = (index: number) => {
    run.selectRight(0, index);
    if (isComplete(runGroup) && phase.type === 'answering') {
      // What went wrong: the pairs matched only after a wrong guess.
      const missed = runGroup.items.flatMap((pair) =>
        !isCorrect(pair) && pair.item.type === 'pair' ? [pair.item.left] : [],
      );
      step.answer({ answer: missed.length === 0 ? '' : `missed ${missed.join(', ')}` });
    }
    changed();
  };

  /** Records the item with its final outcome and shows the next one. */
  const next = (right: boolean) => step.next(({ answer }) => ({ correct: right, answer }));

  const instructions =
    group.kind === 'konjugiere' ? `Conjugate ${group.instructions}` : group.instructions;
  const info = phase.type === 'feedback' ? details('lesson_review', key) : null;
  const wrote =
    phase.type === 'feedback' && typed && !correct ? `You wrote: ${phase.answer}` : null;

  let answer: React.ReactNode;
  switch (entry.item.type) {
    case 'typed':
      answer = (
        <AnswerInput
          ref={input}
          value={text}
          language={answerLanguage(group)}
          onChangeText={setText}
          onSubmit={() => (phase.type === 'answering' ? check() : next(correct))}
          returnKeyType={phase.type === 'answering' ? 'done' : 'next'}
          checked={phase.type === 'feedback' ? { correct } : null}
          placeholder={gapCount(entry.item) > 1 ? 'Answers, separated by commas' : 'Your answer'}
          autoFocus
          aria-label="Your answer"
        />
      );
      break;
    case 'choice':
    case 'trueFalse':
      answer = (
        <ChoiceExercise number={null} item={entry.item} answer={entry.answer} onPick={pick} />
      );
      break;
    case 'pair':
      answer = (
        <MatchingExercise
          group={runGroup}
          onLeft={(index) => {
            run.selectLeft(0, index);
            changed();
          }}
          onRight={matchRight}
        />
      );
  }

  return (
    <View className="flex-1">
      <ScrollView
        ref={scroll}
        keyboardShouldPersistTaps="handled"
        contentContainerClassName="gap-6 p-4 pb-10"
      >
        <SessionHeader session={session} />
        <View className="gap-3">
          <View className="flex-row flex-wrap items-center gap-2">
            <Badge variant="secondary">
              <Text>{exerciseName(group.kind)}</Text>
            </Badge>
            <Text variant="muted" className="shrink">
              {instructions}
            </Text>
            <Badge variant="outline">
              <Text>{item.lesson.level}</Text>
            </Badge>
          </View>
          {group.text && (
            <View className="rounded-md bg-muted p-4">
              <Blocks blocks={group.text} />
            </View>
          )}
          {entry.item.type !== 'pair' && (
            <Text role="heading" aria-level={1} className="text-xl font-semibold">
              {entry.item.prompt}
              {entry.item.type === 'typed' && entry.item.hint && (
                <Text className="text-base font-normal text-muted-foreground">
                  {' ('}
                  <Inlines content={entry.item.hint} />)
                </Text>
              )}
            </Text>
          )}
          {answer}
          <HintRow hint={step.hint(reviewHint(key))} />
        </View>
        {phase.type === 'feedback' && (
          <>
            <VerdictLine correct={correct} detail={wrote} />
            {info && <DetailsCard details={info} />}
          </>
        )}
      </ScrollView>
      <Footer>
        {phase.type === 'feedback' ? (
          <FeedbackActions
            onNext={() => next(correct)}
            onOverride={typed && !correct ? () => next(true) : null}
            disabled={drill.saving}
          />
        ) : typed ? (
          <Button
            size="lg"
            className="ml-auto min-w-28"
            onPress={check}
            disabled={text.trim() === ''}
          >
            <Text>Check</Text>
          </Button>
        ) : (
          <Text variant="muted" className="ml-auto">
            {entry.item.type === 'pair' ? 'Match every pair' : 'Pick an answer'}
          </Text>
        )}
      </Footer>
    </View>
  );
}
