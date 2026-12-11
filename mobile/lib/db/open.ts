import type { SQLiteDatabase } from 'expo-sqlite';
import { Platform } from 'react-native';

import type { Database } from './database';

/**
 * The app's database for this platform. On the phones it's expo-sqlite's as is. Its web build,
 * used only for screenshots, has no `withExclusiveTransactionAsync`, so there a transaction
 * falls back to `withTransactionAsync`, whose queries go through the database itself.
 */
export function forPlatform(db: SQLiteDatabase): Database {
  if (Platform.OS !== 'web') {
    return db;
  }
  const web: Database = {
    execAsync: (sql) => db.execAsync(sql),
    runAsync: (sql, params) => db.runAsync(sql, params),
    getFirstAsync: (sql, params) => db.getFirstAsync(sql, params),
    getAllAsync: (sql, params) => db.getAllAsync(sql, params),
    withExclusiveTransactionAsync: (task) => db.withTransactionAsync(() => task(web)),
  };
  return web;
}
