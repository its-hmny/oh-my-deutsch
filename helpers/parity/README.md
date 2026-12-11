# Parity cases

The mobile app ports some of the desktop's logic from Rust to TypeScript. The cases here are
run by both, so the two can't drift: change a rule in one app and its test fails until the other
app and the cases agree.

| File         | Desktop test                           | Mobile test                      |
| ------------ | -------------------------------------- | -------------------------------- |
| `check.json` | `practice::check::tests::parity_cases` | `mobile/__tests__/check.test.ts` |

Each case is one line: the input and the expected result, with an optional `note` on why it's
there. Invisible characters are written as `\u` escapes. Add a case for every edge you fix.
