import type { Database } from './database';
import { BASE, MIGRATIONS } from './migrations.generated';

/**
 * Brings the database up to the latest schema, from the migrations/ folder the desktop reads
 * too: `base` creates the original tables if they're missing, then each numbered step the
 * database lacks runs, as on the desktop. Each step and its new `user_version` are one
 * transaction, so a failed step leaves the database as it was before it.
 */
export async function migrate(
  db: Database,
  migrations: readonly string[] = MIGRATIONS,
  base: string = BASE,
) {
  await db.execAsync(base);
  const row = await db.getFirstAsync<{ user_version: number }>('PRAGMA user_version', []);
  const current = row?.user_version ?? 0;
  if (current > migrations.length) {
    throw new Error(
      `The database is at schema ${current}, newer than this app's ${migrations.length}. Update the app.`,
    );
  }
  for (const [index, step] of migrations.slice(current).entries()) {
    const version = current + index + 1;
    await db.withExclusiveTransactionAsync(async (txn) => {
      await txn.execAsync(step);
      await txn.execAsync(`PRAGMA user_version = ${version}`);
    });
  }
}
