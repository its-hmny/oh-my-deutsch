<p align="center"><img src="desktop/assets/icon.png" width="160" alt="Oh My Deutsch"></p>

# oh-my-deutsch

Simple GUI tool to practice German with highly customized exercises. A personal
desktop app built with [GPUI](https://www.gpui.rs/)
via [GPUI Kit](https://gpui-kit.com/).

The app follows the system's light/dark appearance and switches live when it changes.

## Download

Installers for macOS (Apple Silicon), Windows and Linux are on the
[releases page](https://github.com/its-hmny/oh-my-deutsch/releases/latest).
[docs/INSTALL.md](docs/INSTALL.md) says which file to pick and how to open it
the first time, since the app isn't signed with a paid certificate. Lessons
and drills work right away; Conversation and Voice download a chat model
first (about 4.6 GB).

## What it does

The app has five sections:

- **Lessons** are short, focused lessons in markdown, each ending with
  exercises: grammar, vocabulary for one domain (food, clothes, the home, …)
  and everyday conversation. The [curriculum](content/lessons/CURRICULUM.md)
  plans 15 units from A1 to C1, and all of them are written (114 lessons).
- **Drills** are in-depth lexical practice, with many examples each:
  - **Articles:** shown a noun, answer der/die/das. Plurals take die.
  - **Prefix verbs → meaning:** shown a verb such as *umbringen*, type its
    English meaning. Answers must match exactly, and you can override a miss
    (a typo, or a meaning that's missing) with "I was right".
  - **Irregular verbs:** shown the infinitive, type the Präteritum (er/sie/es)
    and the Partizip II.
  - **Vocabulary**, English → German and German → English, with separate
    progress: about 1,700 words from the lessons' vocabulary tables. Type the
    German word (the article is optional, but checked if you type it) or the
    English meaning (close answers accepted).
  - **Lesson review (Wiederholung):** single exercise items from the lessons
    you've done, mixed across lessons and exercise types, so you recall the
    rule rather than the lesson's answers. Items you've never reviewed lean
    towards lessons done long ago and the exercise types you score lowest on.
    After three or more days without practice, opening a new lesson offers a
    10-item review first, which you can skip.
  - **Cases (Kasus):** a sentence with a gap and a cue word under it, such as
    *Die Katze steht auf ___ (der) Tisch.* Pick the form from a grid of cases
    and genders (Nominativ, Akkusativ, Dativ in this version). The feedback
    tells a wrong form from the right word picked for the wrong reason, and
    walks you from the trigger to the case, the gender and the form.
  - Each drill opens on a **setup screen**: pick the level (it starts at the
    level of your lessons), the drill's own filters (topics, separable
    or inseparable verbs, nouns/verbs/other words, units and exercise types) and the session length, then press Enter. The
    choice is remembered per drill.
- **Conversation** is a chat in German: free chat, a topic, a role-play, or the
  topic of the day. Every message you write is checked, with mistakes
  underlined and explained. It runs on a chat model on your computer
  ([Gemma 4 E4B](https://ai.google.dev/gemma), through
  [llama.cpp](https://github.com/ggml-org/llama.cpp), which is built into the
  app); the first visit offers a one-time download of about 4.6 GB, and nothing
  you write leaves your computer. When chats outgrow it, Settings › Chat model
  can switch to Claude or ChatGPT instead, with your own API key (kept in the
  system keychain); then what you write is sent to that provider, and each chat
  shows the tokens it used.
- **Voice** is the same chat, out loud: hold Space to speak, check what was
  heard, and listen to the reply, at a slower pace if you like. Speech
  recognition ([Parakeet](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3))
  and the voices ([Piper](https://github.com/rhasspy/piper)) run on your Mac;
  the first visit offers a one-time download of about 600 MB.
- **Progress** shows how you're doing: an overview, your lessons, and each
  drill, over the last 7, 30 or 90 days or all time.

Content is hand-curated and committed under `content/`: TOML for drills and
chat topics, markdown for lessons. Progress is saved locally in SQLite, and a
simple spaced-repetition scheme (Leitner boxes) brings back the items you got
wrong.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the module layout, content
schemas, progress model and conventions, and [`docs/design/`](docs/design/) for
the design of each larger feature.

## Roadmap

Everything above is built. Next:

- **More drills:** plurals, auxiliaries and present-tense forms, verbs with
  prepositions, prepositions and case, adjective endings. See
  [docs/design/drill-ideas.md](docs/design/drill-ideas.md).
- **Voice, a bigger model:** if the local recognizer turns out too forgiving
  of mistakes (it sometimes hears what you meant, not what you said), try a
  larger or cloud one. See [design/voice.md](docs/design/voice.md#risks).

## Prerequisites

The app is built and used on macOS and Linux. CI also runs its checks on Windows.

- **[mise](https://mise.jdx.dev)**, which installs the pinned Rust, Node and pnpm
  for this project only: `mise trust && mise install` in the repository.
  [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) has the details, where everything
  goes and how to clean it all up. Without mise: Rust 1.100 or later (the MSRV of
  GPUI Kit's dependency graph) via [rustup](https://rustup.rs/), and the Node
  and pnpm versions in `mise.toml`.
- **macOS 15 or later**, with the **Xcode Command Line Tools**:
  `xcode-select --install`. Full Xcode is *not* required. GPUI Kit compiles its
  Metal shaders at runtime (`runtime_shaders`), so you don't need the offline
  `metal` compiler.
- **Windows 10 or 11**, with the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
  and their *Desktop development with C++* workload, which rustup's default
  MSVC toolchain needs. It includes the Windows SDK and its resource compiler,
  which GPUI's build uses.
- **Linux**, with the headers GPUI and the audio library link against. On
  Debian or Ubuntu:

  ```sh
  sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
    libvulkan-dev libasound2-dev libfontconfig-dev libssl-dev pkg-config
  ```
- **CMake** and **libclang**, which build llama.cpp into the app (the chat
  model): on macOS `brew install cmake` (libclang comes with the Command Line
  Tools); on Windows the Build Tools' C++ workload includes CMake, and
  `winget install LLVM.LLVM` adds libclang; on Debian or Ubuntu
  `sudo apt-get install cmake clang`. The first build compiles llama.cpp, a
  couple of minutes; later builds reuse it.
- **The Vulkan SDK** on Windows and Linux, for llama.cpp's Vulkan backend (the
  chat model on the GPU): its headers, the `glslc` shader compiler and
  SPIRV-Headers. On Windows, the [LunarG Vulkan SDK](https://vulkan.lunarg.com/sdk/home),
  which sets `VULKAN_SDK`; on Debian or Ubuntu
  `sudo apt-get install libvulkan-dev glslc spirv-headers`. Not needed on macOS,
  which uses Metal.

  On Windows, three more things, as CI does (`.github/workflows/ci.workflow.yml`):
  - If your SDK has no `SPIRV-HeadersConfig.cmake` (1.4.309 hasn't), install
    [SPIRV-Headers](https://github.com/KhronosGroup/SPIRV-Headers) from the tag
    matching the SDK and add its folder to `CMAKE_PREFIX_PATH`.
  - Build from a *Developer PowerShell for VS* with `CMAKE_GENERATOR=Ninja`:
    with Visual Studio's own generator, llama.cpp's shader generator builds
    its steps out of order and fails.
  - Keep the build folder's path short, such as `CARGO_TARGET_DIR=C:\target`
    (the folder must be named `target`, which the speech library looks for):
    a path in llama.cpp's Vulkan build passes Windows' 260-character limit
    when the repository's own path is longer than about 30 characters.

  CI installs the same list (`.github/workflows/ci.workflow.yml`).
  On Arch, see [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#system-libraries).

## Build and run

```sh
cargo build           # first build compiles GPUI and takes a few minutes
cargo run             # opens the main window
cargo run --release   # faster, smoother UI
```

### Screenshots

[`docs/screenshots/`](docs/screenshots/) holds the app's main screens in light and
dark mode. They're generated, not taken by hand: after a UI change, run

```sh
cargo screenshots   # alias for: cargo run --package screenshots
```

and commit the updated images with the change. The window renders offscreen with
an in-memory progress database and a fixed random seed, so the output is
identical between runs and doesn't need screen-recording permission. It runs on
a Mac with a Retina screen only: GPUI draws a window offscreen only there. The steps
live in [`helpers/screenshots`](helpers/screenshots/src/main.rs).

### Packages

`cargo run` shows a generic icon in the Dock, because GPUI has no API for
setting the app icon at runtime. The packaged app has its own. Each system has
a script that builds the release binary and packages it into `dist/`:

```sh
desktop/scripts/package-macos          # macOS: Oh My Deutsch.app in a .dmg, ad-hoc signed
desktop/scripts/package-windows.ps1    # Windows: Inno Setup installer and a portable zip (needs Inno Setup 6)
desktop/scripts/package-linux          # Debian/Ubuntu: a .tar.gz and a .deb (needs dpkg-dev)
```

What goes around the binary lives in [`desktop/packaging/`](desktop/packaging/): the `.app`'s
Info.plist with the text macOS shows when Voice first asks for the microphone,
the Inno Setup script, the desktop file and the `.deb` control template, and
the icons, generated from `desktop/assets/icon.png` by `desktop/scripts/make-icons`. The
Release workflow runs the scripts for every release; see
[docs/RELEASING.md](docs/RELEASING.md).

### Releases

The version is the workspace `version` in the root `Cargo.toml`, shown under About Oh My Deutsch.
Releases are `vX.Y.Z` tags cut with `cargo release`; the Release workflow
builds the packages for them. The policy and the steps are in
[docs/RELEASING.md](docs/RELEASING.md), the changes in
[CHANGELOG.md](CHANGELOG.md).

## Layout

```
Cargo.toml                 # the Cargo workspace (desktop, helpers/*) and the project's version
mise.toml                  # the pinned toolchain: Rust, Node, pnpm (docs/DEVELOPMENT.md)
package.json               # the pnpm workspace root (the phone app is mobile/), with pnpm-workspace.yaml and pnpm-lock.yaml
content/                   # the content, and the crate that parses it (src/); the mobile app reads it too
  drills/                  # one TOML file per drill
  lessons/                 # markdown lessons with exercises, one folder per unit
  chat/                    # conversation topics and role-play scenarios
desktop/                   # the desktop app, the `oh-my-deutsch` crate
  assets/                  # icon.png (1024px source), icon.icns (app bundle), logo-128.png (sidebar)
  packaging/               # Info.plist, Inno Setup script, desktop file, .deb control, icons
  scripts/                 # package-macos, package-windows.ps1, package-linux, make-icons
  src/
    main.rs                # calls lib.rs's run()
    lib.rs                 # bootstrap: open the progress DB, load content, open the window
    app.rs                 # root view: sidebar navigation + active pane
    practice/              # drill ids, answer checking, session queue, drill setups
    store/                 # SQLite progress + Leitner spaced repetition
    stats/                 # Progress numbers derived from the store and content
    models.rs              # the downloaded models (speech and chat): download, checksum, install
    chat/                  # conversation engine: the local chat model (llama.cpp) or a cloud one, prompts, feedback
    voice/                 # speech engine: speech-to-text, text-to-speech, playback
    ui/
      mod.rs               # shared page frame (title + description)
      kit.rs               # building blocks shared by drills and chat
      lessons/             # Lessons pane: units, reader, exercises
      drills/
        mod.rs             # Drills pane: list with stats, setup screen, opens a drill
        setup.rs           # the setup screen shown before every drill
        kit.rs             # shared drill layout: header, hint, verdict, details card, summary
        <drill>.rs         # one view per drill
      chat/                # Conversation pane: start screen, past chats, open chat
      voice/               # Voice: model setup card and the open voice chat
      progress/            # Progress pane: tabs, range selector, charts
docs/
  INSTALL.md               # for users: downloading, opening the first time, uninstalling
  DEVELOPMENT.md           # for contributors: the mise toolchain, system libraries, cleaning up
  screenshots/             # generated by `cargo screenshots`
migrations/                # the progress database's schema, shared by both apps
helpers/
  screenshots/             # renders docs/screenshots/ (`cargo screenshots`)
  parity/                  # test cases both apps run, so the mobile app's ports match the desktop
```

Progress is stored in `progress.db` in the app's data folder:
`~/Library/Application Support/oh-my-deutsch` on macOS,
`%APPDATA%\oh-my-deutsch` on Windows and `~/.local/share/oh-my-deutsch` on
Linux. Settings › Data shows where it is. Delete that file to start over. Voice's models live next to it, in
`models/`; remove them from the setup card on the Voice start screen.

## Adding content

Drill content lives in `content/drills/`:

| File | Drill | Top-level array | Key field |
| --- | --- | --- | --- |
| `nouns.toml` | Articles | `nouns` | `word` |
| `prefix_verbs.toml` | Prefix verbs → meaning | `verbs` | `verb` |
| `irregular_verbs.toml` | Irregular verbs | `verbs` | `infinitive` |
| `cases.toml` | Cases | `sentences` | `text`, with each cue word |

The vocabulary drills have no file of their own: they read the `## Wortschatz`
tables of the lessons, so a word added to a lesson is drilled too. Follow the
[Wortschatz rows](content/lessons/README.md#wortschatz-rows) rules; `cargo test`
names any row that breaks them. The German word is its key.

The lesson review has no file either: its items are the lessons' exercises. An
item's key is its lesson id and its text, so editing an item makes it a new one
with no review history.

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
(content), `rusqlite` with bundled SQLite and `dirs` (progress) and `fastrand`
(shuffling). Voice adds `sherpa-onnx` and
`piper-phonemize` (speech models), `cpal` (playback), and `ureq` and `sha2`
(model downloads). `Cargo.lock` is committed so
builds stay reproducible.
