import { View } from 'react-native';

import { cn } from '@/lib/utils';

/** A thin bar filled to `value` percent, like the desktop's `Progress`. */
export function ProgressBar({ value, className }: { value: number; className?: string }) {
  const percent = Math.min(100, Math.max(0, value));
  return (
    <View
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(percent)}
      className={cn('h-2 w-full overflow-hidden rounded-full bg-primary/20', className)}
    >
      <View className="h-full rounded-full bg-primary" style={{ width: `${percent}%` }} />
    </View>
  );
}
