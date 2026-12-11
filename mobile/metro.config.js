const path = require('node:path');

const { getDefaultConfig } = require('expo/metro-config');
const { withNativeWind } = require('nativewind/metro');

const config = getDefaultConfig(__dirname);

// The content bundle (content/bundle/, imported as @content/…) lives outside mobile/.
config.watchFolders = [...config.watchFolders, path.resolve(__dirname, '../content/bundle')];

// On the web, used only to take screenshots, expo-sqlite runs SQLite as WebAssembly.
config.resolver.assetExts.push('wasm');

// react-native-reusables sizes its components for a 16px rem; NativeWind's default is 14.
module.exports = withNativeWind(config, { input: './global.css', inlineRem: 16 });
