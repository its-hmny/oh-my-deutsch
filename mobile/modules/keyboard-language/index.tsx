import { requireNativeView, requireOptionalNativeModule } from 'expo';
import type { ComponentType, ReactNode } from 'react';
import { View, type ViewProps } from 'react-native';

type KeyboardLanguageProps = ViewProps & {
  /** A BCP 47 language tag, e.g. `de` or `en`. */
  language: string;
  children: ReactNode;
};

// The native view is in development builds only: Expo Go, the web and Jest don't have it.
const NativeView: ComponentType<KeyboardLanguageProps> | null = requireOptionalNativeModule(
  'KeyboardLanguage',
)
  ? requireNativeView('KeyboardLanguage')
  : null;

/**
 * Wraps text fields and asks the system keyboard to open in `language` for them, when the
 * learner has that language's keyboard enabled. Where the native module isn't there, it's a
 * plain view and the keyboard stays as it is.
 */
export function KeyboardLanguage(props: KeyboardLanguageProps) {
  return NativeView ? <NativeView {...props} /> : <View {...props} />;
}
