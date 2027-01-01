# Progress section: design

Status: agreed with the owner on 2026-11-30 and implemented, both phases, on
the `design/stats` branch. The owner asked for the store, schema and content
changes to be made here rather than by the coordinator; they may be amended
when the branch is rebased. "Implementation notes" at the end lists where the
build differs from the plan below.

## Purpose

The learner opens Progress to answer three questions:

1. Am I keeping up? (activity, streak, items due now)
2. How far through the material am I? (mastered, lessons done)
3. Where am I weak? (trouble items, accuracy by category)

The section only shows information. It has no commands that start practice or
open other views (owner decision). Practising stays in Drills and Lessons.

## Decisions

| Topic | Decision |
| --- | --- |
| Placement | A new sidebar entry, **Progress**, after Drills. |
| Navigation | One page with a tab bar: Overview, Lessons, Articles, Cases, Prefix verbs, Irregular verbs, Vocab EN → DE, Vocab DE → EN, Lesson review (Lessons moved after Overview on 2026-11-30; the vocabulary tabs were added with the Vocabulary drills on 2026-12-02). Cases was added after Articles on 2026-12-30, as both train articles. |
| Time range | A selector with **7 days, 30 days, 90 days, All**, shared by all tabs. Default 30 days. |
| Mastered | Leitner box 5, as `DrillStats::mastered` counts it today. See "Known caveats". |
| Actions | None. No "Practice" buttons, no "practice these items". |
| Due forecast | Dropped (was O4 and D4). "Due now" stays as a number. |
| Motivation | A streak is shown. No daily goal for now, so no settings table. |

Defaults chosen by the design lead, open to change by the owner:

- **Streak:** consecutive local calendar days with at least one drill answer or
  lesson run. If nothing has been practised yet today, the streak counts up to
  yesterday and is not broken until the day ends.
- **Lesson done:** the lesson has at least one recorded run. Low scores show up
  in "Lessons to revisit" instead.
- **Revisit threshold:** best score under 80 %, or last run more than 30 days ago.
- **Accuracy:** correct answers / answers within the selected range. Until S1
  lands this includes in-session retries; after S1 it is first-try accuracy.

## Layout

The page uses the existing `ui::page` frame (title, description, content). The
tab bar and the range selector share one row: tabs on the leading edge, range
on the trailing edge as a small segmented control. Only the tab body scrolls.
Each tab reads top to bottom: summary figures, then charts, then tables.

### Overview

```
┌──────────────┬──────────────────────────────────────────────────────────┐
│ [logo] Oh My │  Progress                                                │
│       Deutsch│  How your German is coming along.                        │
│              │                                                          │
│  ▢ Lessons   │  [Overview] Lessons  Articles  Prefix verbs  Irregular   │
│  ▢ Drills    │                                     [7d|30d|90d|All]     │
│  ▣ Progress  │  ─────────────────────────────────────────────────────── │
│              │  Due now      Streak        Answers      Accuracy        │
│              │  38 items     6 days        412          87 %            │
│              │                                                          │
│              │  Activity                                                │
│              │  ▁▃▅ ▂▇▆▃  ▅▆▇▅▃▁ ▂▄▆█▅▃▂ ▄▅▆▇█▆                          │
│              │                                                          │
│              │  Accuracy                                                │
│              │  ── line, 0–100 % ──                                     │
│              │                                                          │
│              │  Time practised            (after S1)                    │
│              │  ▂▃▅ ▁▆▅▂  ▄▅▆▄▂▁ ▁▃▅▇▄▂▁ ▃▄▅▆▇▅                          │
│              │                                                          │
│              │  Vocabulary                                              │
│              │  Articles         ████████░░░░░░░  112 / 280 mastered    │
│              │  Prefix verbs     ███░░░░░░░░░░░░   31 / 175             │
│              │  Irregular verbs  █████░░░░░░░░░░   58 / 244             │
└──────────────┴──────────────────────────────────────────────────────────┘
```

### Drill tab (shared template)

