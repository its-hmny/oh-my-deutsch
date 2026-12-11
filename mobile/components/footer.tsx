import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

/** The action bar pinned below a page, above the home indicator (or the keyboard). */
export function Footer({ children }: { children: React.ReactNode }) {
  const insets = useSafeAreaInsets();
  return (
    <View
      className="flex-row items-center justify-between gap-3 border-t border-border bg-background px-4 pt-3"
      style={{ paddingBottom: Math.max(insets.bottom, 12) }}
    >
      {children}
    </View>
  );
}
