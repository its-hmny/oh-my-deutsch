import type { SQLiteDatabase } from 'expo-sqlite';

import type { Database } from './database';

/**
 * The app's database: expo-sqlite's one connection, with its writes taken one at a time.
 *
 * expo-sqlite's `withExclusiveTransactionAsync` opens a new native connection for every
 * transaction and closes it after, which cost each saved answer a connection (and doesn't
 * exist on the web). Here a transaction runs on the one connection instead, and a queue keeps
 * any other write (a transaction or a single statement) from starting before it ends, so none
 * can land inside another's transaction. Reads don't wait: SQLite gives them the last committed
 * state or, mid-transaction, the transaction's own writes, which are the app's own.
 */
export function appDatabase(db: SQLiteDatabase): Database {
  let last: Promise<unknown> = Promise.resolve();
  const inTurn = <T>(write: () => Promise<T>): Promise<T> => {
    const next = last.then(write, write);
    last = next.catch(() => undefined);
    return next;
  };
  // What a transaction's task queries through: already in its turn, so it doesn't queue again.
  const txn: Database = {
    execAsync: (sql) => db.execAsync(sql),
    runAsync: (sql, params) => db.runAsync(sql, params),
    getFirstAsync: (sql, params) => db.getFirstAsync(sql, params),
    getAllAsync: (sql, params) => db.getAllAsync(sql, params),
    withExclusiveTransactionAsync: () => {
      throw new Error('A transaction inside a transaction');
    },
  };
  return {
    ...txn,
    execAsync: (sql) => inTurn(() => db.execAsync(sql)),
    runAsync: (sql, params) => inTurn(() => db.runAsync(sql, params)),
    withExclusiveTransactionAsync: (task) => inTurn(() => db.withTransactionAsync(() => task(txn))),
  };
}
