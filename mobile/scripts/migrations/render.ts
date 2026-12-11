// Turns the shared migrations/ folder into lib/db/migrations.generated.ts (scripts/migrations.ts).

/** One `.sql` file of migrations/. */
export type MigrationFile = { name: string; sql: string };

/**
 * Checks the files are `0000_base.sql`, then `0001_….sql`, `0002_….sql`, … with no gaps, as the
 * desktop's `migrations_are_numbered_without_gaps` test does, and returns them in order.
 */
export function order(files: MigrationFile[]): MigrationFile[] {
  const sorted = [...files].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  if (sorted[0]?.name !== '0000_base.sql') {
    throw new Error('migrations/ has no 0000_base.sql.');
  }
  sorted.forEach(({ name }, n) => {
    const match = name.match(/^(\d{4})_.+\.sql$/);
    if (!match) {
      throw new Error(`migrations/${name}: not NNNN_name.sql.`);
    }
    if (Number(match[1]) !== n) {
      throw new Error(
        `migrations/${name}: files must be numbered 0000, 0001, … with no gaps; expected ${String(n).padStart(4, '0')}.`,
      );
    }
  });
  return sorted;
}

/** A template literal holding `text` exactly. */
const literal = (text: string) =>
  '`' + text.replaceAll('\\', '\\\\').replaceAll('`', '\\`').replaceAll('${', '\\${') + '`';

export function render(files: MigrationFile[], source: string): string {
  const [base, ...steps] = order(files);
  return [
    `// Generated from ${source}/ by scripts/migrations.ts. Don't edit; change ${source}/ and run \`pnpm migrations\`.`,
    '',
    `/** ${base!.name}: the original tables, created if missing each time the database opens. */`,
    `export const BASE: string = ${literal(base!.sql)};`,
    '',
    '/** The numbered files, in order: step N moves the database to `user_version` N. */',
    'export const MIGRATIONS: readonly string[] = [',
    ...steps.map((step) => `  // ${step.name}\n  ${literal(step.sql)},`),
    '];',
    '',
  ].join('\n');
}
