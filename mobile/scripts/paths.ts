// Files outside mobile/ that the app is built from, relative to the repository root. When the
// repo moves them, change them here.

/** The desktop's theme, which the mobile theme is generated from (scripts/theme.ts). */
export const THEME_FILE = 'desktop/assets/themes/oh-my-deutsch.json';

/** The Cargo.toml whose version the whole project shares (app.config.ts). */
export const CARGO_TOML = 'Cargo.toml';

/** The schema both apps' databases share, one SQL file per step (scripts/migrations.ts). */
export const MIGRATIONS_DIR = 'migrations';
