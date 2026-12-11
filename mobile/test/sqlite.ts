// A real SQLite database for Jest, where expo-sqlite's native module can't run: Node's own
// `node:sqlite` (Node 22.13 or later), behind the async API the app uses. It's the same SQLite
// the phones run, with JSON functions and time zones, so the store's SQL is tested as it is.

import { DatabaseSync } from 'node:sqlite';

import type { BindValue, Database } from '@/lib/db';

export type TestDatabase = Database & {
  /** The connection itself, to set up or inspect what the API doesn't reach. */
  sqlite: DatabaseSync;
  /** expo-sqlite's plain transaction, which `appDatabase` (the app's provider) builds on. */
  withTransactionAsync(task: () => Promise<void>): Promise<void>;
};

/** Opens a database, in memory unless `path` names a file. */
export function openTestDatabase(path = ':memory:'): TestDatabase {
  const sqlite = new DatabaseSync(path);
  const db: TestDatabase = {
    sqlite,
    async execAsync(sql) {
      sqlite.exec(sql);
    },
    async runAsync(sql, params) {
      const result = sqlite.prepare(sql).run(...params);
      return { lastInsertRowId: Number(result.lastInsertRowid), changes: Number(result.changes) };
    },
    async getFirstAsync<T>(sql: string, params: BindValue[]) {
      return (sqlite.prepare(sql).get(...params) ?? null) as T | null;
    },
    async getAllAsync<T>(sql: string, params: BindValue[]) {
      return sqlite.prepare(sql).all(...params) as T[];
    },
    async withExclusiveTransactionAsync(task) {
      await db.withTransactionAsync(() => task(db));
    },
    async withTransactionAsync(task) {
      sqlite.exec('BEGIN EXCLUSIVE');
      try {
        await task();
        sqlite.exec('COMMIT');
      } catch (error) {
        sqlite.exec('ROLLBACK');
        throw error;
      }
    },
  };
  return db;
}
