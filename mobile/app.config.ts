import type { ConfigContext, ExpoConfig } from 'expo/config';

import { version } from './package.json';

// The version is the project's, from Cargo.toml; scripts/version.ts copies it into package.json.
export default ({ config }: ConfigContext): ExpoConfig => ({
  ...config,
  name: 'Oh My Deutsch',
  slug: 'oh-my-deutsch',
  scheme: 'oh-my-deutsch',
  version,
  orientation: 'portrait',
  icon: './assets/icon.png',
  // Follows the system's light or dark mode.
  userInterfaceStyle: 'automatic',
  ios: {
    supportsTablet: true,
  },
  android: {
    // The desktop's icon, on its own white background.
    adaptiveIcon: {
      foregroundImage: './assets/icon.png',
      backgroundColor: '#ffffff',
    },
    predictiveBackGestureEnabled: false,
  },
  plugins: ['expo-router', 'expo-sqlite'],
  experiments: {
    typedRoutes: true,
  },
});
