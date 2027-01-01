import { useRef, useState } from 'react';
import { ScrollView, View, type ScrollViewInstance } from 'react-native';

import { AnswerInput, type AnswerInputHandle } from '@/components/answer-input';
import {
  DetailsCard,
  FeedbackActions,
  PromptView,
  SessionHeader,
  VerdictLine,
} from '@/components/drills/kit';
import { useAnswerStep } from '@/components/drills/use-answer-step';
import type { DrillSession } from '@/components/drills/use-drill-session';
import { Footer } from '@/components/footer';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { checkTyped, details, drillLanguage, prompt, word } from '@/lib/drills';
import type { Drill } from '@/lib/practice/drill';
import type { Session } from '@/lib/practice/session';

/** The typed drills with one field: Prefix verbs, and Vocabulary in either direction. */
export type TypedDrill = Extract<Drill, 'prefix_verbs' | 'vocabulary_en_de' | 'vocabulary_de_en'>;

const PLACEHOLDERS: Record<TypedDrill, string> = {
  prefix_verbs: 'Type the English meaning…',
  vocabulary_en_de: 'Type the German word…',
  vocabulary_de_en: 'Type the English meaning…',
};

/**
 * A typed drill: type the answer and press return to check it, then return again for the next
 * item. After a miss, "I was right" counts it as correct (a typo, or a meaning that's missing).
 */
export function TypedSession({
  kind,
  session,
  drill,
}: {
  kind: TypedDrill;
  session: Session;
  drill: DrillSession;
}) {
  const [text, setText] = useState('');
  const input = useRef<AnswerInputHandle>(null);
  const scroll = useRef<ScrollViewInstance>(null);
  const step = useAnswerStep<{ answer: string; correct: boolean; wrongArticle: boolean }>(
    drill,
    scroll,
    () => {
      setText('');
      input.current?.focus();
    },
  );
  const { phase } = step;
  const key = session.current()!;
  const shown = prompt(kind, key);
  if (!shown) return null;

  const check = () => {
    if (phase.type !== 'answering') return;
    const answer = text.trim();
    if (answer === '') return;
    const result = checkTyped(kind, key, answer);
    if (!result) return;
    step.answer({
      answer,
      correct: result.verdict === 'correct',
      wrongArticle: result.wrongArticle,
    });
    // Keep the keyboard up, so the return key goes on (React Native for the web blurs on submit).
    requestAnimationFrame(() => input.current?.focus());
  };

  /** Records the item with its final outcome and shows the next one. */
  const next = (correct: boolean) => step.next(({ answer }) => ({ correct, answer }));

  const onReturn = () => (phase.type === 'answering' ? check() : next(phase.correct));

  const info = phase.type === 'feedback' ? details(kind, key) : null;
  const wrongArticle = phase.type === 'feedback' && phase.wrongArticle ? articleLine(key) : null;
  return (
    <View className="flex-1">
      <ScrollView
        ref={scroll}
        keyboardShouldPersistTaps="handled"
        contentContainerClassName="gap-6 p-4 pb-10"
      >
        <SessionHeader session={session} />
        <PromptView text={shown.text} level={shown.level} hint={step.hint(shown.hint)} />
        <AnswerInput
          ref={input}
          value={text}
          language={drillLanguage(kind)}
          onChangeText={setText}
          onSubmit={onReturn}
          returnKeyType={phase.type === 'answering' ? 'done' : 'next'}
          checked={phase.type === 'feedback' ? { correct: phase.correct } : null}
          placeholder={PLACEHOLDERS[kind]}
          autoFocus
          aria-label="Your answer"
        />
        {phase.type === 'feedback' && (
          <>
            <VerdictLine correct={phase.correct} detail={wrongArticle} />
            {info && <DetailsCard details={info} />}
          </>
        )}
      </ScrollView>
      <Footer>
        {phase.type === 'answering' ? (
          <Button
            size="lg"
            className="ml-auto min-w-28"
            onPress={check}
            disabled={text.trim() === ''}
          >
            <Text>Check</Text>
          </Button>
        ) : (
          <FeedbackActions
            onNext={() => next(phase.correct)}
            onOverride={phase.correct ? null : () => next(true)}
            disabled={drill.saving}
          />
        )}
      </Footer>
    </View>
  );
}

/** "Wrong article: it's der Hund.", for an English → German answer with the wrong article. */
function articleLine(key: string): string | null {
  const item = word(key);
  if (!item) return null;
  return `Wrong article: it's ${item.articles[0] ?? 'die'} ${item.key}.`;
}
