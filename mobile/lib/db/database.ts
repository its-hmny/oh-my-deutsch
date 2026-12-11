/** A value SQLite binds to a `?`. Booleans go in as 0 or 1. */
export type BindValue = string | number | null;

/**
 * The part of expo-sqlite's `SQLiteDatabase` the app uses, so the store and `migrate` take
 * either it or, in Jest, the stand-in in test/sqlite.ts, which runs Node's own SQLite.
 */
export type Database = {
  execAsync(sql: string): Promise<void>;
  runAsync(sql: string, params: BindValue[]): Promise<{ lastInsertRowId: number; changes: number }>;
  getFirstAsync<T>(sql: string, params: BindValue[]): Promise<T | null>;
  getAllAsync<T>(sql: string, params: BindValue[]): Promise<T[]>;
  /** Runs `task` in a transaction no other query can join; `txn` is the one to query in it. */
  withExclusiveTransactionAsync(task: (txn: Database) => Promise<void>): Promise<void>;
};
