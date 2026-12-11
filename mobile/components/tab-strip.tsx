import { useEffect, useRef } from 'react';
import { Pressable, ScrollView, View, type ScrollViewInstance } from 'react-native';

import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

type TabStripProps<T extends string> = {
  tabs: readonly { value: T; label: string }[];
  selected: T;
  onSelect: (value: T) => void;
};

/**
 * A row of tabs, the open one underlined, like the desktop's tab bar. It scrolls sideways when the
 * tabs don't fit, and keeps the open one in view.
 */
export function TabStrip<T extends string>({ tabs, selected, onSelect }: TabStripProps<T>) {
  const scroll = useRef<ScrollViewInstance>(null);
  const offsets = useRef(new Map<T, number>());
  useEffect(() => {
    const x = offsets.current.get(selected);
    // Leaves a bit of the previous tab showing, so it's clear the row scrolls.
    if (x !== undefined) scroll.current?.scrollTo({ x: Math.max(0, x - 24), animated: true });
  }, [selected]);
  return (
    <View className="border-b border-border">
      <ScrollView
        ref={scroll}
        horizontal
        showsHorizontalScrollIndicator={false}
        role="tablist"
        contentContainerClassName="gap-5 px-4"
      >
        {tabs.map((tab) => {
          const active = tab.value === selected;
          return (
            <Pressable
              key={tab.value}
              role="tab"
              aria-selected={active}
              onPress={() => onSelect(tab.value)}
              onLayout={(event) => offsets.current.set(tab.value, event.nativeEvent.layout.x)}
              className={cn('border-b-2 py-2.5', active ? 'border-primary' : 'border-transparent')}
            >
              <Text className={cn(active ? 'text-foreground' : 'text-muted-foreground')}>
                {tab.label}
              </Text>
            </Pressable>
          );
        })}
      </ScrollView>
    </View>
  );
}
