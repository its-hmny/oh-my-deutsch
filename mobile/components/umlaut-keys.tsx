import { Pressable, View } from 'react-native';

import { Text } from '@/components/ui/text';

/** Letters a keyboard without a German layout hides behind a long press. */
export const UMLAUTS = ['ä', 'ö', 'ü', 'ß', 'Ä', 'Ö', 'Ü'];

/** A row of keys that type the umlauts and ß, shown under a focused answer field. */
export function UmlautKeys({ onInsert }: { onInsert: (letter: string) => void }) {
  return (
    <View className="flex-row flex-wrap gap-1.5">
      {UMLAUTS.map((letter) => (
        <KeyButton key={letter} label={letter} onPress={() => onInsert(letter)} />
      ))}
    </View>
  );
}

/** A small key that types `label` into a field. */
export function KeyButton({ label, onPress }: { label: string; onPress: () => void }) {
  return (
    <Pressable
      onPress={onPress}
      role="button"
      aria-label={`Insert ${label}`}
      className="min-h-9 min-w-9 items-center justify-center rounded-md border border-border bg-muted px-2.5 active:bg-accent"
    >
      <Text className="text-base">{label}</Text>
    </Pressable>
  );
}
