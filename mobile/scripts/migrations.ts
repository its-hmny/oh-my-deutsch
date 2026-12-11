// Generates lib/db/migrations.generated.ts from the migrations/ folder both apps share
// (scripts/paths.ts).
//
//   node scripts/migrations.ts          write it
//   node scripts/migrations.ts --check  fail if it's out of date

import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { MIGRATIONS_DIR } from './paths.ts';
import { render } from './migrations/render.ts';

const MOBILE = fileURLToPath(new URL('../', import.meta.url));
const DIR = join(MOBILE, '..', MIGRATIONS_DIR);
const OUTPUT = 'lib/db/migrations.generated.ts';

const files = readdirSync(DIR)
  .filter((name) => name.endsWith('.sql'))
  .map((name) => ({ name, sql: readFileSync(join(DIR, name), 'utf8') }));
const contents = render(files, MIGRATIONS_DIR);

const path = join(MOBILE, OUTPUT);
if (!process.argv.includes('--check')) {
  writeFileSync(path, contents);
} else {
  let current = '';
  try {
    current = readFileSync(path, 'utf8');
  } catch {
    // A missing file is out of date too.
  }
  if (current !== contents) {
    console.error(
      `${OUTPUT} is out of date with ${MIGRATIONS_DIR}/. Run \`pnpm migrations\` in mobile/.`,
    );
    process.exit(1);
  }
}
