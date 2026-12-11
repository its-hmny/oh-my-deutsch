import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { migrate, type Database } from '../lib/db';
import { BASE, MIGRATIONS } from '../lib/db/migrations.generated';
import { order, render } from '../scripts/migrations/render';
import { openTestDatabase } from '../test/sqlite';

/** A database that runs nothing but records the SQL and keeps `user_version`. */
function fakeDatabase(userVersion: number) {
  const executed: string[] = [];
  const db: Database & { executed: string[]; userVersion: number } = {
    executed,
    userVersion,
    async getFirstAsync<T>() {
      return { user_version: db.userVersion } as T;
    },
    async getAllAsync<T>() {
      return [] as T[];
    },
    async runAsync() {
      return { lastInsertRowId: 0, changes: 0 };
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
  const base = 'CREATE TABLE IF NOT EXISTS base (x)';
  const steps = ['CREATE TABLE a (x)', 'CREATE TABLE b (y)', 'ALTER TABLE a ADD z'];

  it('runs the base, then only the steps a database is missing', async () => {
    const db = fakeDatabase(1);
    await migrate(db, steps, base);
    expect(db.executed).toEqual([base, ...steps.slice(1)]);
    expect(db.userVersion).toBe(3);
  });

  it('leaves an up-to-date database alone, apart from the base', async () => {
    const db = fakeDatabase(3);
    await migrate(db, steps, base);
    expect(db.executed).toEqual([base]);
  });

  it('refuses a database from a newer app', async () => {
    await expect(migrate(fakeDatabase(4), steps, base)).rejects.toThrow('newer than this app');
  });

  it('builds the whole schema in SQLite, and opens it again unchanged', async () => {
    const db = openTestDatabase();
    await migrate(db);
    const version = () => db.sqlite.prepare('PRAGMA user_version').get()?.['user_version'];
    expect(version()).toBe(MIGRATIONS.length);
    const tables = db.sqlite
      .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
      .all()
      .map((row) => row['name']);
    // The chat tables too, though the app has no chats yet, so backups move between the apps.
    expect(tables).toEqual([
      'attempts',
      'chat_issues',
      'chat_turns',
      'conversations',
      'drill_setups',
      'lesson_run_groups',
      'lesson_runs',
      'sessions',
      'settings',
      'srs',
    ]);
    await migrate(db);
    expect(version()).toBe(MIGRATIONS.length);
  });
});

describe('the generated migrations', () => {
  const dir = join(__dirname, '../../migrations');
  const files = readdirSync(dir)
    .filter((name) => name.endsWith('.sql'))
    .map((name) => ({ name, sql: readFileSync(join(dir, name), 'utf8') }));

  it('are the files of migrations/', () => {
    expect(BASE).toBe(files.find((file) => file.name === '0000_base.sql')?.sql);
    expect(MIGRATIONS).toEqual(
      order(files)
        .slice(1)
        .map((file) => file.sql),
    );
  });

  it('must be numbered without gaps', () => {
    const named = (...names: string[]) => names.map((name) => ({ name, sql: '' }));
    expect(() => render(named('0000_base.sql', '0002_b.sql'), 'migrations')).toThrow(
      'no gaps; expected 0001',
    );
    expect(() => render(named('0001_a.sql'), 'migrations')).toThrow('no 0000_base.sql');
    expect(() => render(named('0000_base.sql', '1_a.sql'), 'migrations')).toThrow('NNNN_name');
  });
});
