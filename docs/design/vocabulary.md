# Vocabulary drill: design

Status: agreed with the owner on 2026-12-02, then adapted to the shared drill setup screen. The owner allowed this thread to
make the shared-module changes listed below on the `drill/vocabulary` branch,
in their own commit, for the coordinator to merge.

## Purpose

The learner sees a word and types its translation, to test that they really
know it, not just recognise it. The words are the ones the lessons teach, so
the drill grows with the course.

## Decisions

| Topic | Decision |
| --- | --- |
| Direction | **Both, as two drills with separate state**: *Vocabulary: English → German* and *Vocabulary: German → English*. They share one word list and one view, but each has its own drill id, Leitner boxes, stats, Progress tab and menu shortcut. Knowing a word when you see it doesn't mean you can produce it. |
| Source | **Derived from the lessons' `## Wortschatz` tables** at load time. There is no separate word file. Each word knows its lessons, units and level. |
| Articles (EN → DE) | **Optional, but checked if typed.** `Hund` and `der Hund` are right; `die Hund` is wrong. The Articles drill already tests articles. The details card always shows the article and plural. |
| Typing German | `check_form` rules: case-insensitive, `ae`/`oe`/`ue`/`ss` accepted, otherwise exact. No typo budget, because *Mantel* for *Mäntel* must be wrong. "I was right" (⌘Enter) covers a real slip. |
| Typing English | `check_meaning`, as in Prefix verbs: a leading "to" and filler words ignored, otherwise exact. "I was right" covers a slip. |
| Accepted answers | English: every meaning in the row's English cell. German: the word plus any alternatives written `(oder …)` in its cell. |
| Scope | The **shared setup screen** (`docs/design/drill-setup.md`), not a selector of the drill's own. Level and Length are built in; the drill declares two facets: **Topic** (the 13 `content::TOPICS`, any number) and **Words** (All / Nouns / Verbs / Other, one of them). |
| Hint (⌘E) | The first letter of the answer, with the article for nouns: `der H…`, `f…`, `to d…`. The note isn't in the hint: its German forms would give the answer away. |
| Progress | One tab per direction, with the standard drill blocks plus accuracy by part of speech (nouns, verbs, other). |
| Menu bar | *Vocabulary Drill (EN → DE)* on ⇧⌘4 and *Vocabulary Drill (DE → EN)* on ⇧⌘5. |

## Words from the lessons

### What counts as a word

Every row of every table under a lesson's `## Wortschatz` heading, up to the
next `##`, is a candidate. Other tables, such as examples, conjugations or
exercises, are ignored.

The header row names the columns:

- The **first column** is the German word, whatever its header says (`Wort`,
  `Verb`, `Adjektiv`, `Verb / phrase`, …).
- **`Artikel`** and **`Plural`** make the table a noun table.
- **`English`** holds the meanings.
- Other columns, such as `Gegenteil`, are shown in the details card under their
  header.

### The German cell

- **The answer comes first.** Alternatives go in a trailing `(oder …)`, e.g.
  `gern (oder gerne)`, `dieser (oder diese, dieses)`. (` | ` would split the
  markdown table cell.)
- **A trailing parenthesis is a note.** It isn't part of the answer, and it's
  shown in the details. `tragen (du trägst, er trägt)` drills
  `tragen`, with the note "du trägst, er trägt". `helfen (+ Dativ)` drills
  `helfen`, with the note "+ Dativ". A trailing `+ Dativ`/`+ Akkusativ`
  without parentheses is a note too.
- **Pairs split.** `hell / dunkel | bright / dark` becomes two words when both
  cells have the same number of ` / ` parts. Lesson tables can then keep their
  readable opposite pairs.
- **Rows with `…`, or ending in `?`, `.` or `!`, aren't drilled.** These are
  gapped phrases and sentences such as `von … bis` or `Was kostet …?`. Nor are
  rows with no English outside parentheses (`mal, doch | (softening words)`),
  or tables without an `English` column. The lesson still shows them.
- Anything else that isn't one answer is an error. That includes comma lists,
  like `oft, manchmal, selten, nie`, and unmatched slashes. `cargo test`
  reports the row, and it gets fixed in the lesson, usually by splitting it
  into one row per word.

### The English cell

- Meanings are separated by `,` or `;`. Each one is an accepted answer, and
  the first is the main one.
- Parentheses are context, not part of the answer. `to call (on the phone)`
  accepts "to call". `(woolly) hat, cap` accepts "hat" and "cap".
- `*` emphasis is stripped.
- **EN → DE shows the whole cell as the prompt, parentheses included**, e.g.
  "(woolly) hat, cap". This is what tells *Mütze* from *Hut*, so no extra
  disambiguation field is needed.

### Nouns

The article column is `der`/`die`/`das`. The plural column is the plural, `–`
when there is none, or `(nur Plural)`. Plural-only nouns are prompted and shown
as plurals (*die Leute*).

A test checks that every noun also in `content/drills/nouns.toml` has the same
article and, where both have one, the same plural.

### Keys, duplicates and levels

- The item key is the German answer, the first alternative without any note:
  `Hund`, `tragen`, `hell`. It's case-sensitive, so *Essen* and *essen* are
  two words.
- A word listed in several lessons is one item. It belongs to all of those
  lessons and units, and its meanings are the union of the rows' meanings,
  starting with the first lesson's. Its level is the lowest of those lessons'
  levels. A noun with two genders, such as *der/die Deutsche* or *der/die
  Azubi*, has one row per article, and both articles are accepted.
- **Part of speech**, for the Words facet and Progress: a noun if it came from
  a noun table, a verb if its main meaning starts with "to ", otherwise *other*.

