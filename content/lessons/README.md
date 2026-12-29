# Lesson format

Each lesson is one markdown file at `content/lessons/<NN-unit>/<NN-lesson>.md`,
for example `content/lessons/04-essen/01-lebensmittel.md`. A lesson covers
**one** idea and takes about 10 minutes to read: a grammar point, a
vocabulary domain, or a conversation pattern. The exercises come at the end of
the same file.

The file has three parts:

1. **Front matter** in TOML, between `+++` lines.
2. **The lesson body**, in free-form markdown, shown to the learner as-is.
3. **`## Übungen`**, the exercises, in a small structured syntax the app can check.

## Front matter

```toml
+++
title = "Lebensmittel – Food"
level = "A1"                      # A1 | A2 | B1 | B2 | C1
kind = "vocabulary"               # grammar | vocabulary | conversation
topic = "food"                    # the Wortschatz words' topic, see below
summary = "Everyday food and drinks, with their articles."
+++
```

## Body conventions

Any markdown works. These conventions keep lessons consistent. The body's `##`
sections are `## Explanation`, `## Beispiele` and `## Wortschatz`, in that order,
and nothing else (a grammar lesson with no new words may leave out Wortschatz);
a test checks.

- `## Explanation`: short, with one `###` subheading per idea. Prefer tables to prose.
- `## Beispiele`: 5–10 example sentences in a German | English table.
- `## Wortschatz` (vocabulary lessons and wherever new words appear): a table
  with the columns `Wort | Artikel | Plural | English` for nouns, or
  `Verb | English` for verbs, or `Wort | English` for anything else (add columns
  such as `Gegenteil` where useful). Write the article in its own column so the
  vocabulary can feed the article drill later. Write the plural bare, without
  its article (`Äpfel`); if it equals the singular, repeat it (`Sommer`). Countries without an article stay out of noun tables.
  For plural-only nouns, write `die`
  and `(nur Plural)` in the plural column; for nouns without a plural, write `–`.
  The Wortschatz tables feed the vocabulary drills; see [Wortschatz rows](#wortschatz-rows).
- `> **Tipp:**` blockquotes for rules of thumb and common traps.

## Wortschatz rows

The vocabulary drills (`content/src/vocabulary.rs`) read every table under
`## Wortschatz`, up to the next `##` heading, so its rows must be checkable
answers. `cargo test` lists every row that breaks these rules.

- **One word per row.** The first column is the German answer, exactly as the
  learner types it (`tragen`, `zu Mittag essen`, `sich anziehen`). No comma lists.
- **Notes** go in a trailing parenthesis, or after a trailing `+`: `tragen (du
  trägst, er trägt)`, `helfen (+ Dativ)`, `gefallen (es gefällt) + Dativ`. They
  are shown, not typed.
- **Alternatives** go in a trailing `(oder …)`: `gern (oder gerne)`,
  `dieser (oder diese, dieses)`. Any of them is accepted.
- **Pairs and short series** are written `hell / dunkel | bright / dark`, with as
  many ` / ` parts in the English cell; each part becomes its own word. Repeat
  shared words in every part (`bar zahlen / mit Karte zahlen`). A single word
  with ` / ` or ` – ` in its English cell (`big – small`) is rejected: it would be
  one meaning.
- **English meanings** are separated by `,` or `;`; each is an accepted answer, the
  first is the main one. Parentheses give context and aren't typed: `(woolly) hat,
  cap`. The whole cell is shown as the English → German prompt, so make it
  unambiguous: no two words may have the same prompt, and of two prompts without
  parentheses neither may contain all the other's meanings (`because` for *weil*,
  `because, since` for *denn*). Add context to the less common one: `cold
  (illness)`, `to save (money)`.
- **Not drilled:** rows with `…` or ending in `?`, `.` or `!` (gapped phrases and
  sentences), rows with no English outside parentheses, and tables without an
  `English` column.
- A word in several lessons is one item; a noun with two genders (*der/die
  Deutsche*) takes one row per article. Repeat the same English cell in every
  lesson; a word with two real senses (*sein*: to be, his) is listed in
  `POLYSEMOUS` in `content/src/tests.rs`. A noun has the same plural in every
  lesson, `–` included. Nouns also in `content/drills/nouns.toml` must agree with
  it on article and plural, no plural included (tests check all of this).
- **Topic.** Every lesson sets `topic` in the front matter, a grammar lesson
  from its examples' theme. It is one of the noun topics in `content::TOPICS`
  (`people`, `things`, `time`, `leisure`, `food`, `home`, `body`, `work`,
  `travel`, `nature`, `feelings`, `education`, `society`). The drill setup
  filters by it; a noun listed in
  `nouns.toml` uses its topic there instead.

## Exercises

Everything after `## Übungen` is exercises. Each `### <type>: <instructions>`
heading starts a group, and every numbered item in the group is one
question, written as `prompt → answer`.

| Type        | Item syntax                                       | Checking                                  |
|-------------|---------------------------------------------------|-------------------------------------------|
| `Lücke`     | `1. Ich ___ müde. → bin`                          | exact, case/umlaut-tolerant               |
| `Auswahl`   | `1. ___ Mädchen spielt. → der / die / **das**`    | pick one option; the **bold** one is right |
| `Übersetze` | `1. I am tired. → Ich bin müde. \| Ich bin erschöpft.` | punctuation-tolerant, otherwise exact, "I was right" override |
| `Ordne`     | `1. müde / bin / ich → Ich bin müde.`             | word order, punctuation-tolerant          |
| `Umformen`  | `1. Ich esse Brot. (Perfekt) → Ich habe Brot gegessen.` | like `Ordne`; the `(instruction)` says how to rewrite it |
| `Konjugiere`| `1. ich → bin`, one item per person               | like `Lücke`; shown as a conjugation table |
| `Zuordnen`  | `1. Hund = dog`                                   | the app shuffles the right-hand side; match every pair |
| `Lesen`     | `1. Anna wohnt in Rom. → falsch`                  | see below                                 |

- `Konjugiere`: the heading names the verb and tense, e.g. `### Konjugiere: sein (Präsens)`.
  Use the persons `ich`, `du`, `er/sie/es`, `wir`, `ihr`, `sie/Sie`, in that order.
- `Zuordnen`: 5–8 pairs per group, with every right-hand side different. Pairs
  can be German–English or German–German (e.g. opposites `groß = klein`).
- `Lesen`: the group starts with the text (a short paragraph or dialogue) as a `>`
  blockquote, followed by numbered questions or sentence starts about it. Write
  one dialogue turn per line, as `> **Tom:** …`: a line that starts with a bold
  `**Name:**` begins a new line. Other lines wrap on in their paragraph, so prose
  can be wrapped freely. The text is rendered as markdown, so blank `>` lines
  (a new paragraph) and `> - item` lists work too. An answer of `richtig` or
  `falsch` is shown as a true/false choice, an answer with a **bold** option as a
  multiple choice (`→ **Berlin** / Rom / Wien`), and anything else is a short typed
  answer checked like `Lücke`.
- Separate alternative correct answers with ` | ` (in `Lücke`, `Übersetze`, `Ordne`,
  `Umformen`, `Konjugiere` and typed `Lesen` answers).
- `Lücke` may contain several gaps: `1. Ich ___ aus Rom und ___ Italiener. → komme, bin`.
  Each alternative is a complete answer for all gaps: `→ komme, bin | wohne, bin`.
- The answer starts after the **last** `→`, so a prompt may contain arrows, but
  answers must not.
- A `(hint)` in parentheses at the end of the prompt is shown to the learner:
  `1. Du ___ Deutsch. (sprechen) → sprichst`. Hints may use inline markdown
  (`(start with *Den Kaffee*)`).
- `Auswahl` needs at least two options.
- Prompts may be in English where the learner doesn't know enough German yet.
- Reserved characters: `→` may appear only before the answer, ` | ` separates
  alternatives, ` / ` separates choice options, and `,` separates gaps in a
  multi-gap answer.
- Each lesson has 3–5 groups and 15–25 items, from easy to hard.

### Example

```markdown
## Übungen

### Auswahl: Choose the article
1. ___ Apfel → **der** / die / das
2. ___ Milch → der / **die** / das

### Lücke: Fill in the verb
1. Ich ___ gern Brot. (essen) → esse
2. Er ___ Kaffee. (trinken) → trinkt

### Übersetze: Translate into German
1. The bread is fresh. → Das Brot ist frisch.
2. I'd like a coffee, please. → Ich möchte einen Kaffee, bitte. | Einen Kaffee, bitte.

### Ordne: Put the words in order
1. Tee / trinkt / sie / morgens → Morgens trinkt sie Tee. | Sie trinkt morgens Tee.

### Konjugiere: essen (Präsens)
1. ich → esse
2. du → isst
3. er/sie/es → isst
4. wir → essen
5. ihr → esst
6. sie/Sie → essen

### Zuordnen: Match the German and English words
1. das Brot = bread
2. die Milch = milk
3. der Käse = cheese
4. das Ei = egg
5. der Saft = juice

### Umformen: Rewrite the sentence
1. Ich trinke Kaffee. (verneinen) → Ich trinke keinen Kaffee.
2. Der Apfel ist rot. (Plural) → Die Äpfel sind rot.

### Lesen: Read the text and answer
> Lena frühstückt jeden Morgen um sieben Uhr. Sie isst ein Brötchen mit
> Käse und trinkt einen Tee. Kaffee mag sie nicht.

1. Lena frühstückt um acht Uhr. → falsch
2. Lena trinkt Tee. → richtig
3. Was isst Lena? → **ein Brötchen** / ein Ei / Müsli
4. Was mag Lena nicht? → Kaffee | den Kaffee
```
