# Releasing

How Oh My Deutsch is versioned and how a release is cut.

## One source of truth

The version lives in one place: `version` in [`Cargo.toml`](../Cargo.toml).
Everything else reads it from there:

- the app, at build time, through `env!("CARGO_PKG_VERSION")` (About Oh My
  Deutsch in the app menu);
- `cargo bundle`, which writes it into the `.app`'s Info.plist;
- the packaging scripts and the release workflow.

Never type a version anywhere else. A release is a git tag `vX.Y.Z` on the
commit that sets `version = "X.Y.Z"`; the Release workflow
(`.github/workflows/release.workflow.yml`) fails when a tag and `Cargo.toml`
disagree.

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

4. Release. This sets the version in `Cargo.toml` and `Cargo.lock`, dates the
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
`Cargo.toml`.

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
