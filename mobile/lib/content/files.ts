// The lesson files as Metro bundles them: every content/lessons/<unit>/<lesson>.md, as its text
// (see metro.config.js). There's no index to keep: a new file is in the next bundle. Jest reads the
// same files with fs instead (test/content-files.ts), since require.context is Metro's.

const context = require.context('../../../content/lessons', true, /^\.\/[^/]+\/[^/]+\.md$/);

/** Each lesson file as `[path, text]`, the path relative to content/lessons/. */
export function lessonFiles(): [string, string][] {
  return context.keys().map((key) => [key.replace(/^\.\//, ''), context(key) as string]);
}
