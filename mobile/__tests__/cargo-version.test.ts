import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { cargoVersion } from '../scripts/cargo-version.ts';
import { CARGO_TOML } from '../scripts/paths.ts';

describe('cargoVersion', () => {
  it('reads the project’s Cargo.toml', () => {
    const toml = readFileSync(join(__dirname, '../..', CARGO_TOML), 'utf8');
    expect(cargoVersion(toml)).toMatch(/^\d+\.\d+\.\d+/);
  });

  it('reads a workspace’s version, not a dependency’s', () => {
    const toml = [
      '[workspace]',
      'members = ["desktop"]',
      '',
      '[workspace.dependencies]',
      'serde = { version = "1.0" }',
      '',
      '[workspace.package] # shared by the members',
      'version = "1.2.3"',
    ].join('\n');
    expect(cargoVersion(toml)).toBe('1.2.3');
  });

  it('prefers a crate’s own version', () => {
    expect(cargoVersion('[package]\nversion = "0.1.0"\n')).toBe('0.1.0');
  });

  it('fails without one', () => {
    expect(() => cargoVersion('[dependencies]\nversion = "1"\n')).toThrow('no version');
  });
});
