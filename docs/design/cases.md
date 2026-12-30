# Cases (Kasus): design

Status: agreed with the owner on 2026-12-30.

## Purpose

The lessons teach the four cases one at a time (Akkusativ in Unit 04, Dativ
and the Wechselpräpositionen in Unit 05, Dativ verbs in Unit 06, Dativ
prepositions in Unit 08), and each lesson's exercises practise only its own
case. This drill mixes them inside real sentences. The learner sees a sentence
with a gap and the base form of the word to decline under it:

```
Die Katze steht auf  ____  Tisch.
                     (der)
```

To answer, they work out the chain: the **trigger** (*auf* + *wo?*, because
*stehen* is a position), so the **case** (Dativ), then the noun's **gender**
(*der Tisch*, masculine), and finally the **form** (*dem*). They answer by
picking a cell in a 4×4 declension grid, so the app sees the case and gender
they reasoned to as well as the word, and can say which step went wrong.

## Decisions

| Topic | Decision |
| --- | --- |
| Drill id | **`cases`**, persisted like the others. Title "Cases (Kasus)" in Drills and Progress, *Cases Drill* (⇧⌘7) in the menu. |
| Content | Hand-written sentences in `content/drills/cases.toml`, each tagged with its trigger, its noun and the cue words it allows. The forms are never written in the content: a declension table in code computes them. |
| Unit of practice | **One sentence with one cue word.** A sentence with `cues = ["der", "ein"]` is two items with separate Leitner state. |
| Answer | A **cell** of the 4×4 grid: Nominativ to Genitiv by Maskulin, Feminin, Neutrum and Plural, filled with the cue word's forms. Every cell with a form can be picked, in every version. A cell with no form (*ein* in the plural) is shown as "–" and can't be picked. |
| Scoring | The right cell is **correct**. The right form in another cell is a **slip**: shown in amber as "Right word, wrong reason" with the diagnosis, and counted as **wrong** for the score and the Leitner box. Any other cell is **wrong**. |
| Hint (⌘E) | The case and the noun's gender, e.g. "Dativ · masculine". A hinted answer is recorded as hinted, as in the other drills. |
| Feedback | The verdict, the diagnosis of what went wrong, and the whole chain: trigger → case → gender → form. |
| Spaced repetition | The shared Leitner store, one key per item. No change to `srs`. |
| Attempts | The picked cell goes in `attempts.answer` as `dat.m`. **No migration** (see below). |
| Setup | The shared setup screen: Level, **Cases**, **Triggers**, **Cue words**, Length. No gating by lessons. |
| Progress | A **Cases** tab: the standard blocks plus a case × gender grid of weak spots, case mix-ups, accuracy by trigger and the share of slips. |
| v1 (this branch) | *der*, *ein*, *kein* with singular nouns in Nominativ, Akkusativ and Dativ; about 200 sentences; desktop and mobile. The noun is shown already declined (*dem Jungen*): only the determiner is asked. |
| v2, v3 | v2: plurals (with the Dativ-plural *-n*) and the possessives. v3: Genitiv, with the noun's *-(e)s*. Both are content plus small code additions; nothing in v1's format or keys changes. |

## Content: `content/drills/cases.toml`

Top-level array `sentences`, model `content::cases::Sentence`, one entry per
line, grouped under `#` headings by trigger (`# ── Wechselpräpositionen ──`),
like the other drill files.

```toml
sentences = [
  # ── Wechselpräpositionen ──
  { text = "Die Katze springt auf ___ Tisch.", noun = "Tisch", trigger = "wohin", prep = "auf", verb = "springen", cues = ["der", "ein"], en = "The cat jumps onto the table.", level = "A2" },
  { text = "Die Katze steht auf ___ Tisch.", noun = "Tisch", trigger = "wo", prep = "auf", verb = "stehen", cues = ["der", "ein"], en = "The cat is standing on the table.", level = "A2" },
  # ── Dativ verbs ──
  { text = "Das Fahrrad gehört ___ Jungen da drüben.", noun = "Junge", trigger = "dative-verb", verb = "gehören", cues = ["der"], en = "The bike belongs to the boy over there.", level = "A2" },
]
```

