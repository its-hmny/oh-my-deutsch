import { Pressable, View } from 'react-native';

import { Status } from '@/components/lessons/status';
import { Text } from '@/components/ui/text';
import type { Item } from '@/lib/course';
import type { Answer, RunGroup } from '@/lib/practice/lesson';
import { cn } from '@/lib/utils';

/**
 * How an option looks: `idle` can be tapped, `selected` waits for its match, `right` and `wrong`
 * were picked, `reveal` is the right option that wasn't, `missed` was matched after a wrong guess,
 * and `off` can't be tapped (yet).
 */
export type Tone = 'idle' | 'selected' | 'right' | 'wrong' | 'reveal' | 'missed' | 'off';

const TONES: Record<Tone, string> = {
  idle: 'border-border bg-background active:bg-accent dark:border-input dark:bg-input/30',
  selected: 'border-primary bg-primary',
  right: 'border-success bg-success/15',
  wrong: 'border-destructive bg-destructive/15',
  reveal: 'border-success bg-background',
  missed: 'border-warning bg-warning/20',
  off: 'border-border bg-background opacity-50 dark:border-input',
};

/** A tappable answer: an option, richtig/falsch, or a side of a pair. Long text wraps. */
export function Option({
  label,
  tone,
  onPress,
  className,
}: {
  label: string;
  tone: Tone;
  onPress?: () => void;
  className?: string;
}) {
  const tappable = (tone === 'idle' || tone === 'selected' || tone === 'wrong') && !!onPress;
  return (
    <Pressable
      onPress={tappable ? onPress : undefined}
      disabled={!tappable}
      role="button"
      aria-selected={tone === 'selected'}
      className={cn('min-h-11 justify-center rounded-md border px-3 py-2', TONES[tone], className)}
    >
      <Text
        className={cn(
          'text-center text-[15px] leading-5',
          tone === 'selected' ? 'text-primary-foreground' : 'text-foreground',
          tone !== 'idle' && tone !== 'off' && 'font-medium',
        )}
      >
        {label}
      </Text>
    </Pressable>
  );
}

type ChoiceItem = Extract<Item, { type: 'choice' | 'trueFalse' }>;

/** A multiple-choice or richtig/falsch item. After a pick the right option is always marked. */
export function ChoiceExercise({
  number,
  item,
  answer,
  onPick,
}: {
  /** Its number in the group; `null` for an item on its own, as in the lesson review. */
  number: number | null;
  item: ChoiceItem;
  answer: Answer;
  onPick: (option: number) => void;
}) {
  const [options, correct] =
    item.type === 'choice'
      ? [item.options, item.correct]
      : [['richtig', 'falsch'], item.answer ? 0 : 1];
  const picked = answer.type === 'picked' ? answer.option : null;
  const tone = (option: number): Tone => {
    if (picked === null) return 'idle';
    if (option === picked) return option === correct ? 'right' : 'wrong';
    return option === correct ? 'reveal' : 'off';
  };
  return (
    <View className="flex-row gap-2">
      {number !== null && <Text className="w-6 leading-7 text-muted-foreground">{number}.</Text>}
      <View className="min-w-0 flex-1 gap-2">
        {number !== null && <Text className="leading-7">{item.prompt}</Text>}
        <View className="flex-row flex-wrap gap-2">
          {options.map((option, index) => (
            <Option
              key={index}
              label={option}
              tone={tone(index)}
              // One pick per item: once picked, its options are only marked.
              onPress={picked === null ? () => onPick(index) : undefined}
              className="min-w-20"
            />
          ))}
        </View>
        {picked !== null && (
          <Status correct={picked === correct} label={picked === correct ? 'Correct' : 'Wrong'} />
        )}
      </View>
    </View>
  );
}

/** A `Zuordnen` board: tap a word on the left, then its match on the right. */
export function MatchingExercise({
  group,
  onLeft,
  onRight,
}: {
  group: RunGroup;
  onLeft: (index: number) => void;
  onRight: (index: number) => void;
}) {
  const matching = group.matching!;
  const matched = (index: number): Tone | null => {
    const answer = group.items[index]!.answer;
    return answer.type === 'matched' ? (answer.missed ? 'missed' : 'right') : null;
  };
  const leftTone = (index: number): Tone =>
    matched(index) ??
    (matching.selected === index ? 'selected' : matching.wrong?.[0] === index ? 'wrong' : 'idle');
  const rightTone = (index: number): Tone =>
    matched(index) ??
    (matching.wrong?.[1] === index ? 'wrong' : matching.selected === null ? 'off' : 'idle');

  const complete = group.items.every((item) => item.answer.type !== 'open');
  const hint = complete
    ? 'All pairs matched.'
    : matching.selected !== null
      ? 'Now pick its match on the right.'
      : 'Pick a word on the left, then its match on the right.';

  return (
    <View className="gap-3">
      <Text variant="muted">{hint}</Text>
      <View className="flex-row gap-3">
        <View className="flex-1 gap-2">
          {group.items.map(({ item }, index) => (
            <Option
              key={index}
              label={item.type === 'pair' ? item.left : ''}
              tone={leftTone(index)}
              onPress={() => onLeft(index)}
            />
          ))}
        </View>
        <View className="flex-1 gap-2">
          {matching.rightOrder.map((index) => {
            const item = group.items[index]!.item;
            return (
              <Option
                key={index}
                label={item.type === 'pair' ? item.right : ''}
                tone={rightTone(index)}
                onPress={() => onRight(index)}
              />
            );
          })}
        </View>
      </View>
    </View>
  );
}
