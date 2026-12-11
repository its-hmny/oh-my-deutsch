// A drill's setup: which items a session draws from, and how many. A port of the desktop's
// desktop/src/practice/setup.rs. Both apps run the cases in helpers/parity/setup.json.
//
// Each drill declares its items as a `Catalog`, with a level and a value per `Facet` (e.g. a
// noun's topic). The learner's choice is a `Setup`: a maximum level, a session length and the
// selected options of each facet. The setup screen renders any catalog, so a new drill only
// declares one.
//
// Unlike the desktop's, a `Setup` here is never changed in place: `choose` returns a new one, as
// React state wants.

import { compareLevels, LEVELS, type Level } from '@/lib/drills/types';
import { MAX_BOX, type Store } from '@/lib/store';

import type { Drill } from './drill';

/** Session lengths to choose from. */
export const LENGTHS: readonly number[] = [10, 20, 40];

/** The session length until the learner picks another. */
export const DEFAULT_LENGTH = 20;

/** One filter a drill offers, e.g. the nouns' topic. */
export type Facet = {
  /** Stable id, saved in {@link Setup.choices}. */
  id: string;
  label: string;
  options: FacetOption[];
  /** Any number of options (toggle chips) rather than one of them (a choice with "All" first). */
  multiple: boolean;
};

export type FacetOption = {
  /** Stable id, saved in {@link Setup.choices}. */
  id: string;
  label: string;
};

/** A drill item as the setup sees it. */
export type CatalogItem = {
  key: string;
  level: Level;
  /** The item's option id for each facet it has a value for, as `[facet id, option id]`. */
  facets: (readonly [facet: string, option: string])[];
};

/** Everything a drill can be set up with: its items and its facets. */
export type Catalog = {
  items: CatalogItem[];
  facets: Facet[];
};

/** The learner's choice for one drill. */
export type Setup = {
  /** Items up to and including this level; `C1` is every item. */
  readonly maxLevel: Level;
  readonly length: number;
  /** Selected option ids by facet id. A facet that's missing or empty matches everything. */
  readonly choices: ReadonlyMap<string, readonly string[]>;
};

export function newSetup(maxLevel: Level): Setup {
  return { maxLevel, length: DEFAULT_LENGTH, choices: new Map() };
}

/** The selected option ids of `facet`; empty means all. */
export function selected(setup: Setup, facet: string): readonly string[] {
  return setup.choices.get(facet) ?? [];
}

/**
 * Selects `option` of `facet`, or unselects it if it's a selected option of a `multiple` facet.
 * `null` selects all.
 */
export function choose(setup: Setup, facet: Facet, option: string | null): Setup {
  const choices = new Map(setup.choices);
  if (option === null) {
    choices.delete(facet.id);
    return { ...setup, choices };
  }
  let picked = [...(choices.get(facet.id) ?? [])];
  if (!facet.multiple) {
    picked = [option];
  } else if (picked.includes(option)) {
    picked.splice(picked.indexOf(option), 1);
  } else {
    picked.push(option);
  }
  if (picked.length === 0) {
    choices.delete(facet.id);
  } else {
    choices.set(facet.id, picked);
  }
  return { ...setup, choices };
}

export function matches(setup: Setup, item: CatalogItem): boolean {
  if (compareLevels(item.level, setup.maxLevel) > 0) return false;
  for (const [facet, picked] of setup.choices) {
    if (picked.length === 0) continue;
    if (!item.facets.some(([id, value]) => id === facet && picked.includes(value))) return false;
  }
  return true;
}

/** Keys of the items in `catalog` that match, in catalog order. */
export function setupKeys(setup: Setup, catalog: Catalog): string[] {
  return catalog.items.filter((item) => matches(setup, item)).map((item) => item.key);
}

/** One line for the drill list, e.g. "Up to A2 · food, home · 20 per session". */
export function describe(setup: Setup, catalog: Catalog): string {
  const parts = [levelLabel(setup.maxLevel)];
  for (const facet of catalog.facets) {
    const picked = selected(setup, facet.id);
    const labels = facet.options
      .filter((option) => picked.includes(option.id))
      .map((option) => option.label);
    if (labels.length > 0) parts.push(labels.join(', '));
  }
  parts.push(`${setup.length} per session`);
  return parts.join(' · ');
}

/** "Up to A2": the label of a maximum level. */
export function levelLabel(level: Level): string {
  return `Up to ${level}`;
}

/**
 * Drops what `catalog` no longer offers, e.g. a removed topic, and snaps the length to one of
 * {@link LENGTHS}.
 */
