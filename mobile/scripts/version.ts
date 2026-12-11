// The project has one version, Cargo.toml's (scripts/paths.ts). This keeps mobile/package.json on it;
// app.config.ts gives package.json's version to the app.
//
//   node scripts/version.ts          copy Cargo.toml's version into package.json
//   node scripts/version.ts --check  fail if they differ

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { CARGO_TOML } from './paths.ts';

const MOBILE = fileURLToPath(new URL('../', import.meta.url));
const REPO = join(MOBILE, '..');

/** The version in `[package]`, or in `[workspace.package]` for a workspace's root manifest. */
function cargoVersion(toml: string): string {
  let section = '';
  const found: Record<string, string> = {};
  for (const line of toml.split('\n')) {
    const header = line.match(/^\s*\[([^\]]+)\]\s*(#.*)?$/)?.[1];
    if (header !== undefined) {
      section = header.trim();
      continue;
    }
    const version = line.match(/^\s*version\s*=\s*"([^"]+)"/)?.[1];
    if (version !== undefined && (section === 'package' || section === 'workspace.package')) {
      found[section] = version;
    }
  }
  const version = found['package'] ?? found['workspace.package'];
  if (version === undefined) {
    throw new Error('no version in [package] or [workspace.package]');
  }
  return version;
}

const cargo = cargoVersion(readFileSync(join(REPO, CARGO_TOML), 'utf8'));
const packagePath = join(MOBILE, 'package.json');
const text = readFileSync(packagePath, 'utf8');
const current = (JSON.parse(text) as { version: string }).version;

if (process.argv.includes('--check')) {
  if (current !== cargo) {
    console.error(
      `mobile/package.json is at ${current}, ${CARGO_TOML} at ${cargo}. Run \`pnpm version:sync\` in mobile/.`,
    );
    process.exit(1);
  }
} else if (current !== cargo) {
  // Replace the one field so the file keeps its formatting.
  writeFileSync(packagePath, text.replace(/("version":\s*)"[^"]*"/, `$1"${cargo}"`));
}
