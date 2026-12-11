import { View } from 'react-native';

import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

export type BarRow = {
  label: string;
  /** Length of the bar, against the list's `max`; 0 draws none. */
  value: number;
  /** What the bar says, after it, e.g. `"87% of 31"` or `"too few answers"`. */
  text: string;
  /** Says it in muted text, for a value that doesn't count for much. */
  muted?: boolean;
};

type BarListProps = {
  rows: readonly BarRow[];
  /** The value a full-length bar stands for. */
  max: number;
  /** The bars' colour, a `bg-chart-*` class. */
  barClassName: string;
};

/**
 * Horizontal bars, one per row, each with its label before it and its value after it, like the
 * desktop's left-aligned bar charts. Plain views: the numbers are text, so they read as such.
 */
export function BarList({ rows, max, barClassName }: BarListProps) {
  const labelWidth = Math.min(
    9 * Math.max(...rows.map((row) => row.label.length), 0) + 4,
    // Long labels (a gender rule, a topic) wrap rather than squeeze the bars.
    128,
  );
  return (
    <View className="gap-2">
      {rows.map((row) => {
        const share = max > 0 ? Math.min(1, Math.max(0, row.value / max)) : 0;
        return (
          <View key={row.label} className="flex-row items-center gap-2">
            <Text className="text-sm text-muted-foreground" style={{ width: labelWidth }}>
              {row.label}
            </Text>
            <View className="min-w-0 flex-1 flex-row items-center gap-2">
              {share > 0 && (
                <View
                  className={cn('h-4 rounded-sm', barClassName)}
                  style={{ width: `${share * 70}%` }}
                />
              )}
              <Text
                className={cn('shrink text-sm', row.muted && 'text-muted-foreground')}
                numberOfLines={1}
              >
                {row.text}
              </Text>
            </View>
          </View>
        );
      })}
    </View>
  );
}
