// Shared building blocks, so every drill looks and behaves the same, as the desktop's
// desktop/src/ui/drills/kit.rs. Each drill screen follows one flow:
// 1. `SessionHeader` (progress) → `PromptView` (the item, its level, and a hint the learner can
//    reveal before answering).
// 2. After answering: `VerdictLine`, then a `DetailsCard` with everything worth memorising, and
//    `FeedbackActions` (Next, and "I was right" when the answer was wrong) in the footer.
// 3. When the queue is empty: the summary (summary.tsx).

import { router } from 'expo-router';
import { ChevronLeft, CircleAlert, CircleCheck, CircleX, Eye, Info } from 'lucide-react-native';
import { View } from 'react-native';

import { ProgressBar } from '@/components/progress-bar';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import type { Details, Level } from '@/lib/drills';
import type { Session } from '@/lib/practice/session';
import { cn } from '@/lib/utils';

/** The bar above a drill's screens: back to where it came from, and the drill's title. */
export function TopBar({
  back,
  title,
  onBack,
}: {
  back: string;
  title: string;
  onBack?: () => void;
}) {
  const goBack = onBack ?? (() => (router.canGoBack() ? router.back() : router.replace('/drills')));
  return (
    <View className="flex-row items-center gap-1 border-b border-border px-2 py-1">
      <Button variant="ghost" size="sm" onPress={goBack} aria-label={back}>
        <Icon as={ChevronLeft} size={18} />
        <Text>{back}</Text>
      </Button>
      <Text variant="muted" numberOfLines={1} className="ml-auto shrink pr-2">
        {title}
      </Text>
    </View>
  );
}

/** "N left", the running score, and a bar of the items done. */
export function SessionHeader({ session }: { session: Session }) {
  // Wrong items are re-queued, so an item is done once it's answered correctly.
  const done = session.correct;
  const progress = (100 * done) / Math.max(done + session.remaining(), 1);
  return (
    <View className="gap-2">
      <View className="flex-row justify-between">
        <Text variant="muted" className="text-muted-foreground">
          {session.remaining()} left
        </Text>
        <Text variant="muted" className="text-muted-foreground">
          {session.correct} / {session.answered} correct
        </Text>
      </View>
      <ProgressBar value={progress} />
    </View>
  );
}

/**
 * The item being asked and its CEFR level. Before answering, `hint` is a "Show hint" button, or
 * the hint once revealed; after, it's gone (`null`).
 */
export function PromptView({
  text,
  level,
  hint,
}: {
  text: string;
  level: Level;
  hint: { text: string; revealed: boolean; onReveal: () => void } | null;
}) {
  return (
    <View className="gap-2">
      <View className="flex-row flex-wrap items-center gap-3">
        <Text role="heading" aria-level={1} className="text-3xl font-semibold">
          {text}
        </Text>
        <Badge variant="secondary">
          <Text>{level}</Text>
        </Badge>
      </View>
      <HintRow hint={hint} />
    </View>
  );
}

/** Before answering, a "Show hint" button, or the hint once revealed; after, nothing. */
export function HintRow({
  hint,
}: {
  hint: { text: string; revealed: boolean; onReveal: () => void } | null;
}) {
  return (
    <View className="min-h-9 justify-center">
      {hint &&
        (hint.revealed ? (
          <View className="flex-row items-center gap-2">
            <Icon as={Info} size={16} className="text-muted-foreground" />
            <Text className="shrink italic text-muted-foreground">{hint.text}</Text>
          </View>
        ) : (
          <Button variant="ghost" size="sm" className="self-start px-2" onPress={hint.onReveal}>
            <Icon as={Eye} size={16} />
            <Text>Show hint</Text>
          </Button>
        ))}
    </View>
  );
}

/**
 * The verdict after answering, with an optional line under it (e.g. a wrong article). `slip` is
 * the cases drill's wrong answer with the right word: amber, "Right word, wrong reason".
 */
export function VerdictLine({
  correct,
  slip,
  detail,
}: {
  correct: boolean;
  slip?: boolean;
  detail?: string | null;
}) {
  const [icon, tone, label] = correct
    ? [CircleCheck, 'text-success', 'Correct']
    : slip
      ? [CircleAlert, 'text-warning', 'Right word, wrong reason']
      : [CircleX, 'text-destructive', 'Wrong'];
  return (
    <View className="gap-1">
      <View className="flex-row items-center gap-2">
        <Icon as={icon} size={22} className={tone} />
        <Text className={cn('text-xl font-semibold', tone)}>{label}</Text>
      </View>
      {detail && <Text className="text-sm">{detail}</Text>}
    </View>
  );
}

/**
 * Everything worth memorising about the item, after answering. (A card sets its own text colour,
 * which would override `variant="muted"`, hence the explicit `text-muted-foreground`.)
 */
export function DetailsCard({ details }: { details: Details }) {
  return (
    <Card className="gap-4 py-5">
      <CardContent className="gap-4 px-5">
        <View className="flex-row flex-wrap items-center gap-2">
          <Text className="text-lg font-semibold">{details.title}</Text>
          {details.tag && (
            <Badge variant="outline">
              <Text>{details.tag}</Text>
            </Badge>
          )}
          {details.aside && (
            <Text variant="muted" className="text-muted-foreground">
              {details.aside}
            </Text>
          )}
        </View>
        {details.rows.map((row) => (
          <View key={row.label} className="gap-0.5">
            <Text variant="muted" className="text-muted-foreground">
              {row.label}
            </Text>
            <Text
              className={cn(row.italic && 'italic', row.muted && 'text-sm text-muted-foreground')}
            >
              {row.value}
            </Text>
            {row.note && (
              <Text variant="muted" className="text-muted-foreground">
                {row.note}
              </Text>
            )}
          </View>
        ))}
      </CardContent>
    </Card>
  );
}

/** "I was right" (only when `onOverride` is given) and "Next", for the footer. */
export function FeedbackActions({
  onNext,
  onOverride,
  disabled,
}: {
  onNext: () => void;
  onOverride?: (() => void) | null;
  disabled?: boolean;
}) {
  return (
    <View className="flex-1 flex-row justify-end gap-2">
      {onOverride && (
        <Button
          variant="outline"
          size="lg"
          className="px-4"
          onPress={onOverride}
          disabled={disabled}
        >
          <Text>I was right</Text>
        </Button>
      )}
      <Button size="lg" className="min-w-28" onPress={onNext} disabled={disabled}>
        <Text>Next</Text>
      </Button>
    </View>
  );
}

/** A failed load or save, above the content. */
export function ErrorNote({ message }: { message: string }) {
  return (
    <View role="alert" className="rounded-md border border-destructive bg-destructive/10 px-3 py-2">
      <Text className="text-sm text-destructive">{message}</Text>
    </View>
  );
}
