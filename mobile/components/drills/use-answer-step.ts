import { useState } from 'react';
import type { ScrollViewInstance } from 'react-native';

import type { DrillSession } from '@/components/drills/use-drill-session';
import type { Answer } from '@/lib/practice/session';

/** Answering the item, or seeing its feedback: `F` is what the drill's check found. */
export type Phase<F> =
  { type: 'answering'; hintShown: boolean } | ({ type: 'feedback'; hinted: boolean } & F);

/** One drill item's answer step, as every drill session has it. */
export type AnswerStep<F> = {
  phase: Phase<F>;
  /** `PromptView`'s hint for `text`: a button to reveal it while answering, gone after. */
  hint: (text: string) => { text: string; revealed: boolean; onReveal: () => void } | null;
  /** Shows the feedback for what the check found, remembering whether the hint was shown. */
  answer: (feedback: F) => void;
  /**
   * Records the item with the outcome `outcome` makes of its feedback, then shows the next one
   * with `scroll` back at the top, and runs `onNext`. A failed save keeps the feedback, with the
   * session's error.
   */
  next: (outcome: (feedback: F) => Omit<Answer, 'hinted'>) => Promise<void>;
};

export function useAnswerStep<F extends object>(
  drill: DrillSession,
  scroll: React.RefObject<ScrollViewInstance | null>,
  onNext?: () => void,
): AnswerStep<F> {
  const [phase, setPhase] = useState<Phase<F>>({ type: 'answering', hintShown: false });

  const hint = (text: string) =>
    phase.type === 'answering'
      ? {
          text,
          revealed: phase.hintShown,
          onReveal: () => setPhase({ type: 'answering', hintShown: true }),
        }
      : null;

  const answer = (feedback: F) => {
    if (phase.type !== 'answering') return;
    setPhase({ ...feedback, type: 'feedback', hinted: phase.hintShown });
  };

  const next = async (outcome: (feedback: F) => Omit<Answer, 'hinted'>) => {
    if (phase.type !== 'feedback') return;
    const saved = await drill.finish({ ...outcome(phase), hinted: phase.hinted });
    if (!saved) return;
    setPhase({ type: 'answering', hintShown: false });
    scroll.current?.scrollTo({ y: 0, animated: false });
    onNext?.();
  };

  return { phase, hint, answer, next };
}
