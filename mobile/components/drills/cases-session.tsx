import { useRef } from 'react';
import { ScrollView, View, type ScrollViewInstance } from 'react-native';

import { CaseGrid } from '@/components/drills/case-grid';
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
import { Badge } from '@/components/ui/badge';
import { Text } from '@/components/ui/text';
import { details } from '@/lib/drills';
import { capitalise, cellId, split, type Cell } from '@/lib/drills/cases';
import {
  diagnosis,
  expected,
  formAt,
  hint,
  judge,
  question,
  rightForm,
  type Question,
} from '@/lib/practice/cases';
import type { Session } from '@/lib/practice/session';
import { cn } from '@/lib/utils';

/**
 * The cases drill: a sentence with a gap and the cue word under it, a grid of cases × genders to
 * pick the form from, then what went wrong and the chain from trigger to form.
 */
export function CasesSession({ session, drill }: { session: Session; drill: DrillSession }) {
  const scroll = useRef<ScrollViewInstance>(null);
  const step = useAnswerStep<{ picked: Cell }>(drill, scroll);
  const { phase } = step;
  const key = session.current()!;
  const item = question(key);
  if (!item) return null;

  const picked = phase.type === 'feedback' ? phase.picked : null;
  const judgement = picked ? judge(item, picked) : null;
  const next = () =>
    step.next(({ picked }) => ({
      correct: judge(item, picked).type === 'correct',
      answer: cellId(picked),
    }));

  const info = phase.type === 'feedback' ? details('cases', key) : null;
  return (
    <View className="flex-1">
      <ScrollView ref={scroll} contentContainerClassName="gap-6 p-4 pb-10">
        <SessionHeader session={session} />
        <View className="gap-2">
          <View className="flex-row items-start gap-3">
            <SentenceView item={item} answered={picked !== null} />
            <Badge variant="secondary" className="mt-1">
              <Text>{item.sentence.level}</Text>
            </Badge>
          </View>
          <HintRow hint={step.hint(hint(item))} />
        </View>
        <CaseGrid
          formAt={(cell) => formAt(item, cell)}
          expected={expected(item)}
          picked={picked}
          slip={judgement?.type === 'slip'}
          onPick={(cell) => {
            if (formAt(item, cell) !== null) step.answer({ picked: cell });
          }}
        />
        {picked && judgement && (
          <>
            <VerdictLine correct={judgement.type === 'correct'} slip={judgement.type === 'slip'} />
            {diagnosis(item, picked).length > 0 && (
              <View className="gap-1">
                {diagnosis(item, picked).map((line) => (
                  <Text key={line}>{line}</Text>
                ))}
              </View>
            )}
            {info && <DetailsCard details={info} />}
          </>
        )}
      </ScrollView>
      {phase.type === 'feedback' && (
        <Footer>
          <FeedbackActions onNext={next} disabled={drill.saving} />
        </Footer>
      )}
    </View>
  );
}

/**
 * The sentence, wrapping word by word, with the gap as a bordered slot and the cue word under it.
 * After answering, the slot holds the right form, so the sentence reads complete.
 */
function SentenceView({ item, answered }: { item: Question; answered: boolean }) {
  const [before, after] = split(item.sentence);
  const words = (text: string) => text.split(' ').filter((word) => word !== '');
  const form = rightForm(item);
  const shown = before.trim() === '' ? capitalise(form) : form;
  return (
    <View
      role="heading"
      aria-level={1}
      aria-label={`${before}${answered ? shown : `blank (${item.cue})`}${after}`}
      className="flex-1 flex-row flex-wrap items-start gap-x-2 gap-y-1"
    >
      {words(before).map((word, ix) => (
        <Text key={`b${ix}`} className="text-2xl font-semibold">
          {word}
        </Text>
      ))}
      <View className="items-center">
        <View
          className={cn(
            'min-w-20 items-center border-b-2 px-2',
            answered ? 'border-success' : 'border-muted-foreground',
          )}
        >
          <Text className={cn('text-2xl font-semibold', answered ? 'text-success' : 'opacity-0')}>
            {answered ? shown : 'der'}
          </Text>
        </View>
        <Text className="text-sm text-muted-foreground">({item.cue})</Text>
      </View>
      {words(after).map((word, ix) => (
        <Text key={`a${ix}`} className="text-2xl font-semibold">
          {word}
        </Text>
      ))}
    </View>
  );
}