All three drills use the same structure, like the drill kit. The
drill-specific block sits between the charts and the trouble-items table.

```
│  Overview  Lessons [Articles] Prefix verbs  Irregular   [7d|30d|90d|All]  │
│  ───────────────────────────────────────────────────────────────────────  │
│  Seen         Mastered     Due now     Accuracy                           │
│  214 / 280    112          21          87 %                               │
│                                                                           │
│  Boxes                           Accuracy by level                        │
│  1 ▇▇▇ 24                        A1 ▇▇▇▇▇▇▇▇▇ 93 %                         │
│  2 ▇▇▇▇▇ 38                      A2 ▇▇▇▇▇▇▇▇ 86 %                          │
│  3 ▇▇▇▇ 31                       B1 ▇▇▇▇▇▇ 71 %                            │
│  4 ▇▇ 9                          B2 ▇▇▇▇▇ 64 %                             │
│  5 ▇▇▇▇▇▇▇▇▇ 112                                                          │
│  66 not seen yet                                                          │
│                                                                           │
│  Mastered over time                                                       │
│  ── stepped area ──                                                       │
│                                                                           │
│  ┄┄ drill-specific block (see below) ┄┄                                   │
│                                                                           │
│  Trouble items                                                            │
│  Item          Wrong  Accuracy  Box  Last wrong answer                    │
│  Käse            6     40 %      1   die                                  │
│  Gehalt          5     44 %      1   der                                  │
```

Articles block:

```
│  Article mix-ups               you chose →  der   die   das               │
│                                correct der   —     14    3                │
│                                correct die   5     —     2                │
│                                correct das   9     11    —                │
│                                                                           │
│  Accuracy by article           Accuracy by gender rule                    │
│  der ▇▇▇▇▇▇▇ 81 %              -e but masculine ▇▇▇ 38 %                  │
│  die ▇▇▇▇▇▇▇▇ 90 %             Ge- → das        ▇▇▇▇▇ 55 %                │
│  das ▇▇▇▇▇ 66 %                …  (sorted, weakest first)                 │
```

Prefix verbs block: accuracy by prefix (horizontal bars, weakest first),
separable and inseparable accuracy as two figures, and a base-verb family table.

Irregular verbs block: which part goes wrong (Präteritum, Partizip II,
auxiliary), accuracy by verb kind, and accuracy by ablaut pattern.

### Lessons tab

```
│  Overview [Lessons] Articles  Prefix verbs  Irregular   [7d|30d|90d|All]  │
│  ───────────────────────────────────────────────────────────────────────  │
│  A1 course  ████████░░░░░░░░  12 of 32 lessons done                       │
│                                                                           │
│  Lessons to revisit                                                       │
│  Die Uhrzeit            best 11/20   last run 34 days ago                 │
│                                                                           │
│  Accuracy by exercise type      Accuracy by lesson kind                   │
│  Übersetze ▇▇▇▇ 58 %            Grammar      ▇▇▇▇▇▇ 74 %                  │
│  Lücke     ▇▇▇▇▇▇▇ 84 %         Vocabulary   ▇▇▇▇▇▇▇▇ 88 %                │
│  …                              Conversation ▇▇▇▇▇▇▇ 80 %                 │
│                                                                           │
│  1 · Erste Schritte                         8 of 8  ███████████           │
│     Lesson                      Best    Runs  Last run                    │
│     Alphabet und Aussprache     18/20    2    3 days ago                  │
│  2 · Menschen und Dinge                     4 of 8  █████░░░░░            │
```

"Lessons to revisit" is a plain list: no Open button.

## Blocks

Each block lists its chart, data source and phase. Phase 1 needs no schema
change; phase 2 waits for the store or content change named.

"Range" means the block respects the range selector. Blocks that describe the
current state (boxes, mastered, due, completion) always show "now".

### Overview

