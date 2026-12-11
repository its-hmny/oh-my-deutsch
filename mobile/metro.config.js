const path = require('node:path');

const { getDefaultConfig } = require('expo/metro-config');
const { withNativeWind } = require('nativewind/metro');

const config = getDefaultConfig(__dirname);

// The app reads the lessons and drills straight from content/, outside mobile/: its `.md` and
// `.toml` files are imported as their text (lib/content).
config.watchFolders = [...config.watchFolders, path.resolve(__dirname, '../content')];
config.resolver.sourceExts.push('md', 'toml');
config.transformer.babelTransformerPath = require.resolve('./text-transformer');

// On the web, used only to take screenshots, expo-sqlite runs SQLite as WebAssembly.
config.resolver.assetExts.push('wasm');

// react-native-reusables sizes its components for a 16px rem; NativeWind's default is 14.
module.exports = withNativeWind(config, { input: './global.css', inlineRem: 16 });
