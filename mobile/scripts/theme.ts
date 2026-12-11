// Generates global.css and lib/theme.generated.ts from the desktop's theme (scripts/paths.ts).
//
//   node scripts/theme.ts          write them
//   node scripts/theme.ts --check  fail if they're out of date

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { THEME_FILE } from './paths.ts';
import { convert, renderCss, renderTs, type Palette, type ThemeFile } from './theme/convert.ts';

const MOBILE = fileURLToPath(new URL('../', import.meta.url));
const REPO = join(MOBILE, '..');

const read = (path: string) => readFileSync(path, 'utf8');

const theme = JSON.parse(read(join(REPO, THEME_FILE))) as ThemeFile;
const palette = JSON.parse(
  readFileSync(new URL('theme/palette.json', import.meta.url), 'utf8'),
) as Palette;
const modes = convert(theme, palette);

const outputs = {
  'global.css': renderCss(modes, THEME_FILE),
  'lib/theme.generated.ts': renderTs(modes, THEME_FILE),
};

const check = process.argv.includes('--check');
let stale = false;
for (const [file, contents] of Object.entries(outputs)) {
  const path = join(MOBILE, file);
  if (!check) {
    writeFileSync(path, contents);
    continue;
  }
  let current = '';
  try {
    current = read(path);
  } catch {
    // A missing file is out of date too.
  }
  if (current !== contents) {
    console.error(`${file} is out of date with ${THEME_FILE}. Run \`pnpm theme\` in mobile/.`);
    stale = true;
  }
}
if (stale) {
  process.exit(1);
}
