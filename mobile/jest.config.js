// Packages that ship untranspiled ES modules, which Jest has to compile: jest-expo's list, plus
// the UI libraries the app adds. Each is a prefix of a package name. pnpm keeps a package under
// node_modules/.pnpm/<name>@<version>/node_modules/<name>, so the pattern allows both layouts.
const transpile = [
  '(jest-)?react-native',
  '@react-native(-community)?',
  'expo(nent)?',
  '@expo(nent)?/.*',
  '@?react-navigation',
  '@rn-primitives',
  'nativewind',
  // expo-router's navigators, which the store reaches for useIsFocused.
  'standard-navigation',
  // micromark and the mdast tree around it (lib/content/markdown.ts).
  'micromark.*',
  'mdast-.*',
  'unist-.*',
  'decode-named-character-reference',
  'character-entities',
  'devlop',
  'markdown-table',
  'longest-streak',
  'zwitch',
];

/** @type {import('jest').Config} */
module.exports = {
  preset: 'jest-expo',
  transformIgnorePatterns: [
    `node_modules/(?!(?:\\.pnpm/[^/]+/node_modules/)?(?:${transpile.join('|')}))`,
  ],
  // The content's .md and .toml files are imported as their text, as in Metro.
  transform: { '\\.(md|toml)$': '<rootDir>/text-transformer.js' },
  moduleNameMapper: {
    // Its React Native build is an .mjs file, which Jest doesn't compile; use its CommonJS one.
    '^lucide-react-native$': require.resolve('lucide-react-native'),
    // Jest has no require.context: read the lesson files with fs.
    '^@/lib/content/files$': '<rootDir>/test/content-files.ts',
  },
};
