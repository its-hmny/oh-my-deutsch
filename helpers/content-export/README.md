# content-export

Compiles `content/` into the mobile app's content bundle, so the app works
offline and never parses Markdown or TOML:

- `content/bundle/bundle.json`: every lesson, drill and chat entry. It has no
  version: the mobile app reads the project's from `Cargo.toml`, so a release
  doesn't make the bundle stale.
- `content/bundle/types.ts`: its TypeScript types, generated with
  [ts-rs](https://github.com/Aleph-Alpha/ts-rs) from the Rust types in
  `src/bundle.rs`.

```sh
cargo run -p content-export              # regenerate content/bundle/
cargo run -p content-export -- --check   # fail if it's stale
cargo run -p content-export -- --out DIR # write somewhere else
```

Both files are committed. `cargo test` fails while they are stale, and when a
lesson uses Markdown the bundle can't express, so after editing anything in
`content/` run the first command and commit the result.

## How it works

The tool reuses the desktop's parser, the `oh-my-deutsch-content` crate in
`content/`, and its tests. It converts the parsed content into the bundle's types,
which mirror the parser's with camelCase fields, and turns the Markdown parts into
a tree of blocks (`src/markdown.rs`, with
[pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark)):

- a lesson's `body`, and a `Lesen` group's `text` (one line per source line, as on
  the desktop), are `Block[]`: `heading` (levels 2–4; the `##` ones are the
  sections), `paragraph`, `list`, `table`, `tip` (a `> **Tipp:**` box, without the
  label) and `quote` (another quoted text, such as a job ad);
- the text inside them, and an exercise's `hint`, is `Inline[]`: a plain string,
  or `emphasis`, `strong` or `break`.

Anything else, such as links, code, HTML or a new `> **Label:**` callout, is an
error naming the lesson. Map it in `src/markdown.rs` and in the mobile renderer
before a lesson uses it.

Exercise items keep the data the answer checking needs: `accepted` answers for
typed items (multi-gap answers separate the gaps with `, `), `options` and
`correct` for choices, `answer` for richtig/falsch, and `left`/`right` for pairs.
Prompts, options and pairs are plain text, as written.

The JSON puts each lesson, word and other entry on one line, so a changed lesson
is a one-line diff and the file stays near its compact size.

## In the mobile app

Import the committed files from `content/bundle/`; the app needs no Rust:

```ts
import type { Bundle } from "../content/bundle/types";
import data from "../content/bundle/bundle.json";

export const bundle = data as unknown as Bundle;
```

Metro has to see `content/` (it's outside `mobile/`), so add it to
`watchFolders` in `metro.config.js`, and turn on `resolveJsonModule` in
`tsconfig.json`. Look lessons up by id from `bundle.course.lessons`, in the order
of `bundle.course.units`. Persist progress under the same keys as the desktop:
lesson ids, and the item keys named in `types.ts` (`Noun.word`, `Word.key`, …).
