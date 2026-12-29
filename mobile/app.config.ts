import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import type { ConfigContext, ExpoConfig } from 'expo/config';

import { cargoVersion } from './scripts/cargo-version.ts';
import { CARGO_TOML } from './scripts/paths.ts';

// The project has one version, Cargo.toml's. Expo reads this file whenever it starts or builds
// the app, so the app always has the version Cargo.toml has at that moment.
const version = cargoVersion(readFileSync(join(__dirname, '..', CARGO_TOML), 'utf8'));

// The Android application id. A development build (APP_VARIANT=development, set by the
// `android:*` scripts) gets its own id and name, so it installs next to a release build and
// Expo Go instead of replacing either. Each app keeps its own progress database.
const PACKAGE = 'hmny.dev.oh_my_deutsch';
const development = process.env.APP_VARIANT === 'development';

export default ({ config }: ConfigContext): ExpoConfig => ({
  ...config,
  name: development ? 'Oh My Deutsch (dev)' : 'Oh My Deutsch',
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
    package: development ? `${PACKAGE}.dev` : PACKAGE,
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