| Field | Type | Notes |
| --- | --- | --- |
| `text` | string | The sentence with exactly one gap, `___`, followed directly by the noun as it appears in the sentence (*Jungen*, later *Kindern*, *Tisches*). With the cue word, the key. |
| `noun` | string | The noun's `word` in `nouns.toml`, which gives the gender, the plural, the English and the gender rule. |
| `trigger` | see below | Why the noun takes its case. |
| `prep` | string | The preposition, for the four preposition triggers. |
| `verb` | string | The infinitive behind the case, for `object`, `dative-verb`, `indirect-object`, `wo` and `wohin`: *sehen*, *helfen*, *geben*, *stehen*, *springen*. |
| `cues` | array | The cue words the sentence makes sense with: `der`, `ein`, `kein` in v1; later `mein`, `dein`, `sein`, `ihr`, `unser`, `euer`, and *der*-words such as `dieser`. |
| `number` | `singular` \| `plural` | Optional, `singular` by default. Plural items come in v2. |
| `en` | string | The translation, shown after answering. |
| `level` | `A1`–`B2` | The level of the sentence's grammar: A1 for Nominativ and Akkusativ, A2 for Dativ and the Wechselpräpositionen, B1 for Genitiv. |

### Triggers

The case is computed from the trigger, never written down:

| `trigger` | Case | Explanation shown | Facet |
| --- | --- | --- | --- |
| `subject` | Nominativ | "the subject (wer? was?)" | Subject |
| `predicate` | Nominativ | "after *sein* (*Das ist …*)" | Subject |
| `object` | Akkusativ | "the direct object of *sehen* (wen? was?)" | Object |
| `dative-verb` | Dativ | "*helfen* takes a Dativ object" | Dativ object |
| `indirect-object` | Dativ | "*geben*: the person who gets it (wem?)" | Dativ object |
| `akk-prep` | Akkusativ | "*für* always takes the Akkusativ" | Akkusativ preposition |
| `dat-prep` | Dativ | "*mit* always takes the Dativ" | Dativ preposition |
| `wo` | Dativ | "*auf* + wo? (*stehen*: a position) → Dativ" | Two-way preposition |
| `wohin` | Akkusativ | "*auf* + wohin? (*springen*: a movement) → Akkusativ" | Two-way preposition |
| `gen-prep` (v3) | Genitiv | "*wegen* takes the Genitiv" | Genitiv |
| `genitive` (v3) | Genitiv | "whose? (*das Auto des Vaters*)" | Genitiv |

### Pairs

Sentences with the same noun and preposition, one `wo` and one `wohin`, are a
**pair**. Nothing in the file links them: the app finds them. The feedback
shows the other half of the pair ("Compare: *Die Katze springt auf den
Tisch.* wohin? → Akkusativ"). The v1 content writes most two-way preposition
sentences as pairs, with the verb pairs the lessons teach: *stellen/stehen*,
*legen/liegen*, *setzen/sitzen*, *hängen/hängen*, and movement verbs
(*gehen*, *fahren*, *springen*, *fallen*) against position or activity verbs
(*sein*, *wohnen*, *arbeiten*, *warten*).

### Contractions

*In dem Kino*, *zu dem Arzt*, *an das Fenster* are correct but not what a
German says: it's *im*, *zum*, *ans*. So a sentence may not offer the cue
`der` where the preposition contracts with the form it takes: *an* or *in*
with *dem* or *das*, *zu* with *dem* or *der*, *von* or *bei* with *dem*. Those
sentences offer only `ein` and `kein`, or use a noun of another gender (*an
der Wand*, *in die Küche* are fine). A content test enforces it, so the drill
never teaches an unnatural sentence.

### What the content tests check

In `content/src/cases_tests.rs`, and the same checks in the phone's tests:

- every `noun` is in `nouns.toml`, and the sentence is `plural` only if the
  noun has a plural;
- each text has exactly one `___`, followed by the noun as written: the `word`;
  in v1 for a weak masculine noun not in the Nominativ, `word` + `-n`/`-en`
  (*Jungen*, *Herrn*, *Kollegen*); later the plural, its Dativ *-n*, and the
  Genitiv *-(e)s*;
- `prep` is present exactly for the preposition triggers and belongs to the
  trigger's list (`akk-prep`: *durch, für, gegen, ohne, um, bis*; `dat-prep`:
  *aus, außer, bei, gegenüber, mit, nach, seit, von, zu*; `wo`/`wohin`: *an,
  auf, hinter, in, neben, über, unter, vor, zwischen*), and appears in the
  text before the gap;
