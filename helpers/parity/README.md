# Parity cases

The mobile app ports some of the desktop's logic from Rust to TypeScript. The cases here are
run by both, so the two can't drift: change a rule in one app and its test fails until the other
app and the cases agree.

| File           | What                                       | Desktop test                              | Mobile test                             |
| -------------- | ------------------------------------------ | ----------------------------------------- | --------------------------------------- |
| `check.json`   | answer checking, `practice/check`          | `practice::check::tests::parity_cases`    | `mobile/__tests__/check.test.ts`        |
| `leitner.json` | `next_box`, due times, `due` counts        | `store::tests::leitner_parity_cases`      | `mobile/__tests__/leitner.test.ts`      |
| `session.json` | the session queue, retries, first tries    | `practice::session::tests::parity_cases`  | `mobile/__tests__/session.test.ts`      |
| `review.json`  | lesson review keys, weights, draw order, warm-up | `content` crate, `review::tests::key_parity_cases`; `practice::review::tests::parity_cases_match` | `mobile/__tests__/review.test.ts` |
| `setup.json`   | setup filters, choices, saved JSON, counts | `practice::setup::tests::parity_cases`    | `mobile/__tests__/setup.test.ts`        |
| `stats.json`   | the Progress reports, `stats/`             | `stats::tests::parity_cases`              | `mobile/__tests__/stats-parity.test.ts` |
| `lessons/`     | parsing a lesson, its Markdown included    | `content` crate, `parity::lesson_cases`   | `mobile/__tests__/content.test.ts`      |
| `content.json` | the counts of the whole of `content/`      | `content` crate, `parity::content_counts` | `mobile/__tests__/content.test.ts`      |

Each case is one line: the input and the expected result, with an optional `note` on why it's
there. Invisible characters are written as `\u` escapes. Add a case for every edge you fix.

`lessons/` holds lessons, each `<name>.md` with its `<name>.json`: the lesson as the mobile app
sees it (`lesson`, with the body, `Lesen` texts and hints as blocks and inlines), or the `error`
parsing it must fail with. The desktop builds that tree from its parser's output with
pulldown-cmark (`content/src/markdown.rs`, test only), the mobile app with micromark
(`mobile/lib/content/markdown.ts`). `content.json` is what the whole of `content/` holds: units,
lessons, exercise items (in total and per lesson), drill entries and vocabulary topics. Both apps
parse all of it and must find exactly that, so update it when content is added or removed.

`stats.json` cases are a store's rows in and the reports out. Their times are local wall-clock
times, which each test turns into Unix seconds with SQLite in the machine's time zone, so streaks
and day boundaries are tested the same way anywhere.
