# Lesson review (Wiederholung): design

Status: agreed with the owner on 2026-12-29.

## Purpose

New lessons don't come every day, and after a few days off it's hard to start
again. The review drill is a short refresher of what the learner has already
studied: single exercise items from the lessons they've done, mixed across
lessons and exercise types, so they have to recall the rule rather than the
lesson's order of answers. After a break, opening a new lesson offers a short
review first.

## Decisions

| Topic | Decision |
| --- | --- |
| Pool | The exercise items of **every lesson with a scored run** (`lesson_runs`). About 2,300 items in all: 2,613 lines in 114 lessons, with each `Zuordnen` group counted once. |
| Unit of practice | **One item.** A whole `Zuordnen` group is one item, since matching needs the other pairs. |
| Order | Mixed: items are drawn across lessons and types and the session is shuffled, never a lesson's items in their written order. |
| Spaced repetition | The shared Leitner store, as a new drill id **`lesson_review`**, with one key per item in `srs` and `attempts`. No schema change. |
| First sessions | Items without Leitner state are drawn at random, weighted towards lessons done longest ago and towards the exercise types with the lowest scores in `lesson_run_groups`. |
| Checking | The lessons' checker (`practice::lesson::Run`, `practice::check::check_sentence`), so an answer is right in review exactly when it would be right in the lesson. "I was right" for typed answers, as in the lessons. |
| Setup | The shared setup screen: Level, **Unit**, **Exercise type** and Length. |
| Warm-up | After **3 or more days** with no practice, opening a lesson that has no run yet offers a 10-item review first. It can be skipped and never blocks the lesson. No streaks. |
| Progress | A **Lesson review** tab like the other drills', with accuracy by exercise type and by unit. The Overview counts it with the other drills. |
| Name | "Lesson review (Wiederholung)" in Drills, "Lesson review" in Progress, *Lesson Review* (⇧⌘6) in the menu. |

## Items and keys

The items are built from the parsed lessons by `content::review`, and the
phone's port `mobile/lib/course/review.ts`:

```rust
pub struct ReviewItem {
    pub key: String,        // the Leitner key
    pub lesson: usize,      // position of the lesson in course order
    pub unit: usize,        // position of the unit
    pub group: usize,       // the exercise group within the lesson
    pub item: Option<usize>,// the item within the group; None for a whole Zuordnen group
}
```

`Content::review` holds them in course order, and `Content::review_item(key)`
looks one up. The kind, level, instructions and text come from the lesson and
group the item points to.

**The key** is the lesson id and the item's text, joined by `#`:

| Item | Key |
| --- | --- |
| typed | `04-essen/02-verben#Ich ___ gern Brot. → esse` |
| several answers | `…#I'd like a coffee. → Ich möchte einen Kaffee. \| Einen Kaffee, bitte.` |
| choice | `…#___ Apfel → **der** / die / das` |
| richtig/falsch | `…#Lena trinkt Tee. → richtig` |
| Konjugiere | `…#essen (Präsens): du → isst` |
| Zuordnen group | `…#das Brot = bread · die Milch = milk · der Käse = cheese` |

The text is rebuilt from the parsed item, not copied from the file, so both
apps build the same key from the same tree: the prompt, ` → `, then the answers
joined by ` | `, or the options joined by ` / ` with the right one in `**`. A
typed item's `(hint)` is left out, because the phone keeps hints only as parsed
Markdown; the prompt and answers already tell items apart. A `Konjugiere` item starts with its heading (verb
and tense), since `du → isst` alone repeats across verbs. A `Zuordnen` group
lists its pairs as `left = right`, joined by ` · `.

So editing an item's prompt or answers makes it a new item with no history,
and the old key is simply never queued again. That's accepted: the edit is
usually a fix, and the learner should see the fixed item fresh. Moving a lesson
file changes its id and resets its items, as it already resets the lesson's
runs. A test checks that no two items share a key. They're unique today
without any disambiguation.

## What each item shows

Every item shows its exercise type as a tag and its group's instructions, as
the lesson does, then:

| Type | Shows | Answer |
| --- | --- | --- |
| Lücke | the sentence with its `(hint)` | typed; several gaps are typed separated by commas |
| Auswahl | the prompt | one of the options (keys `1`–`4`) |
| Übersetze | the English sentence | typed |
| Ordne | the words to order | typed |
| Umformen | the sentence and its `(instruction)` | typed |
| Konjugiere | "Conjugate sein (Präsens)", then the person | typed |
| Zuordnen | the whole board of the group | match every pair; right if no wrong guess |
| Lesen | the reading text above the question | richtig/falsch, a choice, or typed |

The Lesen text is the group's whole text, shown in the same muted box as in the
lesson. Several questions on one text are separate items, so the learner may
read the text again later in the session: that's fine, the questions test
different details.