- `verb` is present for the triggers that need one;
- every cue has a form for the item's case and number (no `ein` in the
  plural), the contraction rule above holds, and `cues` isn't empty;
- `text` is unique, so every key is.

`helpers/parity/content.json` counts the sentences and the items, as for the
other drill files.

## The declension table

`content::cases` holds the grammar, in Rust, with a TypeScript port in the
phone (`mobile/lib/drills/cases.ts`):

```rust
pub enum Case { Nom, Akk, Dat, Gen }
pub enum Gender { Masc, Fem, Neut, Plural }   // the grid's columns

/// A cue word's family: how its forms are built.
pub enum Family {
    /// der, die, das: its own table.
    Definite,
    /// ein, kein, mein … : the stem + the ein-endings, with no form in the plural for `ein`.
    Ein { stem: &'static str, plural: bool },
    /// dieser, jeder, welcher (later): the stem + the der-endings.
    Der { stem: &'static str },
}

pub fn form(cue: &str, case: Case, gender: Gender) -> Option<String>;
```

The tables are the standard ones:

| | Maskulin | Feminin | Neutrum | Plural |
| --- | --- | --- | --- | --- |
| Nominativ | der · ein | die · eine | das · ein | die · – |
| Akkusativ | den · einen | die · eine | das · ein | die · – |
| Dativ | dem · einem | der · einer | dem · einem | den · – |
| Genitiv | des · eines | der · einer | des · eines | der · – |

*kein* and the possessives take the *ein* endings and have plural forms
(*keine*, *keinen*, *keiner*). *euer* drops its *e* before an ending (*eure*,
*eurem*). Adding v2's possessives or the *der*-words is a line each in the
cue list; the grid and scoring don't change.

## An item

```rust
pub struct CaseItem {
    pub key: String,          // "Die Katze steht auf ___ Tisch.#der"
    pub sentence: usize,      // index into Content::case_sentences
    pub cue: &'static str,
}
```

`Content::case_items` lists them in file order, sentence by sentence and cue
by cue; `Content::case_item(key)` looks one up. **The key** is the sentence's
text, `#`, and the cue. As in the lesson review, editing a sentence makes a new
item with no history; that's accepted, since an edit is usually a fix.

The expected answer is computed: the trigger gives the case, the noun the
gender (or `Plural`), and the table the form.

## The screen

The shared drill kit and flow, with the grid in place of the answer buttons.

```
  14 left                                              9 / 11 correct
  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

  Die Katze steht auf  ______  Tisch.                             A2
                        (der)
  [👁 Show hint ⌘E]

               Maskulin   Feminin   Neutrum    Plural
                  M          F         N         P
  Nominativ N   [ der ]   [ die ]   [ das ]   [ die ]
  Akkusativ A   [ den ]   [ die ]   [ das ]   [ die ]
  Dativ     D   [ dem ]   [ der ]   [ dem ]   [ den ]
  Genitiv   G   [ des ]   [ der ]   [ des ]   [ der ]
```

- **The sentence** wraps word by word, in a size between the kit's prompt and
  body text (`text_2xl`). The gap is a fixed-width underlined slot with the cue
  word in muted type below it. After answering, the gap shows the right form,
  so the sentence reads complete.
- **The grid** is the same shape for every item, so its layout becomes
  familiar: rows and columns never move, only the forms change with the cue's
  family. Row and column headers carry their key.
- **Keyboard:** case, then gender. Pressing a case key (`N`,
  `A`, `D`, `G`) selects that row and highlights it; a gender key (`M`, `F`,
  `N`, `P`) then answers with that cell. Because the row comes first, `N`
  means Nominativ the first time and Neutrum the second (`N N` is Nominativ
  neuter). Esc, or another case key, changes the row. The order is the
  reasoning's order: case first, then gender. The arrow keys move a cursor
  over the cells, and Space answers with the cell under it. Enter is left to
  the kit (Next, New session), so it never answers by accident.
