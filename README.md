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
- [x] Irregular verbs data (`content/drills/irregular_verbs.toml`, 244 verbs)
- [ ] Nouns data (`nouns.toml`), in progress
- [ ] Prefix verbs data (`prefix_verbs.toml`), in progress
- [ ] Content loading (`src/content/`)
- [ ] Answer checking and session queue (`src/practice/`)
- [ ] Progress database and spaced repetition (`src/store/`)
- [ ] Articles drill UI
- [ ] Prefix verbs drill UI
- [ ] Irregular verbs drill UI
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

## Layout

```
content/
  drills/               # one TOML file per drill
  lessons/              # later: per-lesson notes and exercises
Syllabus/               # rough lesson notes, 000 is the index
src/
  main.rs               # app bootstrap: init GPUI Kit, open the main window
  app.rs                # root view: sidebar navigation + active pane
  content/              # planned: models and loaders for content/*.toml
  practice/             # planned: answer checking, session queue
  store/                # planned: SQLite progress + spaced repetition
  ui/
    mod.rs              # shared page frame (title + description)
    lessons.rs          # Lessons pane
    drills.rs           # Drills pane
    drills/<drill>.rs   # planned: one file per drill
```

## Adding content

Drill content lives in `content/drills/`:

| File | Drill | Top-level array |
| --- | --- | --- |
| `nouns.toml` | Articles | `nouns` |
| `prefix_verbs.toml` | Prefix verbs → meaning | `verbs` |
| `irregular_verbs.toml` | Irregular verbs | `verbs` |

To add an entry, add one line to the array, keeping it sorted alphabetically:

```toml
  { infinitive = "anfangen", en = "to begin, to start", kind = "strong", praeteritum = "fing an", partizip2 = "angefangen", auxiliary = "haben", present_3sg = "fängt an", level = "A1" },
```

- The comment block at the top of each file and the
  [content schemas](docs/ARCHITECTURE.md#content) list every field.
- The headword (`word`, `verb` or `infinitive`) identifies the item in your
  progress (for nouns, `word` plus `article`). Keep it unique, and note that
  renaming it resets that item's progress.
- Files are embedded in the binary, so rebuild (`cargo run`) to see changes.

## Dependencies

Everything UI-related comes from the single `gpui-kit` crate, pinned to an
exact version. It re-exports GPUI (`use gpui_kit::*;`), so you don't need a
separate `gpui` git dependency. Content and progress will add `serde`, `toml`
and `rusqlite`; the project keeps dependencies few. `Cargo.lock` is committed
so builds stay reproducible.