| ID | Block | Component | Range | Data | Phase |
| --- | --- | --- | --- | --- | --- |
| O1 | Summary: due now (all drills), streak, answers, accuracy | Text figures | Answers and accuracy | `srs`, `attempts.at`, `lesson_runs.at` | 1 |
| O2 | Activity: answers per bucket | Vertical `BarChart` | Yes | `attempts` | 1 |
| O3 | Vocabulary: mastered / seen / total per drill | `Progress` rows | No | `srs` + content counts | 1 |
| O5 | Accuracy per bucket | `LineChart`, `y_domain(0..100)` | Yes | `attempts`; first-try after S1 | 1, refined by S1 |
| O6 | Time practised per bucket | Vertical `BarChart` | Yes | S1 | 2 |

### Every drill

| ID | Block | Component | Range | Data | Phase |
| --- | --- | --- | --- | --- | --- |
| D1 | Summary: seen, mastered, due now, accuracy | Text figures | Accuracy only | `srs`, `attempts` | 1 |
| D2 | Box distribution (1–5), plus "N not seen yet" as text | Horizontal `BarChart` | No | `srs` + content count | 1 |
| D3 | Trouble items: item, wrong, accuracy, box, last wrong answer | `Table`, sorted by wrong count | Yes | `attempts`, `srs` | 1 |
| D5 | Mastered over time | `AreaChart` | Yes | Replay of `attempts` | 1 |
| D6 | Accuracy by CEFR level | Horizontal `BarChart` | Yes | `attempts` + content `level` | 1 |

D3 shows at most 20 rows and only items with at least one wrong answer in the
range. Its empty state reads "No mistakes in this period."

### Articles

| ID | Block | Component | Range | Data | Phase |
| --- | --- | --- | --- | --- | --- |
| A1 | Mix-ups: correct article × chosen article | 3×3 `Table` | Yes | `attempts.answer` + content `article` | 1 |
| A2 | Accuracy by gender rule, plus "no rule" | Horizontal `BarChart`, weakest first | Yes | C1 (and S2 to exclude hinted answers) | 2 |
| A3 | Accuracy by article | Horizontal `BarChart` | Yes | `attempts` + content `article` | 1 |

### Cases

Uses the Articles tab's colour. See [cases.md](cases.md#progress).

| ID | Block | Component | Range | Data | Phase |
| --- | --- | --- | --- | --- | --- |
| K1 | Weak spots: right case × gender, first-try accuracy, hinted answers left out | 4×4 `Table` | Yes | `attempts.answer` (the picked cell) + content | — |
| K2 | Case mix-ups: right case × picked case, first tries | 4×4 `Table` | Yes | `attempts.answer` | — |
| K3 | Accuracy by trigger group | Horizontal `BarChart` | Yes | content `trigger` | — |
| K4 | Slips: wrong answers with the right word in another cell | Text figure | Yes | `attempts.answer` | — |

### Prefix verbs

| ID | Block | Component | Range | Data | Phase |
| --- | --- | --- | --- | --- | --- |
| P1 | Accuracy by prefix (prefixes with at least 5 verbs) | Horizontal `BarChart`, weakest first | Yes | `attempts` + content `prefix` | 1 |
| P2 | Separable vs inseparable accuracy | Two text figures | Yes | content `separable` | 1 |
| P3 | Families: base verb, verbs, accuracy (bases with at least 3 verbs) | `Table` | Yes | content `base` | 1 |

### Irregular verbs

| ID | Block | Component | Range | Data | Phase |
| --- | --- | --- | --- | --- | --- |
| I1 | Which part goes wrong: Präteritum, Partizip II, auxiliary | Horizontal `BarChart` | Yes | S3 | 2 |
| I2 | Accuracy by verb kind | Horizontal `BarChart` | Yes | content `kind` | 1 |
| I3 | Accuracy by ablaut pattern | Horizontal `BarChart`, weakest first | Yes | C2 | 2 |

### Vocabulary (EN → DE and DE → EN)

One tab per direction, each with its own Leitner boxes. Both use the shared
drill template, plus accuracy by word type (noun, verb, other) and by topic.
Both tabs use the Lessons tab's colour, as the five chart colours were taken.
See [vocabulary.md](vocabulary.md).

