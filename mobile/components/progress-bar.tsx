import { View } from 'react-native';

import { cn } from '@/lib/utils';

type ProgressBarProps = {
  value: number;
  className?: string;
  /** The filled part's colour, e.g. `bg-chart-3`; the primary colour by default. */
  indicatorClassName?: string;
};

/** A thin bar filled to `value` percent, like the desktop's `Progress`. */
export function ProgressBar({ value, className, indicatorClassName }: ProgressBarProps) {
  const percent = Math.min(100, Math.max(0, value));
  return (
    <View
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(percent)}
      className={cn('h-2 w-full overflow-hidden rounded-full bg-primary/20', className)}
    >
      <View
        className={cn('h-full rounded-full bg-primary', indicatorClassName)}
        style={{ width: `${percent}%` }}
      />
    </View>
  );
}
