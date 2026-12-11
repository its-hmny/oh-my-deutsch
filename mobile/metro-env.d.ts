// Metro's `require.context` (lib/content/files.ts), whose types Expo ships.
/// <reference types="expo/types" />

// Content files imported as their text (metro.config.js, and jest.config.js for the tests).
declare module '*.md' {
  const text: string;
  export default text;
}
declare module '*.toml' {
  const text: string;
  export default text;
}