### Lessons

| ID | Block | Component | Range | Data | Phase |
| --- | --- | --- | --- | --- | --- |
| L1 | Course and per-unit completion | `Progress` | No | `lesson_runs` + content units | 1 |
| L2 | Lesson table per unit: best, runs, last run | `Table` | No | `Store::lesson_progress` | 1 |
| L3 | Lessons to revisit | List | No | `lesson_progress` | 1 |
| L4 | Accuracy by exercise type | Horizontal `BarChart` | Yes | S4 | 2 |
| L5 | Accuracy by lesson kind | Horizontal `BarChart` | Yes | `lesson_runs` + content `kind` | 1 |

## Time buckets

| Range | Bucket | Points |
| --- | --- | --- |
| 7 days | Day | 7 |
| 30 days | Day | 30 |
| 90 days | Week | 13 |
| All | Week, or month once the history spans more than 26 weeks | varies |

Buckets use local time (`date(at, 'unixepoch', 'localtime')` in SQLite). Empty
buckets are drawn as zero so the x axis stays continuous. Accuracy buckets with
no answers are left out of the line rather than drawn as 0 %.

## Charts and styling

- Only chart types GPUI Kit had when this was designed (0.11): `BarChart`
  (single series, vertical or `BarAlignment::Left`), `LineChart` and
  `AreaChart` (single series). No stacked bars, grouped bars or heatmaps.
- Colors come from `cx.theme()`: `chart_1`…`chart_5` for series, `muted_foreground`
  for axes and labels. No raw colors. Status colors (`success`, `danger`) are
  not used for accuracy bars; a value label carries the number so color is
  never the only cue.
- Every bar shows its value as text; accuracy bars also show the answer count
  in the tooltip, so a 100 % from two answers reads as such.
- Categories with fewer than 5 answers in the range are shown muted with
  "too few answers", not hidden, so the category list stays stable.

## States

- **No data at all:** each tab shows "No answers yet. Practice a drill to see
  your progress here." (Lessons: "No lessons run yet.") No buttons.
- **No data in the range:** the range-dependent blocks show "Nothing in this
  period"; the state blocks still show.
- **Store error:** the block shows "Couldn't load progress: {error}" inline;
  the rest of the page still renders.
- **Loading:** queries run synchronously on render against a small local DB,
  so there is no loading state. Revisit if render gets slow.

## Keyboard

The tab bar and range selector are focusable and switch with the arrow keys.
The selected tab and range persist while the app runs (not across restarts).

## Store and content changes (proposed for the coordinator)

### Phase 1: read-only queries, no schema change

| Query | Returns |
| --- | --- |
| `activity(range, bucket)` | answers and correct per bucket, all drills or one drill |
| `active_days()` | distinct local days with attempts or lesson runs, for the streak |
| `box_counts(drill)` | items per box |
| `item_summaries(drill, range)` | per item: answers, wrong, last wrong answer, box |
| `mastery_history(drill, range, bucket)` | mastered count per bucket, by replaying `attempts` through the Leitner rules |
| `article_confusion(range)` | `(item, answer, count)` rows; the view joins the correct article from content |
| `attempts_by_item(drill, range)` | `(item, answers, correct)`, which the view groups by any content field (level, prefix, kind, …) |
| `lesson_runs_in(range)` | runs for L5 |

Grouping by content fields (level, article, prefix, kind) happens in Rust
after the query, since content is not in the database.

`mastery_history` relies on `Store::record` being the only writer of `srs`;
if the Leitner rules change, the replay must follow.

### Phase 2: schema changes

- **S1. Sessions.** New table `sessions(id, source TEXT, started_at, ended_at)`
  where `source` is a drill or `lesson:<id>`; new columns
  `attempts.session_id` and `attempts.first_try INTEGER`. Enables first-try
  accuracy (O5, D1, D3) and time practised (O6). Older attempts have NULLs and
  count as first tries.
