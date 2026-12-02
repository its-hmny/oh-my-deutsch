# Drill setup

Every drill gets a setup step before a session starts. You pick the level, the
session length and the drill's own filters, so A1 learners aren't asked B1
prefix verbs and a domain can be practised on its own. Agreed with the owner
on 2026-12-02.

## Flow

Selecting a drill on the Drills list opens its **setup screen**. Enter, or the
primary button, starts a session with the settings shown. The settings are
remembered per drill, so starting with the usual settings is one click plus
Enter.

```
‹ All drills   Prefix verbs → meaning
  Level        Practise items up to and including this level. …
               [A1] [A2] [B1] [B2]
  Verbs        (•) All  ( ) Separable  ( ) Inseparable
  Length       [10] [20] [40]
  62 verbs match · 5 due                 [ Start ⏎ ]
```

- **Session summary.** Enter (New session) starts another session with the
  same settings. A second button, **Change setup**, goes back to the setup
  screen.
- **Chat links.** A drill opened from a chat correction (`open_with_item`)
  skips the setup screen. It uses the saved settings, and the pinned word goes
  first even if it falls outside them.
- **All drills** (the header's back button) returns to the list from either
  screen.

## Filters

These go on every drill:

| Filter | Values | Default |
| --- | --- | --- |
| Level | `A1`, `A2`, `B1`, `B2`, a maximum level ("Up to A2"), explained above the buttons | the highest level of the lessons you've started (A1 if none) |
| Length | 10, 20, 40 | 20 |

These are specific to one drill:

| Drill | Filter | Values | Default |
| --- | --- | --- | --- |
| Articles | Topic | the 13 topics below, any number; none means all | all |
| Prefix verbs | Verbs | All, Separable, Inseparable (one of them) | All |
| Irregular verbs | none | | |

We left out the noun gender rules (22 rules make a long picker), irregular verbs
by kind (213 of the 244 are strong) and by ablaut, and prefix verbs by prefix or
base verb. Progress already breaks these groupings down.

### Noun topics

Every noun gets exactly one `topic`, from a fixed list that follows the lesson
units' vocabulary domains. The list lives in `content::TOPICS`. A test checks
that every noun carries a topic from that list.

| Topic | Covers (units) |
| --- | --- |
| people | family, friends, people (02) |
| things | everyday objects, colours (02) |
| time | days, months, seasons, the clock, routine (03) |
| leisure | hobbies, free time, sport (03) |
| food | food, drink, meals, cooking (04) |
| home | house, rooms, furniture, chores (05) |
| body | clothes, the body, health (06) |
| work | jobs, the office, careers (07, 12) |
| travel | the city, transport, hotels, holidays (08) |
| nature | weather, nature, animals, the environment (08, 11) |
| feelings | feelings, character, relationships (09) |
| education | school, studies, media, technology (10) |
| society | money, politics, culture, science (11–13) |

The nouns are tagged by hand in `content/drills/nouns.toml`.

## Defaults and persistence

- The first time a drill is opened, Level defaults to the highest `level` among
  the lessons with at least one run (`Store::lesson_progress()`), or A1 if
  there are none. Every other filter starts at "all" and Length at 20.
- After that, the setup screen remembers the last settings each drill started
  with. Following lesson progress again is a single click on Level.
- The settings are saved in the progress database, in a new table
  `drill_setups (drill TEXT PRIMARY KEY, setup TEXT NOT NULL)`. `setup` is
  JSON, so a new filter adds no column. The table is added by migration 3. An
  unknown or stale value (e.g. a removed topic) is dropped when the settings
  are read.

## Spaced repetition

- The session queue is built from the keys that match the filter, in the usual
  order: due, then unseen (shuffled), then the weakest. Items outside the
  filter aren't queued, and their Leitner state is untouched.
- **Drill list.** Each row shows the remembered selection:
  `Up to A2 · food, home · 20 per session` and
  `84 of 280 items · 30 seen · 4 mastered · 5 due`. The seen, mastered and due
  counts are for the selection. Overall totals stay in Progress.
- **Setup screen.** It shows a live `N items match · M due` for the current
  choice.
- **Session summary.** The "Overall" line counts the selection
  (`Your selection: 84 items · 30 seen · 4 mastered · 5 due`).
- **Progress** ignores the filters and always shows the whole drill. It only
  shows information, and its "Accuracy by level" chart already splits by level.

## Few or no matches

The live count makes a narrow filter visible before starting. With 0 matches,
Start is disabled and a line explains that nothing matches. With fewer matches
than the session length, the session is simply shorter. Items are never padded
in from outside the filter.

## How a drill declares its filters

This logic lives in `practice::setup`, with no GPUI and no SQL. It defines:

- `Catalog`: a drill's items, as `CatalogItem { key, level, facets }`, plus its
  `Facet`s. A `Facet { id, label, options, multiple }` is a filter.
  `multiple: false` renders as a single choice with "All" in front;
  `multiple: true` renders as toggle chips.
- `Setup { max_level, length, choices }`. `choices` maps a facet id to the
  selected option ids, and empty means all. It provides `keys(&Catalog)`, the
  matching keys, and JSON (de)serialisation.

Each drill view module exports `fn catalog() -> Catalog`. It builds a
`Catalog` from its content and declares its facets. The view's constructor
takes the `Setup` it was started with. The generic setup screen
(`ui/drills/setup.rs`) renders any catalog, so a new drill only:

1. writes its `catalog()` (levels, plus any facets);
2. adds its arm to the `Drill` matches in `ui/drills/mod.rs`;
3. builds its session from `setup.keys(&catalog)` and `setup.length`.

The Vocabulary drill can declare `topic` (reusing `content::TOPICS`) and/or
`unit` facets, and then needs no setup UI of its own.
