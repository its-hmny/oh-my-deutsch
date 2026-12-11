import { migrate, type Database } from '../lib/db/migrate';

/** A database that runs nothing but records the SQL and keeps `user_version`. */
function fakeDatabase(userVersion: number) {
  const executed: string[] = [];
  const db: Database & { executed: string[]; userVersion: number } = {
    executed,
    userVersion,
    async getFirstAsync<T>() {
      return { user_version: db.userVersion } as T;
    },
    async execAsync(sql) {
      const set = sql.match(/^PRAGMA user_version = (\d+)$/);
      if (set) {
        db.userVersion = Number(set[1]);
      } else {
        executed.push(sql);
      }
    },
    async withExclusiveTransactionAsync(task) {
      await task(db);
    },
  };
  return db;
}

describe('migrate', () => {
  const steps = ['CREATE TABLE a (x)', 'CREATE TABLE b (y)', 'ALTER TABLE a ADD z'];

  it('runs only the steps a database is missing', async () => {
    const db = fakeDatabase(1);
    await migrate(db, steps);
    expect(db.executed).toEqual(steps.slice(1));
    expect(db.userVersion).toBe(3);
  });

  it('leaves an up-to-date database alone', async () => {
    const db = fakeDatabase(3);
    await migrate(db, steps);
    expect(db.executed).toEqual([]);
  });

  it('refuses a database from a newer app', async () => {
    await expect(migrate(fakeDatabase(4), steps)).rejects.toThrow('newer than this app');
  });
});
