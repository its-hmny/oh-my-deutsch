<p align="center"><img src="assets/icon.png" width="160" alt="Oh My Deutsch"></p>

# oh-my-deutsch

Simple GUI tool to practice German with highly customized exercises. A personal
desktop app built with [GPUI](https://www.gpui.rs/)
via [GPUI Kit](https://gpui-kit.com/).

![Drills pane, light](docs/screenshots/drills.png)
![Drills pane, dark](docs/screenshots/drills-dark.png)

The app follows the macOS light/dark appearance and switches live when it changes.

## What it does

The app has two sections:

- **Lessons** follow the course syllabus in [`Syllabus/`](Syllabus/), 26 lessons
  from A1 to B2/C1. Each lesson gets a set of practice exercises to do after
  studying it.
- **Drills** are in-depth lexical practice, with many examples each:
  - **Articles:** shown a noun, answer der/die/das. Plurals take die.
  - **Prefix verbs → meaning:** shown a verb such as *umbringen*, type its
    English meaning. Close answers are accepted, and you can override a miss
    with "I was right".
  - **Irregular verbs:** shown the infinitive, type the Präteritum (er/sie/es)
    and the Partizip II.

All content is hand-curated TOML under `content/`. Progress is saved locally in
SQLite, and a simple spaced-repetition scheme (Leitner boxes) brings back the
items you got wrong.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the module layout, content
schemas, progress model and conventions.

## Status

- [x] App shell: sidebar with Lessons and Drills, light/dark appearance
- [x] Drill content: 280 nouns, 175 prefix verbs, 244 irregular verbs
- [x] Content loading (`src/content/`)
- [x] Answer checking and session queue (`src/practice/`)
- [x] Progress database and spaced repetition (`src/store/`)
- [x] Drills list with per-drill stats (items, seen, mastered, due)
- [ ] Articles drill UI, in progress
- [ ] Prefix verbs drill UI, in progress
- [ ] Irregular verbs drill UI, in progress
- [ ] Lessons: split the syllabus into per-lesson notes and add exercises

## Prerequisites

- **macOS 15 or later.** This is the only platform tested so far.
- **Xcode Command Line Tools:** `xcode-select --install`. Full Xcode is *not*
  required. GPUI Kit compiles its Metal shaders at runtime (`runtime_shaders`),
  so you don't need the offline `metal` compiler.
- **Rust 1.92 or later**, installed via [rustup](https://rustup.rs/). That is
  the MSRV of GPUI Kit's dependency graph. The crate uses edition 2024.

## Build and run

```sh
cargo build           # first build compiles GPUI and takes a few minutes
cargo run             # opens the main window
cargo run --release   # faster, smoother UI
```

### Build a macOS app (optional)

`cargo run` shows a generic icon in the Dock, because GPUI has no API for
setting the app icon at runtime. To get a real `Oh My Deutsch.app` with the
project icon, build a bundle with
[cargo-bundle](https://github.com/burtonageo/cargo-bundle), configured under
`[package.metadata.bundle]` in `Cargo.toml`:

```sh
cargo install cargo-bundle   # once
cargo bundle --release       # → target/release/bundle/osx/Oh My Deutsch.app
```

## Layout

```
assets/                    # icon.png (1024px source), icon.icns (app bundle), logo-128.png (sidebar)
content/
  drills/                  # one TOML file per drill
  lessons/                 # later: per-lesson notes and exercises
Syllabus/                  # rough lesson notes, 000 is the index
src/
  main.rs                  # bootstrap: open the progress DB, load content, open the window
  app.rs                   # root view: sidebar navigation + active pane
  content/                 # serde models for content/*.toml, embedded at compile time
  practice/                # drill ids, answer checking, session queue
  store/                   # SQLite progress + Leitner spaced repetition
  ui/
    mod.rs                 # shared page frame (title + description)
    lessons.rs             # Lessons pane
    drills/
      mod.rs               # Drills pane: list with stats, opens a drill
      <drill>.rs           # one view per drill
```

Progress is stored in `~/Library/Application Support/oh-my-deutsch/progress.db`.
Delete that file to start over.

## Adding content

Drill content lives in `content/drills/`:

| File | Drill | Top-level array | Key field |
| --- | --- | --- | --- |
| `nouns.toml` | Articles | `nouns` | `word` |
| `prefix_verbs.toml` | Prefix verbs → meaning | `verbs` | `verb` |
| `irregular_verbs.toml` | Irregular verbs | `verbs` | `infinitive` |

To add an entry, add one line to the array. Nouns are grouped by level and
article and prefix verbs by base verb, under `#` comment headings, so put it in
the matching group. Irregular verbs are a single alphabetical list.

```toml
  { word = "Tisch", article = "der", plural = "Tische", en = "table", level = "A1" },
```

- The comment block at the top of each file and the
  [content schemas](docs/ARCHITECTURE.md#content) list every field.
- The key field identifies the item in your progress. Keep it unique, and note
  that renaming it resets that item's progress.
- If a prefix verb exists as both separable and inseparable, add two entries,
  `"<verb> (trennbar)"` and `"<verb> (untrennbar)"`.
- Files are embedded in the binary, so rebuild (`cargo run`) to see changes.
  `cargo test` checks that every file still parses.

## Dependencies

Everything UI-related comes from the single `gpui-kit` crate, pinned to an
exact version. It re-exports GPUI (`use gpui_kit::*;`), so you don't need a
separate `gpui` git dependency. Besides it the app uses `serde` and `toml`
(content), `rusqlite` with bundled SQLite and `dirs` (progress), `strsim`
(typo tolerance) and `fastrand` (shuffling). `Cargo.lock` is committed so
builds stay reproducible.
