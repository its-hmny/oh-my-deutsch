/**
 * The database's schema, one step at a time, as on the desktop: step N runs once, when the
 * database's `user_version` is below N, and the version then becomes N. Only ever append.
 */
export const MIGRATIONS: readonly string[] = [];
