const { getDefaultConfig } = require('expo/metro-config');
const { withNativeWind } = require('nativewind/metro');

const config = getDefaultConfig(__dirname);

// react-native-reusables sizes its components for a 16px rem; NativeWind's default is 14.
module.exports = withNativeWind(config, { input: './global.css', inlineRem: 16 });
