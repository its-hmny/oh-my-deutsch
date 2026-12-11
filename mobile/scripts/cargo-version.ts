/** The version in `[package]`, or in `[workspace.package]` for a workspace's root manifest. */
export function cargoVersion(toml: string): string {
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