**Hint (⌘E), before answering:** the lesson the item comes from ("From
*Perfekt mit haben*"), which is often the real clue once items are mixed. For a
typed item it adds the first word of the answer (`Ich …`), or for a
single-word answer its first letter (`b…`); for several gaps, each gap's first
letter.

**Details, after every answer:**

- the right answer, and any other accepted answers;
- for a choice, the right option; for Zuordnen, the pairs;
- the lesson it comes from: title, unit and level.

Then **Next** (Enter), and **I was right** (⌘Enter) after a wrong typed answer.
There is no auto-advance.

## Selection and weighting

A session's pool is the setup's matching items from lessons with a run. The
queue is built as the shared `Session` builds it, with one change for the items
never reviewed:

1. **Due items**, most overdue first.
2. **Never-reviewed items**, in a weighted random order instead of a plain
   shuffle (see below).
3. The rest, weakest first.

The queue is cut to the session length and then **shuffled**, so due and new
items, lessons and types are mixed.

The weight of a never-reviewed item is

```
weight = (1 + min(days since its lesson's last run, 56) / 7)
       × (1 + 4 × miss rate of its exercise type)
```

- **Age** counts whole days since the lesson's last run: a lesson done today
  weighs 1, one done four weeks ago 5, and anything over eight weeks 9.
- **Miss rate** is `1 − (correct + 1) / (total + 2)` over every scored lesson
  run's groups of that type (`lesson_run_groups`). The `+1`/`+2` keeps a type
  with only a few answers from counting as perfect or hopeless. A type always
  answered right weighs about 1, one answered half right 3.

The order is drawn by weighted sampling without replacement (each item gets
`−ln(u) / weight` for a random `u`, and the lowest values come first), so heavy
items tend to come first without excluding the rest. Once an item has been
answered it has Leitner state and is ordered by it like any other drill item,
so the weighting only matters until the pool has been through once.

The weights and the deterministic part of the order are parity cases
(`helpers/parity/review.json`), so both apps rank items the same way.

## Warm-up after a break

**The rule.** Opening a lesson that has **no run yet** offers a review when:

- the last practice (a drill answer or a lesson run) was **3 or more local days
  ago**;
- at least one lesson has a run, so there is something to review;
- it hasn't already been offered for this break since the app started.

**Why 3 days.** One day off, or a weekend, is a normal rhythm and shouldn't
interrupt anything. From the third day the material is fading: the Leitner
boxes already bring an item back after 3 days, and starting a new lesson cold
after half a week is exactly where momentum is lost. A longer threshold would
miss the breaks that matter most, the ones that haven't yet become a habit.

**The offer** is a callout at the top of the lesson's reader, which stays fully
usable:

```
It's been 5 days. A 5-minute review first?
10 items from the lessons you've done.        [ Skip ]  [ Review first ]
```

**Review first** shows the review drill in place of the lesson, with an
open setup (every completed lesson, every level, unit and type) and **10
items**, the shortest session length (about 5 minutes at about 30 seconds an
item). The answers are ordinary `lesson_review` attempts. Its summary's main
button is **Continue to the lesson**, which returns to the lesson's reader;
"Back to the lesson" in the top bar does the same at any point. **Skip** hides
the callout. Either way it isn't offered again until the next break. It isn't
offered for a lesson that already has a run: going back to an old lesson is
review already. There are no streaks or streak counters.

The rule is a pure function in `practice::review` (`warm_up(today, last
active day) -> Option<days>`) with tests, and its parity cases in
`review.json`.

## Screen

The shared drill kit and flow:

1. **Setup screen**, the shared one: Level, **Units** (the units with a done
   lesson, any number), **Exercise types** (the eight types, any number),
   Length. With no lesson done yet, nothing matches and the line says "Finish
   a lesson's exercises first: the review draws on the lessons you've done."
2. **Header:** progress and score.
3. **The item:** the type tag and the instructions; the Lesen text if any; the
   prompt with its level tag; **Show hint** (⌘E).
4. **The answer:** an input (Enter checks), option buttons with `1`–`4`, or
   the matching board.
5. **After answering:** the verdict, the details card, Next (Enter), and I was
   right (⌘Enter) after a wrong typed answer.
6. **Summary:** the kit's summary; the review list shows each missed item's
   prompt and its answer.

## Progress

The drill gets a **Lesson review** tab with the standard blocks (seen,
mastered, due, Leitner boxes, mastery over time, accuracy by level, trouble
items) plus **accuracy by exercise type** and **by unit**. A trouble item is
shown by its prompt, with the right answer. The Overview's due count and drill
list include it, like every drill. The Lessons tab is unchanged: it reports
lesson runs, not review answers.

## The phone

The phone has the same drill: `lesson_review` in `mobile/lib/practice/drill.ts`,
the items in `mobile/lib/course/review.ts`, the weighting and warm-up rule in
`mobile/lib/practice/review.ts`, and a session screen
(`mobile/components/drills/review-session.tsx`) built from the existing drill
hooks (`useDrillSession`, `useSavedSetup`, the shared answer step) and the
lesson exercise components. Its catalog depends on the lessons done, so the
screens read it with `useCatalog`, which waits for the store. Its Progress tab
and summaries handle the id like any other drill. The lesson screen offers the
same warm-up, as a card above the lesson; taking it opens the drill's session
with the warm-up setup, and its summary leads back to the lesson. A backup
carries the progress between the apps.

## Shared-module changes

- `content`: `review.rs` (items and keys), `Content::review`,
  `Content::review_item`.
- `practice`: `Drill::LessonReview` (`lesson_review`); `review.rs` (weights,
  draw order, warm-up rule); `Session::with_unseen_order` and `shuffle`;
  `lesson::Run::review` for a one-item, unscored run.
- `ui/drills/mod.rs`: the drill's arm; `Drill::catalog` takes the store, since
  the catalog depends on the lessons done.
- `ui/lessons/`: the warm-up callout and screen.
- `stats/drill.rs`, `ui/progress/`: the new tab.
- `menu.rs`: *Lesson Review* (⇧⌘6).
