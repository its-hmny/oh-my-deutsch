# Migrations

The progress database's schema, shared by both apps. The desktop embeds this folder
(`desktop/src/store/`, with `include_dir`); the mobile app turns it into
`mobile/lib/db/migrations.generated.ts` (`pnpm migrations`, checked in CI by
`pnpm migrations:check`). Because both build their databases from the same files, a backup
moves between the apps unchanged.

- `0000_base.sql` holds the original tables, with `IF NOT EXISTS`. It runs every time a database
  opens and doesn't count towards the schema version.
- `0001_….sql`, `0002_….sql`, … are the changes since, applied in order. SQLite's `user_version`
  is how many have run, so the file numbered N moves a database to version N.
- **Never edit or renumber a shipped file**: databases and backups out there have already run it.
  Add the next number instead. Both apps' tests check the numbering has no gaps.
- After adding a file, run `pnpm migrations` in `mobile/` and commit the generated file with it.
