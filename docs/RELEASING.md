# Releasing

How Oh My Deutsch is versioned and how a release is cut.

## One source of truth

The version lives in one place: `version` under `[workspace.package]` in the
root [`Cargo.toml`](../Cargo.toml). It is the whole project's version: the apps
in the workspace inherit it (`version.workspace = true`) and release together
under one tag. Everything else reads it from there:

- the app, at build time, through `env!("CARGO_PKG_VERSION")` (About Oh My
  Deutsch in the app menu);
- the packaging scripts (`desktop/scripts/package-*`), which write it into the `.app`'s
  Info.plist, the Windows installer and `.exe`, the `.deb` and the file names;
- the release workflow.

Never type a version anywhere else. A release is a git tag `vX.Y.Z` on the
commit that sets `version = "X.Y.Z"`; the Release workflow
(`.github/workflows/release.workflow.yml`) fails when a tag and `Cargo.toml`
disagree. The dev tools in `helpers/` have their own `0.0.0` and are never
released.

## What changes the version

Versions are `MAJOR.MINOR.PATCH`, chosen by hand at release time. The question
is what a user of the previous version would notice.

| Bump      | When |
| --------- | ---- |
| **Major** | Something breaks for an existing user: progress is reset or lost, a section or drill is removed, an OS version stops being supported. |
| **Minor** | Something new: a section, a drill, a feature in one (a setup option, a chat mode), a whole new lesson unit or level, or a **database migration**. |
| **Patch** | Fixes and small content changes: bugs, typos, corrected answers, a few new words or examples, copy and layout tweaks, dependency updates without visible change. |

A migration is minor, not major: the app applies it on its own and keeps your
progress. But it is one-way. Once a newer build moves the database forward, an
older build can't open it reliably, so **downgrading is not supported**. Say so in the changelog entry for a migration.

When a release mixes changes, the biggest one wins.

### Before 1.0

The first release is **0.1.0**. While the major version is 0, a breaking
change bumps the minor version instead (0.1.0 → 0.2.0); minor and patch keep
their meaning. Move to **1.0.0** when the sections and the data format feel
settled.

## Changelog

[`CHANGELOG.md`](../CHANGELOG.md) follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Add a line under
`## [Unreleased]` with any change worth telling, under Added, Changed, Fixed or
Removed. Written for the person using the app, not as a list of commits.
`cargo release` renames the section to `## [X.Y.Z] - date` and opens a new,
empty Unreleased.

## Cutting a release

You need [cargo-release](https://github.com/crate-ci/cargo-release) once:
`cargo install cargo-release --locked`. Its config is
[`release.toml`](../release.toml). It bumps, commits and tags, and **never
pushes or publishes**.

1. On `main`, up to date, with a clean tree, check that CI passed on the last
   commit.
2. Make sure the Unreleased section of `CHANGELOG.md` lists the changes, and
   pick the bump from the table above.
3. Preview. Without `--execute`, nothing is written:

   ```sh
   cargo release patch      # or minor, or major
   ```

4. Release. This sets the version in the root `Cargo.toml` and `Cargo.lock`, dates the
   changelog, commits `Release X.Y.Z` and tags `vX.Y.Z`:

   ```sh
   cargo release patch --execute
   ```

5. Push the commit, then the tag:

   ```sh
   git push origin main
   git push origin vX.Y.Z
   ```

The tag starts the Release workflow, which checks the tag against
`Cargo.toml`, then builds and publishes the packages, below.

## Packages

The Release workflow (`.github/workflows/release.workflow.yml`) runs one
`desktop/scripts/package-*` script per system and publishes what they build as the
GitHub Release for the tag, marked as the latest:

| File | Built on | |
| --- | --- | --- |
| `oh-my-deutsch-X.Y.Z-macos-arm64.dmg` | `macos-latest` (Apple Silicon) | ad-hoc signed `.app` |
| `oh-my-deutsch-X.Y.Z-windows-x64-setup.exe` | `windows-latest` | Inno Setup installer, unsigned |
| `oh-my-deutsch-X.Y.Z-windows-x64-portable.zip` | `windows-latest` | the `.exe` alone |
| `oh-my-deutsch_X.Y.Z_amd64.deb` | `ubuntu-22.04` | `Depends` from `dpkg-shlibdeps` |
| `oh-my-deutsch-X.Y.Z-linux-x64.tar.gz` | `ubuntu-22.04` | binary, desktop file, icons, `install.sh` |
| `SHA256SUMS.txt` | | checksums of all of the above |

Linux builds on the oldest Ubuntu runner on purpose: the binary needs the glibc
it was built against or newer, so 22.04's 2.35 sets the floor. When GitHub
retires that runner, build in an `ubuntu:22.04` container instead of moving to a
newer runner.

Each job also tries its package: it mounts the DMG and checks the signature,
installs and uninstalls the Windows setup silently, and installs the `.deb`
with apt, which fails if a `Depends` package doesn't exist. They launch the
app for a few seconds too, but only report it, because a CI machine may have
no GPU. The logs show the linked libraries (and the Windows `.exe`'s DLLs,
which must not include the Visual C++ runtime) and the glibc floor.

The release notes are the version's CHANGELOG section and a link to
[INSTALL.md](INSTALL.md). Nothing is signed with a paid certificate (no Apple
Developer ID, no Windows code signing): INSTALL.md walks users past the
warnings that causes. Keep the identity `dev.hmny.oh-my-deutsch` (bundle id,
Inno `AppId`) and the `.deb` name `oh-my-deutsch` unchanged, or an update
installs as a second app.

### When the Release appears

The Release is only made once all three systems built and passed their checks:
if one fails, nothing is published, and rerunning the failed job finishes the
release. To try the packages before tagging, run the workflow by hand (below).
After it's out, download the file for your system, check it against
`SHA256SUMS.txt`, install it over the previous version and open it.

### Trying the packages without a release

Actions → Release → **Run workflow** builds and tries the packages for any
branch, without a tag and without making a Release. The files and their
checksums are attached to the run as the `packages` artifact. Locally, the
scripts work on their own system: `desktop/scripts/package-macos` on a Mac, and
so on; they run from the repository root, whatever the current folder, and
write to `dist/` there.

### The first release

`0.1.0` is already in `Cargo.toml`, so the first release tags it as it is,
without a bump. Leave out the level:

```sh
cargo release            # preview
cargo release --execute  # commits "Release 0.1.0" (the dated changelog), tags v0.1.0
git push origin main
git push origin v0.1.0
```

### If something went wrong

Before pushing, a release is only local, so undo it with
`git tag -d vX.Y.Z && git reset --hard HEAD~1`. After a tag is pushed, don't
move it: fix forward with a patch release.
