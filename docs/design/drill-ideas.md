# Drill ideas

A backlog of drills to add after the current ones (Articles, Prefix verbs,
Irregular verbs, and Vocabulary in both directions). None is designed yet.
Every new drill declares its items and filters as a `Catalog` for the shared
setup screen (see [drill-setup.md](drill-setup.md)).
When one is picked up, it gets its own design doc next to this one and is
removed from this list.

Every new drill follows the existing UX (see `src/ui/drills/kit.rs`): a hint
on request before answering (⌘E), the full details after every answer, no
auto-advance, Enter to check and Enter again to move on.

Roughly in order of value for the effort:

## 1. Noun plurals

Shown a noun with its article (*der Tisch*), type the plural (*Tische*).
Plurals are as unpredictable as genders.

- **Content:** none needed. Every entry in `content/drills/nouns.toml` already
  has a `plural`, apart from nouns without one in common use, which are skipped.
- **Shape:** its own drill, or a mode of the Articles drill that asks for the
  article and the plural together.
- **Checking:** `check_form` (umlaut folding, exact otherwise).

## 2. Auxiliary and present-tense forms

Drill the two fields of `content/drills/irregular_verbs.toml` that are stored
but not drilled yet:
- `auxiliary`: *haben* or *sein* (or both, depending on use) for the Perfekt;
- `present_3sg`: the er/sie/es present, with its stem change (*fährt*, *liest*).

- **Content:** none needed. Verbs with `auxiliary = "both"` need their `note`
  shown in the details.
- **Shape:** a second mode of the Irregular verbs drill, or a quick drill of
  its own.

## 3. Verbs with fixed prepositions

Shown a verb (*warten*, *teilnehmen*, *sich freuen*), type the preposition and
choose the case: *auf + Akk*, *an + Dat*, *auf / über + Akk*. A classic B1
hurdle, taught in lesson 09-06 (*Verben mit Präpositionen*).

- **Content:** a new curated list, e.g. `content/drills/verb_prepositions.toml`,
  with an example sentence per entry. Some verbs take several prepositions
  with different meanings (*sich freuen auf* vs *über*); each pairing is its
  own entry.

## 4. Prepositions and case

Shown a preposition, pick the case it takes: *mit* → Dativ, *durch* →
Akkusativ, *wegen* → Genitiv, *auf* → Dativ (*wo?*) or Akkusativ (*wohin?*).
A harder level fills in the article: *mit ___ Freund* → *dem*.

- **Content:** a short list of prepositions with their case(s) and an example
  each. The harder level builds its prompts from `nouns.toml`, so articles stay
  consistent with the Articles drill.

## 5. Adjective endings

Fill in the endings: *ein___ rot___ Hose* → *eine rote*. The most error-prone
part of B1 grammar, taught in lessons 09-02 to 09-04.

- **Content:** prompts can be generated from `nouns.toml` (gender, plural)
  plus a small list of adjectives, across the three article types (definite,
  indefinite, none) and the four cases.
- **Effort:** higher than the others: generating natural prompts and checking
  the endings needs care, and the details card should explain which rule applied.

## Later, once the bigger features exist

- **Dictation:** hear a sentence and type it. Reuses the text-to-speech of the
  planned voice conversation.
- **Fixed verb-noun pairs (B2, *Nomen-Verb-Verbindungen*):** *eine Entscheidung
  treffen*, *in Frage kommen*, *zur Verfügung stehen*. Content comes with the
  B2 lessons.