- **Clicking** a cell answers at once, like the Articles drill's buttons.
  The cells are not Tab stops, for the same reason as there.
- **After answering:** the picked cell is red (wrong), amber (slip) or green
  (correct), and the right cell green. The right cell's row and column stay
  at full strength and every other cell is dimmed, so the chain can be read
  off the grid.

### Feedback

The verdict, then the diagnosis, then the details card:

| Picked | Verdict | Diagnosis |
| --- | --- | --- |
| right cell | Correct | – |
| right form, other cell | **Right word, wrong reason** (amber) | what's wrong about the cell, as below, then "*dem* is right, but as Dativ masculine." |
| right gender, wrong case | Wrong | "Right gender, but Akkusativ: *auf* + wo? (*stehen*) → Dativ." |
| right case, wrong gender | Wrong | "Right case, but *Tisch* is masculine: *der Tisch*." plus the noun's gender rule if it has one ("ends in -e but masculine"). |
| both wrong | Wrong | both sentences. |
| the plural column, for a singular noun | Wrong | "*Tisch* is singular here." plus the case sentence if the row is wrong too. |

**The details card** shows the whole chain, then the sentence:

```
  Die Katze steht auf dem Tisch.
  The cat is standing on the table.

  Trigger   auf + wo? (stehen: a position)
  Case      Dativ
  Gender    der Tisch · masculine
  Form      der → dem
  Compare   Die Katze springt auf den Tisch.  wohin? → Akkusativ
```

Then **Next** (Enter). There is no "I was right": the grid has no typos.

**Hint (⌘E), before answering:** "Dativ · masculine", as the owner suggested.

### The phone

The same screen in `mobile/components/drills/cases-session.tsx`, built from the
shared drill hooks (`useDrillSession`, `useSavedSetup`, `useAnswerStep`) and the
kit's `PromptView`, `VerdictLine`, `DetailsCard` and `FeedbackActions`. The
grid is `components/drills/case-grid.tsx`:

- a narrow header column (`Nom`, `Akk`, `Dat`, `Gen`) and four equal columns
  (`m`, `f`, `n`, `Pl`), filling the width: about 70 × 56 pt per cell on a
  390-pt phone, above the 44-pt minimum tap target;
- one tap answers, like the Articles drill's buttons; the colours after
  answering are the theme's `success`, `destructive` and `warning` tokens
  (all three already exist), as there;
- the sentence is a wrapping row of words with the gap as a bordered slot.

## Scoring and storage

**Outcomes.** `practice::cases::judge(item, picked) -> Judgement`:

```rust
pub enum Judgement {
    Correct,
    /// The right form in another cell: what the cell got wrong.
    Slip { case: bool, gender: bool },
    Wrong { case: bool, gender: bool },
}
```

where `case` and `gender` say whether that part of the picked cell was right.
The diagnosis text is built from it and the item. Both apps run the same
cases (`helpers/parity/cases.json`).

**Attempts.** The answer is the picked cell, written `nom|akk|dat|gen` `.`
`m|f|n|pl`, e.g. `dat.m`, in the existing `attempts.answer` column.
`correct` is true only for the right cell. Everything else Progress needs
(expected case, gender, trigger, cue, the form picked, whether it was a slip)
follows from the key and the content, so **no migration is needed**, the
schema stays at version 5 in both apps, and backups move between them
unchanged. The same holds for v2 and v3.

**Leitner.** `Session::finish_current` as for every drill: right moves the
item up a box, a slip or a wrong answer sends it back to box 1 and re-queues
it in the session.

## Setup

The shared setup screen, with the drill's `catalog()` declaring three facets,
all multiple choice (toggle chips, none means all):

| Facet | Options |
| --- | --- |
| Cases | Nominativ, Akkusativ, Dativ (and Genitiv in v3) |
| Triggers | Subject, Object, Dativ object, Akkusativ preposition, Dativ preposition, Two-way preposition (and Genitiv in v3) |
| Cue words | der, ein, kein (and possessives in v2) |

