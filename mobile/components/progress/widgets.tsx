// Building blocks shared by the Progress tabs, as the desktop's ui/progress/widgets.rs has them:
// figures, sections, muted stand-ins and accuracy bars.

import { View } from 'react-native';

import { BarList } from '@/components/charts/bar-list';
import { ProgressBar } from '@/components/progress-bar';
import { Text } from '@/components/ui/text';
import { formatPercent, isReliable, MIN_ANSWERS, percent, type Category } from '@/lib/stats';

import type { TabColor } from './tabs';

/** Headline numbers, each with its label above it, two to a row. */
export function Figures({ items }: { items: readonly [label: string, value: string][] }) {
  return (
    <View className="flex-row flex-wrap gap-y-4">
      {items.map(([label, value]) => (
        <View key={label} className="w-1/2 gap-1 pr-2">
          <Text variant="muted">{label}</Text>
          <Text className="text-2xl font-semibold">{value}</Text>
        </View>
      ))}
    </View>
  );
}

type SectionProps = {
  title: string;
  /** One muted line on what the block shows. */
  description?: string;
  children: React.ReactNode;
};

/** A titled block of a tab. */
export function Section({ title, description, children }: SectionProps) {
  return (
    <View className="gap-3">
      <View className="gap-1">
        <Text role="heading" aria-level={2} className="font-semibold">
          {title}
        </Text>
        {description && <Text variant="muted">{description}</Text>}
      </View>
      {children}
    </View>
  );
}

/** Muted text standing in for a block with nothing to show. */
export function Muted({ children }: { children: string }) {
  return <Text className="py-1 text-sm text-muted-foreground">{children}</Text>;
}

/** The description of a block of first-try accuracy by category. */
export const FIRST_TRIES = `First tries in this period; a bar needs at least ${MIN_ANSWERS} answers.`;

/**
 * Accuracy bars, one per category. A category with too few answers says so rather than drawing a
 * bar, since a bar's length would overstate a percentage from a handful of answers.
 */
export function AccuracyBars({
  categories,
  color,
}: {
  categories: readonly Category[];
  color: TabColor;
}) {
  if (categories.every((category) => category.tally.answers === 0)) {
    return <Muted>No answers in this period.</Muted>;
  }
  const rows = categories.map(({ label, tally }) => {
    const reliable = isReliable(tally);
    return {
      label,
      value: reliable ? (percent(tally) ?? 0) : 0,
      // The answer count goes with the percentage, as the desktop's tooltip gives it.
      text: reliable ? `${formatPercent(tally)} of ${tally.answers}` : 'too few answers',
      muted: !reliable,
    };
  });
  return <BarList rows={rows} max={100} barClassName={color.bar} />;
}

type ProgressRowProps = {
  label: string;
  /** 0–100. */
  value: number;
  /** The numbers behind it, e.g. `"12 of 32 lessons done"`. */
  numbers: string;
  color: TabColor;
};

/** A labelled progress bar with its numbers, on two lines to fit a phone. */
export function ProgressRow({ label, value, numbers, color }: ProgressRowProps) {
  return (
    <View className="gap-1.5">
      <View className="flex-row items-baseline justify-between gap-3">
        <Text className="text-sm">{label}</Text>
        <Text variant="muted" className="shrink text-right">
          {numbers}
        </Text>
      </View>
      <ProgressBar value={value} className="bg-muted" indicatorClassName={color.bar} />
    </View>
  );
}

/** `"84% of 31"`, or `"–"` without answers, as the desktop's split figures. */
export function percentOf(tally: Category['tally']): string {
  return tally.answers === 0 ? '–' : `${formatPercent(tally)} of ${tally.answers}`;
}

/** `"1 answer"`, `"3 answers"`. */
export function plural(count: number, one: string, many = `${one}s`): string {
  return `${count} ${count === 1 ? one : many}`;
}
