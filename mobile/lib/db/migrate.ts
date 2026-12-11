import { MIGRATIONS } from './migrations';

/** The part of expo-sqlite's `SQLiteDatabase` that migrating uses. */
export type Database = {
  getFirstAsync<T>(sql: string): Promise<T | null>;
  execAsync(sql: string): Promise<void>;
  withExclusiveTransactionAsync(task: (txn: Database) => Promise<void>): Promise<void>;
};

/**
 * Brings the database up to the latest schema. Each step and its new version are one
 * transaction, so a failed step leaves the database as it was before it.
 */
export async function migrate(db: Database, migrations: readonly string[] = MIGRATIONS) {
  const row = await db.getFirstAsync<{ user_version: number }>('PRAGMA user_version');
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