- **S2. Hints.** New column `attempts.hinted INTEGER`, set when ⌘E was used.
  A2 excludes hinted answers.
- **S3. Irregular parts.** New columns `attempts.parts TEXT` holding per-part
  results for irregular verbs, e.g. `{"praeteritum":true,"partizip2":false,"auxiliary":true}`.
  An alternative is re-checking the stored `"Präteritum | Partizip II"` answer,
  but that breaks if the checker changes.
- **S4. Lesson groups.** New table
  `lesson_run_groups(run_id, group_ix, kind, correct, total)`, written by the
  lessons UI when it saves a run (coordinate with the Lessons thread).

### Phase 2: content changes

- **C1.** A stable `rule` key on nouns that have a `hint`, e.g. `rule = "ung"`,
  so A2 groups by key instead of the hint's prose (20 distinct hints today).
- **C2.** An `ablaut` key on strong verbs, e.g. `ablaut = "ei-ie-ie"`.

### Not planned

Response times, daily goals (would need a `settings` table), and any action
that starts practice from this section.

## Known caveats

- **Mastered can be reached in one day.** Once all items are seen,
  `Session::new` fills sessions with items that are not yet due, and correct
  answers still promote them, so four right answers in a row reach box 5
  without spacing. The owner chose to keep box 5 as "mastered" for now; a
  stricter definition can come later.
- **Accuracy includes retries until S1.** A wrong answer followed by a correct
  retry counts as one of each.

## Phases

1. **Phase 1 (no schema change):** sidebar entry, tabs, range selector, O1–O3,
   O5, D1–D3, D5, D6, A1, A3, P1–P3, I2, L1–L3, L5, and the phase 1 queries.
2. **Phase 2:** S1–S4 and C1–C2, then O6, A2, I1, I3, L4, and first-try
   accuracy in O5, D1 and D3.

Both are built.

## Implementation notes

Where the code is, and where it settled a detail this document left open or
differs from it:

- **Code.** Queries in `src/store/stats.rs`; all grouping, bucketing, the
  streak and the Leitner replay in `src/stats/` (unit-tested, no GPUI); the
  pane in `src/ui/progress/`. `examples/screenshots.rs` seeds six weeks of
  made-up history and renders every tab to `docs/screenshots/progress-*.png`.
- **Store.** One migration (`store::MIGRATIONS[0]`) adds S1–S4, tracked by
  `user_version`. A store session is created with a drill session's first
  answer, so sessions left without answering leave no row. Lesson runs get a
  `lesson` session from starting the exercises to finishing them; practice
  rounds of missed items stay unrecorded, as before. Irregular `parts` is
  JSON read back with SQLite's `json_extract`; after "I was right" every part
  is recorded as right.
- **Content.** C1 `rule` names are derived from the hints (e.g. all 14
  "compound: gender of last part (…)" hints are `compounds`; days, months and
  seasons share one). C2 `ablaut` patterns were derived from the forms and
  checked by hand (`backen` is `a–a–a`, `schreien` `ei–ie–ie`).
- **Thresholds.** Gender rules, verb families and ablaut patterns get a bar
  when at least 3 entries share them; prefixes at 5 verbs. A category with
  fewer than 5 first-try answers shows "too few answers" and no bar, rather
  than a muted bar, since a bar's length would overstate it.
- **Overview.** Answers and accuracy include lesson exercise items as well as
  drill answers. Time practised counts each drill answer's gap to the previous
  one in its session (or the session start), capped at 2 minutes, plus each
  lesson run's duration, capped at an hour. Answers from before migration 1
  have no session and count no time.
- **Charts.** Bars over time have no value axis (the tooltip gives the
  number); the accuracy line and mastery area have no headroom above the top
  tick, so it reads 100%. Mastery is a straight-segment area: a stepped one
  drew today's count with no width at the trailing edge. Charts don't animate
  in, since a tab's numbers aren't news each time it opens.
- **Caching.** The open tab's report is recomputed only when the tab, range,
  `Store::revision()` (bumped on every write) or the local day changes.