function sanitize(setup: Setup, catalog: Catalog): Setup {
  const choices = new Map<string, readonly string[]>();
  for (const [facetId, picked] of setup.choices) {
    const facet = catalog.facets.find((facet) => facet.id === facetId);
    if (!facet) continue;
    let kept = picked.filter((id) => facet.options.some((option) => option.id === id));
    if (!facet.multiple) kept = kept.slice(0, 1);
    if (kept.length > 0) choices.set(facetId, kept);
  }
  const length = LENGTHS.includes(setup.length) ? setup.length : DEFAULT_LENGTH;
  return { maxLevel: setup.maxLevel, length, choices };
}

// The saved form: the JSON the desktop's serde writes and reads, so a backup moves between the
// apps. `{"max_level":"A2","length":20,"choices":{"topic":["food"]}}`, facets in code point order.

/** A setup as the desktop saves it in `drill_setups`. */
export function setupToJson(setup: Setup): string {
  const facets = [...setup.choices.keys()].sort(compareCodePoints);
  const choices = Object.fromEntries(facets.map((facet) => [facet, setup.choices.get(facet)]));
  return JSON.stringify({ max_level: setup.maxLevel, length: setup.length, choices });
}

/**
 * The setup in `json`, or `null` where the desktop's serde would fail to read it: a missing or
 * unknown level, a length that isn't a whole number from 0 to 2⁶⁴ − 1, or choices that aren't
 * lists of strings. Other fields are ignored, and `choices` may be missing.
 */
export function setupFromJson(json: string): Setup | null {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    return null;
  }
  if (!isObject(value)) return null;
  const { max_level: maxLevel, length, choices = {} } = value;
  if (typeof maxLevel !== 'string' || !LEVELS.includes(maxLevel as Level)) return null;
  // serde reads a usize from a JSON integer only; JSON.parse can't tell `20` from `20.0`, so
  // `20.0` is accepted here and refused on the desktop. Neither app writes it.
  if (typeof length !== 'number' || !Number.isSafeInteger(length) || length < 0) return null;
  if (!isObject(choices)) return null;
  const parsed = new Map<string, readonly string[]>();
  for (const [facet, picked] of Object.entries(choices)) {
    if (!Array.isArray(picked) || !picked.every((id) => typeof id === 'string')) return null;
    parsed.set(facet, picked);
  }
  return { maxLevel: maxLevel as Level, length, choices: parsed };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Orders strings by code point, as Rust orders `String`s (JavaScript's `<` uses UTF-16 units). */
export function compareCodePoints(a: string, b: string): number {
  const left = [...a];
  const right = [...b];
  for (let i = 0; i < Math.min(left.length, right.length); i++) {
    const diff = left[i]!.codePointAt(0)! - right[i]!.codePointAt(0)!;
    if (diff !== 0) return diff;
  }
  return left.length - right.length;
}

/**
 * The level of the lessons the learner has got to: the highest level among `lessons` with at
 * least one run, or A1.
 */
export async function lessonLevel(
  store: Store,
  lessons: readonly { id: string; level: Level }[],
): Promise<Level> {
  const progress = await store.lessonProgress().catch(() => new Map<string, unknown>());
  let level: Level = 'A1';
  for (const lesson of lessons) {
    if (progress.has(lesson.id) && compareLevels(lesson.level, level) > 0) level = lesson.level;
  }
  return level;
}

/**
 * The setup `drill` last started with, or the default: up to the lessons' level (`lessons` are
 * the course's), everything else open.
 */
export async function loadSetup(
  store: Store,
  drill: Drill,
  catalog: Catalog,
  lessons: readonly { id: string; level: Level }[],
): Promise<Setup> {
  const saved = await store.drillSetup(drill).catch(() => null);
  const setup = saved === null ? null : setupFromJson(saved);
  return setup ? sanitize(setup, catalog) : newSetup(await lessonLevel(store, lessons));
}

/** The setup in `json` (as {@link setupToJson} writes it), checked against `catalog`. */
export function parseSetup(json: string, catalog: Catalog): Setup | null {
  const setup = setupFromJson(json);
  return setup && sanitize(setup, catalog);
}

export function saveSetup(store: Store, drill: Drill, setup: Setup): Promise<void> {
  return store.setDrillSetup(drill, setupToJson(setup));
}

/** Progress numbers over a selection of a drill's items. */
export type Counts = {
  items: number;
  seen: number;
  mastered: number;
  due: number;
};

/** Counts `keys` that have been seen, are mastered and are due. */
export async function counts(store: Store, drill: Drill, keys: readonly string[]): Promise<Counts> {
  const states = await store.itemStates(drill);
  const now = store.now();
  const result: Counts = { items: keys.length, seen: 0, mastered: 0, due: 0 };
  for (const key of keys) {
    const state = states.get(key);
    if (!state) continue;
    result.seen += 1;
    if (state.leitnerBox === MAX_BOX) result.mastered += 1;
    if (state.dueAt <= now) result.due += 1;
  }
  return result;
}