### Topics

Each lesson's front matter gets an optional `topic`, one of `content::TOPICS`
(the noun topics of the drill setup). The 39 vocabulary and conversation
lessons have one, except the two numbers lessons, which fit no topic; grammar
lessons don't. An unknown topic fails at load. A word's topics are:

- the `topic` of the noun in `nouns.toml`, if the noun is listed there (tagged
  by hand, so the most precise);
- otherwise the topics of every lesson that lists it.

So a word can have several topics. It matches a Topic filter if any of them
is selected. A word without a topic only appears when no topic is selected.

### Cleanup pass

The tables were written for reading. With the B1 units they hold about 1,600
rows, giving about 1,400 words. Most rows already fit the rules above (notes in
parentheses, pairs); about 50 were edited by hand, keeping each table as
readable as it was. Examples:

- `gern(e)` became `gern (oder gerne)`;
- `oft, manchmal, selten, nie` became `oft / manchmal / selten / nie` with
  matching English parts;
- `bar / mit Karte zahlen` became `bar zahlen / mit Karte zahlen`, because
  each part of a pair must be a whole answer.

`content/lessons/README.md` documents the rules, so new lessons (B1) follow
them.

## Checking

**EN → DE:**

1. If the answer starts with `der`, `die` or `das` and the word is a noun, the
   article must match. A plural-only noun takes `die`. A wrong article makes
   the answer wrong; if the word itself was right, a line under the verdict
   says "Wrong article: it's der Hund".
2. The rest goes through `check_form` against the German answer and its
   alternatives.

This is a new function in `practice/check.rs`, `check_word(answer, articles,
accepted)`, with unit tests.

**DE → EN:** `check_meaning` against the meanings.

On *Wrong*, both directions offer **I was right** (⌘Enter), as Prefix verbs
does.

## Screen

The screen is the shared drill kit, unchanged. It has the same flow as Prefix
verbs:

1. **Setup screen** first, the shared one (Level, Topic, Words, Length).
2. **Header:** progress and score.
3. **Prompt:**
   - EN → DE: the English cell, e.g. "(woolly) hat, cap", with the level tag.
   - DE → EN: the German word, with its article for nouns ("die Mütze").
   - Below the prompt: **Show hint** (⌘E) → `die M…`.
4. **Input:** "Type the German word…" or "Type the English meaning…". Enter
   checks the answer.
5. **After answering:**
   - the verdict;
   - the details card, always shown:
     - a title line with the word, its article and a part-of-speech tag;
     - Plural (nouns);
     - Also accepted (the `(oder …)` alternatives), if any;
     - English: every lesson's English cell for the word;
     - Note, if any;
     - any extra column, e.g. Gegenteil;
     - Lesson: the lesson title(s) it comes from;
   - then **Next** (Enter) and, if the answer was wrong, **I was right**
     (⌘Enter).
6. **Summary:** the kit's summary. The review list shows `der Hund → dog`.

Keyboard: the same as the other drills. There is no auto-advance.

## Shared-module changes

The owner approved making these on this branch. They go in one commit
(content and README cleanup separately), for the coordinator to merge:

1. **`practice/mod.rs`:** `Drill::VocabularyEnDe` (`"vocabulary_en_de"`) and
   `Drill::VocabularyDeEn` (`"vocabulary_de_en"`), added to `ALL`.
2. **`practice/check.rs`:** `check_word` (the optional article), with tests.
3. **`content/vocabulary.rs` (new) and `content/mod.rs`:**
   - `Word` (key, alternatives, articles, plural, meanings, English glosses,
     note, extra columns, part of speech, level, lesson ids, topics);
   - parsing of the Wortschatz tables from the loaded lessons;
   - `Content::vocabulary`, `Content::word(key)` (indexed) and
     `Content::lesson(id)`;
   - tests for parsing, the cleanup rules and agreement with `nouns.toml`;
   - `lessons.rs`: an optional `topic` in the front matter, `Lesson::topic`.
4. **`content/lessons/**` and `content/lessons/README.md`:** the cleanup, the
   table rules and a `topic` per lesson.
5. **`ui/drills/mod.rs`:** register both drills, with their titles, icon
   (`Globe`), catalogs and `OpenDrill` arms. One view type, created with a
   direction and its `Setup`; `catalog()` gives each word its level, topics and
   part of speech.
6. **`menu.rs`:** `StartVocabularyEnDe` (⇧⌘4) and `StartVocabularyDeEn` (⇧⌘5).
7. **`stats/drill.rs`:**
   - `item_count`, `level_of` and `expected` for both drills;
   - a `Vocabulary { by_part, by_topic }` detail: accuracy by word type and by
     topic.

   **`ui/progress`:** the two tabs, which share the Lessons tab's chart color
   (`chart_2`) because their words come from the lessons. The theme has five
   chart colors, and all are in use.
8. **`examples/screenshots.rs`:** scenes for both directions (hint shown, and
   feedback after a wrong answer), plus the EN → DE Progress tab.
9. **`docs/ARCHITECTURE.md` and `README.md`:** the new drill, the word rules
   and the drill ids.

The view itself is `src/ui/drills/vocabulary.rs`.

## Not planned

- A "lessons I've done" or per-unit filter. The owner chose Topic and Words,
  on the shared setup screen.
- Typing the plural, or drilling verb forms. The Irregular verbs drill covers
  verb forms.
- Accepting a different word with the same meaning in EN → DE. The full
  English prompt narrows it down, and ⌘Enter covers the rest.
- Links from chat corrections into this drill.
