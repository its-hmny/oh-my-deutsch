# oh-my-deutsch

Simple GUI tool to practice German with highly customized exercises. A personal
desktop app built with [GPUI](https://www.gpui.rs/)
via [GPUI Kit](https://gpui-kit.com/).

![Drills pane, light](docs/screenshots/drills.png)
![Drills pane, dark](docs/screenshots/drills-dark.png)

The app follows the macOS light/dark appearance and switches live when it changes.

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
src/
  main.rs         # app bootstrap: init GPUI Kit, open the main window
  app.rs          # root view: sidebar navigation + active pane
  ui/
    mod.rs        # shared page frame (title + description)
    lessons.rs    # Lessons pane (placeholder for the 26 syllabus lessons)
    drills.rs     # Drills pane: articles, prefix verbs, irregular verbs
```

## Dependencies

Everything comes from the single `gpui-kit` crate, pinned to an exact version.
It re-exports GPUI (`use gpui_kit::*;`), so you don't need a separate `gpui` git
dependency. `Cargo.lock` is committed so builds stay reproducible.
