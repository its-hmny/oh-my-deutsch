import { Pressable, View } from 'react-native';

import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

type SegmentedControlProps<T extends string> = {
  options: readonly { value: T; label: string }[];
  selected: T;
  onSelect: (value: T) => void;
  className?: string;
};

/** A few options side by side, one picked, like the desktop's segmented tab bar. */
export function SegmentedControl<T extends string>({
  options,
  selected,
  onSelect,
  className,
}: SegmentedControlProps<T>) {
  return (
    <View role="radiogroup" className={cn('flex-row rounded-lg bg-muted p-1', className)}>
      {options.map((option) => {
        const active = option.value === selected;
        return (
          <Pressable
            key={option.value}
            role="radio"
            aria-checked={active}
            onPress={() => onSelect(option.value)}
            className={cn(
              'flex-1 items-center rounded-md px-2 py-1.5',
              active && 'bg-background shadow-sm shadow-black/5',
            )}
          >
            <Text
              className={cn('text-sm', active ? 'text-foreground' : 'text-muted-foreground')}
              numberOfLines={1}
            >
              {option.label}
            </Text>
          </Pressable>
        );
      })}
    </View>
  );
}
