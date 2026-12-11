// The desktop's setup tests (desktop/src/practice/setup_tests.rs), ported, and the parity cases
// both apps run.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { drillContent } from '../lib/drills/bundle';
import type { Level } from '../lib/drills/types';
import {
  choose,
  counts,
  DEFAULT_LENGTH,
  describe as describeSetup,
  lessonLevel,
  loadSetup,
  newSetup,
  saveSetup,
  selected,
  setupKeys,
  type Catalog,
  type Facet,
  type Setup,
} from '../lib/practice/setup';
import { Store } from '../lib/store';
import { openTestDatabase } from '../test/sqlite';

/** A setup as the desktop saves it. */
type SavedSetup = { max_level: Level; length: number; choices: Record<string, string[]> };

/** The cases the desktop's setup_tests.rs runs too. */
type Cases = {
  catalog: Catalog;
  keys: { name?: string; setup: SavedSetup; keys: string[]; describe: string }[];
  choose: {
    name: string;
    steps: { facet: string; option: string | null; choices: Record<string, string[]> }[];
  }[];
  load: { name?: string; saved: string | null; setup: SavedSetup }[];
  save: { name?: string; setup: SavedSetup; json: string }[];
  counts: {
    name: string;
    answers: { item: string; correct: boolean; at: number }[];
    now: number;
    keys: string[];
    counts: { items: number; seen: number; mastered: number; due: number };
  }[];
};

const cases = JSON.parse(
  readFileSync(join(__dirname, '../../helpers/parity/setup.json'), 'utf8'),
) as Cases;

const setupOf = ({ max_level, length, choices }: SavedSetup): Setup => ({
  maxLevel: max_level,
  length,
  choices: new Map(Object.entries(choices)),
});

const named = <T extends { name?: string }>(list: T[]) =>
  list.map((c) => [c.name ?? JSON.stringify(c), c] as const);

const openStore = () => Store.open(openTestDatabase());

describe('parity: keys and describe', () => {
  it.each(named(cases.keys))('%s', (_, c) => {
    const setup = setupOf(c.setup);
    expect(setupKeys(setup, cases.catalog)).toEqual(c.keys);
    expect(describeSetup(setup, cases.catalog)).toBe(c.describe);
  });
});

describe('parity: choose', () => {
  it.each(named(cases.choose))('%s', (_, c) => {
    let setup = newSetup('B2');
    for (const step of c.steps) {
      const facet = cases.catalog.facets.find((facet) => facet.id === step.facet)!;
      setup = choose(setup, facet, step.option);
      expect({ step: step.option, choices: setup.choices }).toEqual({
        step: step.option,
        choices: new Map(Object.entries(step.choices)),
      });
    }
  });
});

describe('parity: load', () => {
  it.each(named(cases.load))('%s', async (_, c) => {
    const store = await openStore();
    if (c.saved !== null) await store.setDrillSetup('articles', c.saved);
    expect(await loadSetup(store, 'articles', cases.catalog, [])).toEqual(setupOf(c.setup));
  });
});

describe('parity: save', () => {
  it.each(named(cases.save))('%s', async (_, c) => {
    const store = await openStore();
    await saveSetup(store, 'articles', setupOf(c.setup));
    expect(await store.drillSetup('articles')).toBe(c.json);
  });
});

describe('parity: counts', () => {
  it.each(named(cases.counts))('%s', async (_, c) => {
    const store = await openStore();
    for (const { item, correct, at } of c.answers) {
      await store.recordAttemptAt('articles', item, { correct, answer: '' }, at);
    }
    store.setClock(c.now);
    expect(await counts(store, 'articles', c.keys)).toEqual(c.counts);
  });
});

function catalog(): Catalog {
  const item = (key: string, level: Level, topic: string) => ({
    key,
    level,
    facets: [['topic', topic] as const],
  });
  return {
    items: [
      item('Brot', 'A1', 'food'),
      item('Tisch', 'A1', 'home'),
      item('Gericht', 'A2', 'food'),
      item('Ernte', 'B1', 'food'),
    ],
    facets: [
      {
        id: 'topic',
        label: 'Topic',
        options: [
          { id: 'food', label: 'food' },
          { id: 'home', label: 'home' },
        ],
        multiple: true,
      },
    ],
  };
}

describe('a setup', () => {
  it('filters by level and facet', () => {
    const items = catalog();
    let setup = newSetup('A2');
    expect(setupKeys(setup, items)).toEqual(['Brot', 'Tisch', 'Gericht']);

    const topic = items.facets[0]!;
    setup = choose(setup, topic, 'food');
    expect(setupKeys(setup, items)).toEqual(['Brot', 'Gericht']);
    expect(describeSetup(setup, items)).toBe('Up to A2 · food · 20 per session');
    setup = choose(setup, topic, 'home');
    expect(setupKeys(setup, items)).toHaveLength(3);
    setup = choose(choose(setup, topic, 'food'), topic, 'home');
    expect(setup.choices.size).toBe(0); // unselecting the last option selects all
    setup = choose(choose(setup, topic, 'home'), topic, null);
    expect(setup.choices.size).toBe(0);

    setup = { ...setup, maxLevel: 'B2' };
    expect(setupKeys(setup, items)).toHaveLength(4);
  });

  it('keeps one option of a single-choice facet', () => {
    const facet: Facet = {
      id: 'kind',
      label: 'Kind',
      options: [
        { id: 'a', label: 'A' },
        { id: 'b', label: 'B' },
      ],
      multiple: false,
    };
    const setup = choose(choose(newSetup('B2'), facet, 'a'), facet, 'b');
    expect(selected(setup, 'kind')).toEqual(['b']);
  });

  it('round-trips through the store, sanitised', async () => {
    const store = await openStore();
    const items = catalog();
    expect(await loadSetup(store, 'articles', items, [])).toEqual(newSetup('A1'));

    const setup = choose({ ...newSetup('B1'), length: 40 }, items.facets[0]!, 'home');
    await saveSetup(store, 'articles', setup);
    expect(await loadSetup(store, 'articles', items, [])).toEqual(setup);

    const stale = '{"max_level":"A2","length":7,"choices":{"topic":["home","gone"],"old":["x"]}}';
    await store.setDrillSetup('articles', stale);
    const loaded = await loadSetup(store, 'articles', items, []);
    expect([loaded.length, selected(loaded, 'topic')]).toEqual([DEFAULT_LENGTH, ['home']]);
    expect(loaded.choices.size).toBe(1);

    await store.setDrillSetup('articles', 'not json');
    expect(await loadSetup(store, 'articles', items, [])).toEqual(newSetup('A1'));
  });

  it('defaults to the level of the lessons', async () => {
    const store = await openStore();
    const lessons = drillContent.lessons;
    expect(await lessonLevel(store, lessons)).toBe('A1');
    const a2 = lessons.find((lesson) => lesson.level === 'A2')!;
    await store.recordLessonRun(a2.id, 0, []);
    expect(await lessonLevel(store, lessons)).toBe('A2');
    expect((await loadSetup(store, 'articles', catalog(), lessons)).maxLevel).toBe('A2');
  });

  it('counts a selection', async () => {
    const store = await openStore();
    await store.record('articles', 'Brot', false, 'der'); // due now
    await store.record('articles', 'Tisch', true, 'der'); // due tomorrow
    await store.record('articles', 'Ernte', false, 'der'); // outside the selection
    expect(await counts(store, 'articles', ['Brot', 'Tisch', 'Gericht'])).toEqual({
      items: 3,
      seen: 2,
      mastered: 0,
      due: 1,
    });
  });
});
