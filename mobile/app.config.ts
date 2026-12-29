import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import type { ConfigContext, ExpoConfig } from 'expo/config';

import { cargoVersion } from './scripts/cargo-version.ts';
import { CARGO_TOML } from './scripts/paths.ts';

// The project has one version, Cargo.toml's. Expo reads this file whenever it starts or builds
// the app, so the app always has the version Cargo.toml has at that moment.
const version = cargoVersion(readFileSync(join(__dirname, '..', CARGO_TOML), 'utf8'));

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
    // The development build's id. It installs next to Expo Go, with a progress database of its own.
    package: 'hmny.dev.oh_my_deutsch',
    // The desktop's icon, on its own white background.
    adaptiveIcon: {
      foregroundImage: './assets/icon.png',
      backgroundColor: '#ffffff',
    },
    predictiveBackGestureEnabled: false,
  },
  plugins: [
    'expo-router',
    'expo-sqlite',
    [
      'expo-splash-screen',
      {
        // The icon on its own white background, in light and dark mode alike: the image has a
        // white background of its own.
        image: './assets/icon.png',
        imageWidth: 200,
        resizeMode: 'contain',
        backgroundColor: '#ffffff',
      },
    ],
  ],
  experiments: {
    typedRoutes: true,
  },
});
