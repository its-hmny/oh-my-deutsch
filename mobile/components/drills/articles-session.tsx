import { useRef, useState } from 'react';
import { Pressable, ScrollView, View, type ScrollViewInstance } from 'react-native';

import {
  DetailsCard,
  FeedbackActions,
  PromptView,
  SessionHeader,
  VerdictLine,
} from '@/components/drills/kit';
import type { DrillSession } from '@/components/drills/use-drill-session';
import { Footer } from '@/components/footer';
import { Text } from '@/components/ui/text';
import { ARTICLES, details, noun, prompt, type Article } from '@/lib/drills';
import type { Session } from '@/lib/practice/session';
import { cn } from '@/lib/utils';

type Phase =
  | { type: 'answering'; hintShown: boolean }
  | { type: 'feedback'; chosen: Article; hinted: boolean };

/** The Articles drill: a noun, three big buttons for der / die / das, then why. */
export function ArticlesSession({ session, drill }: { session: Session; drill: DrillSession }) {
  const [phase, setPhase] = useState<Phase>({ type: 'answering', hintShown: false });
  const scroll = useRef<ScrollViewInstance>(null);
  const key = session.current()!;
  const item = noun(key);
  const shown = prompt('articles', key);
  if (!item || !shown) return null;

  const choose = (chosen: Article) => {
    if (phase.type !== 'answering') return;
    setPhase({ type: 'feedback', chosen, hinted: phase.hintShown });
  };

  const next = async () => {
    if (phase.type !== 'feedback') return;
    const saved = await drill.finish({
      correct: phase.chosen === item.article,
      answer: phase.chosen,
      hinted: phase.hinted,
    });
    if (!saved) return;
    setPhase({ type: 'answering', hintShown: false });
    scroll.current?.scrollTo({ y: 0, animated: false });
  };

  const info = phase.type === 'feedback' ? details('articles', key) : null;
  return (
    <View className="flex-1">
      <ScrollView ref={scroll} contentContainerClassName="gap-6 p-4 pb-10">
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
        <View className="flex-row gap-3">
          {ARTICLES.map((article) => (
            <ArticleButton
              key={article}
              article={article}
              state={
                phase.type === 'answering'
                  ? 'open'
                  : article === item.article
                    ? 'right'
                    : article === phase.chosen
                      ? 'wrong'
                      : 'other'
              }
              onPress={() => choose(article)}
            />
          ))}
        </View>
        {phase.type === 'feedback' && (
          <>
            <VerdictLine correct={phase.chosen === item.article} />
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

/** One of the three answers; after answering, the right one is green and a wrong pick red. */
function ArticleButton({
  article,
  state,
  onPress,
}: {
  article: Article;
  state: 'open' | 'right' | 'wrong' | 'other';
  onPress: () => void;
}) {
  return (
    <Pressable
      role="button"
      aria-label={article}
      aria-disabled={state !== 'open'}
      disabled={state !== 'open'}
      onPress={onPress}
      className={cn(
        'h-20 flex-1 items-center justify-center rounded-lg border',
        state === 'open' && 'border-border bg-background active:bg-accent dark:bg-input/30',
        state === 'right' && 'border-success bg-success/20',
        state === 'wrong' && 'border-destructive bg-destructive/15',
        state === 'other' && 'border-border opacity-50',
      )}
    >
      <Text
        className={cn(
          'text-2xl font-medium',
          state === 'right' && 'text-success',
          state === 'wrong' && 'text-destructive',
        )}
      >
        {article}
      </Text>
    </Pressable>
  );
}
