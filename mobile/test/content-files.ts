// lib/content/files.ts for Jest, which has no require.context: the lesson files, read with fs.

import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';

const LESSONS = path.resolve(__dirname, '../../content/lessons');

/** Each lesson file as `[path, text]`, the path relative to content/lessons/. */
export function lessonFiles(): [string, string][] {
  return readdirSync(LESSONS, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .flatMap((dir) =>
      readdirSync(path.join(LESSONS, dir.name))
        .filter((file) => file.endsWith('.md'))
        .map((file): [string, string] => [
          `${dir.name}/${file}`,
          readFileSync(path.join(LESSONS, dir.name, file), 'utf8'),
        ]),
    );
}