Each item has a value for each facet: the case, the trigger's facet option
(table above) and the cue (`mein` … all become one *Possessives* option in v2).
Level filters by the sentence's `level`. To practise the Wechselpräpositionen
only, pick *Two-way preposition*; for the Dativ only, *Dativ*.

## Progress

A **Cases** tab with the standard blocks (seen, mastered, due, accuracy,
Leitner boxes, mastery over time, accuracy by level, trouble items), and:

- **Weak spots**, a 4×4 grid like the answer pad: for each expected case ×
  gender, first-try accuracy and the number of answers (`60% of 5`), as a
  table. Hinted answers are left
  out, as in the Articles drill's gender rules. Cells with no items say "–".
- **Case mix-ups**, expected case × picked case, like the Articles drill's
  article mix-ups. It shows whether Dativ is read as Akkusativ more than the
  other way round.
- **Accuracy by trigger**, bars, weakest first.
- **Slips**: the share of wrong answers that had the right form in the wrong
  cell, as a figure. A high share means the forms are known and the reasoning
  isn't.

A trouble item is shown by its sentence with the cue (`Die Katze steht auf ___
Tisch. (der)`), its expected answer (`dem · Dativ m`) and the last wrong cell.
The Overview counts the drill like every other.

## v1 content

About 200 sentences, natural German at A1–A2, spread over the course's topics
(home, food, people, the city and travel, clothes, work), with the nouns from
`nouns.toml`. A missing noun is added there, with its topic and level.

| Trigger | Sentences | Units |
| --- | --- | --- |
| Subject and *sein* | 30 | 01–03 |
| Direct object | 35 | 04 |
| Akkusativ prepositions | 20 | 04 |
| Dativ verbs and indirect objects | 35 | 05, 06 |
| Dativ prepositions | 30 | 08 |
| Two-way prepositions, mostly as wo/wohin pairs | 50 | 05 |

Each sentence offers the cues it reads naturally with: most take `der` and
`ein`, `kein` where a negation is natural (*Ich habe keinen Hund*, *Er hilft
keinem Kollegen*). Weak masculine nouns (*Junge*, *Kollege*, *Nachbar*,
*Herr*, *Kunde*) appear in their declined form in a handful of sentences.

## Shared-module changes

- `content`: `cases.rs` (the model, the declension table, the triggers, the
  items and keys), `Content::case_sentences`, `case_items`, `case_item`;
  `cases_tests.rs` with the content checks; `content.json` counts.
- `practice`: `Drill::Cases` (`cases`); `cases.rs` (`judge`, the diagnosis and
  the chain's lines, the hint, pairs).
- `ui/drills/cases.rs`: the view, the grid and its keys; its arm in
  `ui/drills/mod.rs`.
- `stats/drill.rs` and `ui/progress/drill.rs`: `Detail::Cases` and its blocks.
- `menu.rs`: *Cases Drill* (⇧⌘7).
- Phone: `lib/content/drills.ts` (parsing `cases.toml`), `lib/drills/cases.ts`
  (table, items, keys), `lib/practice/cases.ts` (judging, diagnosis),
  `lib/practice/drill.ts`, the two components above, the Progress tab's block.
- `helpers/parity/cases.json`: forms, cases from triggers, judgements and
  diagnoses, and keys; run by `content`, `practice::cases` and
  `mobile/__tests__/cases.test.ts`. `stats.json` gets cases for the tab.
- Docs: ARCHITECTURE.md (the drill, the file, the id), stats.md (the tab), and
  item 4 of drill-ideas.md, *Prepositions and case*, removed, since this drill
  covers it.

## Decided with the owner

1. **The hint** shows the case and the gender ("Dativ · masculine"), not just
   the trigger. It's a strong hint, so Progress leaves hinted answers out of
   the weak spots.
2. **Right form, wrong cell** counts as wrong for the score and the box, with
   its own amber verdict. Otherwise a learner could always pick the first *die*
   for a feminine noun without deciding between Nominativ and Akkusativ.
3. **Keyboard:** a case key, then a gender key, with the arrows and Space as a
   second way. Numbers were the alternative: easy to hit, but they say
   nothing about the grammar.
4. **The full grid from v1:** every cell with a form can be picked, though
   v1's answers are never Genitiv or plural, so the grid never changes shape.
