import type { SQLiteDatabase } from 'expo-sqlite';

import { appDatabase } from '@/lib/db';

/** A stand-in for expo-sqlite's database that logs each statement as it starts and ends. */
function fakeDatabase(log: string[]) {
  const step = async (label: string) => {
    log.push(`start ${label}`);
    await new Promise((resolve) => setTimeout(resolve, 5));
    log.push(`end ${label}`);
  };
  return {
    execAsync: (sql: string) => step(sql),
    runAsync: async (sql: string) => {
      await step(sql);
      return { lastInsertRowId: 0, changes: 0 };
    },
    getFirstAsync: async (sql: string) => {
      await step(sql);
      return null;
    },
    getAllAsync: async (sql: string) => {
      await step(sql);
      return [];
    },
    withTransactionAsync: async (task: () => Promise<void>) => {
      await step('BEGIN');
      await task();
      await step('COMMIT');
    },
  } as unknown as SQLiteDatabase;
}

describe('appDatabase', () => {
  it('runs a transaction on the one connection, and starts no other write inside it', async () => {
    const log: string[] = [];
    const db = appDatabase(fakeDatabase(log));
    await Promise.all([
      db.withExclusiveTransactionAsync(async (txn) => {
        await txn.runAsync('INSERT a', []);
        await txn.runAsync('INSERT b', []);
      }),
      db.runAsync('INSERT c', []),
    ]);
    expect(log).toEqual([
      'start BEGIN',
      'end BEGIN',
      'start INSERT a',
      'end INSERT a',
      'start INSERT b',
      'end INSERT b',
      'start COMMIT',
      'end COMMIT',
      'start INSERT c',
      'end INSERT c',
    ]);
  });

  it('lets reads run during a transaction', async () => {
    const log: string[] = [];
    const db = appDatabase(fakeDatabase(log));
    await Promise.all([
      db.withExclusiveTransactionAsync((txn) => txn.runAsync('INSERT a', []).then(() => undefined)),
      db.getAllAsync('SELECT x', []),
    ]);
    expect(log.indexOf('start SELECT x')).toBeLessThan(log.indexOf('end COMMIT'));
  });

  it('keeps going after a failed write', async () => {
    const log: string[] = [];
    const fake = fakeDatabase(log);
    const db = appDatabase(fake);
    const failing = db.withExclusiveTransactionAsync(async () => {
      throw new Error('boom');
    });
    const after = db.runAsync('INSERT d', []);
    await expect(failing).rejects.toThrow('boom');
    await after;
    expect(log).toContain('end INSERT d');
  });
});
