import { CircleCheck, CircleX } from 'lucide-react-native';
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
import type { DrillSession } from '@/components/drills/use-drill-session';
import { Footer } from '@/components/footer';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import {
  checkIrregular,
  details,
  irregularVerb,
  prompt,
  vouchedParts,
  type IrregularResult,
} from '@/lib/drills';
import type { Session } from '@/lib/practice/session';

type Phase =
  | { type: 'answering'; hintShown: boolean }
  | { type: 'feedback'; result: IrregularResult; hinted: boolean };

/**
 * The Irregular verbs drill: type the Präteritum (er/sie/es) and the Partizip II. Return in the
 * first field goes to the second while it's empty; return in either checks, then goes on.
 */
export function IrregularSession({ session, drill }: { session: Session; drill: DrillSession }) {
  const [phase, setPhase] = useState<Phase>({ type: 'answering', hintShown: false });
  const [praeteritum, setPraeteritum] = useState('');
  const [partizip2, setPartizip2] = useState('');
  const first = useRef<AnswerInputHandle>(null);
  const second = useRef<AnswerInputHandle>(null);
  const scroll = useRef<ScrollViewInstance>(null);
  const key = session.current()!;
  const verb = irregularVerb(key);
  const shown = prompt('irregular_verbs', key);
  if (!verb || !shown) return null;

  const check = () => {
    if (phase.type !== 'answering') return;
    const result = checkIrregular(verb, praeteritum, partizip2);
    setPhase({ type: 'feedback', result, hinted: phase.hintShown });
    // Keep the keyboard up, so the return key goes on (React Native for the web blurs on submit).
    requestAnimationFrame(() => second.current?.focus());
  };

  const correct = phase.type === 'feedback' && phase.result.praeteritum && phase.result.partizip2;

  /** Records the verb with its final outcome and moves on. */
  const next = async (correct: boolean) => {
    if (phase.type !== 'feedback') return;
    const saved = await drill.finish({
      correct,
      answer: `${praeteritum} | ${partizip2}`,
      hinted: phase.hinted,
      // "I was right" vouches for every part.
      parts: correct ? vouchedParts(phase.result.parts) : phase.result.parts,
    });
    if (!saved) return;
    setPhase({ type: 'answering', hintShown: false });
    setPraeteritum('');
    setPartizip2('');
    scroll.current?.scrollTo({ y: 0, animated: false });
    first.current?.focus();
  };

  const onReturn = (fromFirst: boolean) => {
    if (phase.type === 'feedback') return next(correct);
    if (fromFirst && partizip2.trim() === '') return second.current?.focus();
    check();
  };

  const results = phase.type === 'feedback' ? phase.result : null;
  const info = phase.type === 'feedback' ? details('irregular_verbs', key) : null;
  return (
    <View className="flex-1">
      <ScrollView
        ref={scroll}
        keyboardShouldPersistTaps="handled"
        contentContainerClassName="gap-6 p-4 pb-10"
      >
        <SessionHeader session={session} />
        <PromptView
          text={shown.text}
          level={shown.level}
          hint={
            phase.type === 'answering'
              ? {
                  text: shown.hint,
                  revealed: phase.hintShown,
                  onReveal: () => setPhase({ type: 'answering', hintShown: true }),
                }
              : null
          }
        />
        <View className="gap-4">
          <Field label="Präteritum" detail="er/sie/es" correct={results?.praeteritum}>
            <AnswerInput
              ref={first}
              value={praeteritum}
              onChangeText={setPraeteritum}
              onSubmit={() => onReturn(true)}
              returnKeyType="next"
              checked={results ? { correct: results.praeteritum } : null}
              autoFocus
              aria-label="Präteritum"
            />
          </Field>
          <Field label="Partizip II" correct={results?.partizip2}>
            <AnswerInput
              ref={second}
              value={partizip2}
              onChangeText={setPartizip2}
              onSubmit={() => onReturn(false)}
              returnKeyType={phase.type === 'answering' ? 'done' : 'next'}
              checked={results ? { correct: results.partizip2 } : null}
              aria-label="Partizip II"
            />
          </Field>
        </View>
        {phase.type === 'feedback' && (
          <>
            <VerdictLine correct={correct} />
            {info && <DetailsCard details={info} />}
          </>
        )}
      </ScrollView>
      <Footer>
        {phase.type === 'answering' ? (
          <Button size="lg" className="ml-auto min-w-28" onPress={check}>
            <Text>Check</Text>
          </Button>
        ) : (
          <FeedbackActions
            onNext={() => next(correct)}
            onOverride={correct ? null : () => next(true)}
            disabled={drill.saving}
          />
        )}
      </Footer>
    </View>
  );
}

/** A labelled field; after checking, `correct` says whether it was right. */
function Field({
  label,
  detail,
  correct,
  children,
}: {
  label: string;
  detail?: string;
  correct?: boolean;
  children: React.ReactNode;
}) {
  return (
    <View className="gap-1.5">
      <View className="flex-row items-center gap-2">
        <Text className="text-sm font-medium">{label}</Text>
        {detail && <Text variant="muted">{detail}</Text>}
        {correct !== undefined && (
          <Icon
            as={correct ? CircleCheck : CircleX}
            size={16}
            className={correct ? 'text-success' : 'text-destructive'}
          />
        )}
      </View>
      {children}
    </View>
  );
}
