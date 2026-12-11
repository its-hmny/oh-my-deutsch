# Parity cases

The mobile app ports some of the desktop's logic from Rust to TypeScript. The cases here are
run by both, so the two can't drift: change a rule in one app and its test fails until the other
app and the cases agree.

| File           | What                                | Desktop test                           | Mobile test                             |
| -------------- | ----------------------------------- | -------------------------------------- | --------------------------------------- |
| `check.json`   | answer checking, `practice/check`   | `practice::check::tests::parity_cases` | `mobile/__tests__/check.test.ts`        |
| `leitner.json` | `next_box`, due times, `due` counts | `store::tests::leitner_parity_cases`   | `mobile/__tests__/leitner.test.ts`      |
| `stats.json`   | the Progress reports, `stats/`      | `stats::tests::parity_cases`           | `mobile/__tests__/stats-parity.test.ts` |

Each case is one line: the input and the expected result, with an optional `note` on why it's
there. Invisible characters are written as `\u` escapes. Add a case for every edge you fix.

`stats.json` cases are a store's rows in and the reports out. Their times are local wall-clock
times, which each test turns into Unix seconds with SQLite in the machine's time zone, so streaks
and day boundaries are tested the same way anywhere.
