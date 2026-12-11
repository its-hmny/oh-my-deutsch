// The drills' content and per-item logic (lib/drills/), as the desktop's drill views have it.

import {
  catalog,
  checkIrregular,
  checkTyped,
  details,
  drillContent,
  drillSetup,
  irregularForms,
  irregularVerb,
  prompt,
  reviewLine,
  vouchedParts,
  word,
} from '../lib/drills';
import { DRILLS } from '../lib/practice/drill';
import { describe as describeSetup, newSetup, setupKeys } from '../lib/practice/setup';
import { Store } from '../lib/store';
import { openTestDatabase } from '../test/sqlite';

describe('the catalogs', () => {
  it('list every item once, and each one can be shown', () => {
    for (const drill of DRILLS) {
      const { items } = catalog(drill);
      const keys = items.map((item) => item.key);
      expect(new Set(keys).size).toBe(keys.length);
      for (const key of keys) {
        expect([drill, key, prompt(drill, key) !== null]).toEqual([drill, key, true]);
        expect(details(drill, key)).not.toBeNull();
        expect(reviewLine(drill, key)).not.toBeNull();
      }
    }
    expect(catalog('articles').items).toHaveLength(drillContent.nouns.length);
    expect(catalog('vocabulary_de_en')).toBe(catalog('vocabulary_de_en'));
  });

  it('give each item a known option of each facet', () => {
    for (const drill of DRILLS) {
      const { items, facets } = catalog(drill);
      for (const item of items) {
        for (const [facet, option] of item.facets) {
          const options = facets.find((f) => f.id === facet)?.options.map((o) => o.id);
          expect([item.key, options?.includes(option)]).toEqual([item.key, true]);
        }
      }
    }
  });

  it('filter as the setup screen says', () => {
    const articles = catalog('articles');
    const topic = articles.facets[0]!;
    expect(topic.options.map((o) => o.label)).toEqual(drillContent.topics.map((t) => t.label));
    const setup = { ...newSetup('A1'), choices: new Map([['topic', ['food']]]) };
    const keys = setupKeys(setup, articles);
    expect(keys.length).toBeGreaterThan(0);
    expect(keys.every((key) => drillContent.nouns.find((n) => n.word === key)?.topic === 'food'));
    expect(describeSetup(setup, articles)).toBe('Up to A1 · Food · 20 per session');

    const verbs = catalog('prefix_verbs');
    const separable = { ...newSetup('B2'), choices: new Map([['separable', ['inseparable']]]) };
    expect(describeSetup(separable, verbs)).toBe('Up to B2 · Inseparable · 20 per session');

    const vocabulary = catalog('vocabulary_en_de');
    expect(vocabulary.facets.map((f) => [f.id, f.label, f.multiple])).toEqual([
      ['topic', 'Topics', true],
      ['part', 'Words', false],
    ]);
    expect(catalog('irregular_verbs').facets).toEqual([]);
  });

  it('start from the saved setup', async () => {
    const store = await Store.open(openTestDatabase());
    expect(await drillSetup(store, 'articles')).toEqual(newSetup('A1'));
  });
});

describe('the articles drill', () => {
  it('shows the noun, its meaning as the hint, and why after answering', () => {
    expect(prompt('articles', 'Käse')).toEqual({ text: 'Käse', level: 'A1', hint: 'cheese' });
    expect(details('articles', 'Käse')).toEqual({
      title: 'der Käse',
      rows: [
        { label: 'English', value: 'cheese' },
        { label: 'Plural', value: 'no plural in common use' },
        { label: 'Rule', value: 'ends in -e but masculine' },
      ],
    });
    expect(details('articles', 'Junge')?.rows[1]).toEqual({ label: 'Plural', value: 'die Jungen' });
    expect(reviewLine('articles', 'Käse')).toEqual(['der Käse', 'cheese']);
  });
});

describe('the prefix verbs drill', () => {
  it('checks the meaning and shows the example', () => {
    expect(prompt('prefix_verbs', 'umbringen')?.hint).toBe('Er hat ihn umgebracht.');
    expect(checkTyped('prefix_verbs', 'umbringen', 'kill')?.verdict).toBe('correct');
    expect(checkTyped('prefix_verbs', 'umbringen', 'to bring')?.verdict).toBe('wrong');
    expect(details('prefix_verbs', 'umbringen')).toEqual({
      title: 'umbringen',
      tag: 'trennbar',
      aside: 'um + bringen',
      rows: [
        { label: 'Meanings', value: 'to kill, to murder' },
        {
          label: 'Example',
          value: 'Er hat ihn umgebracht.',
          italic: true,
          note: 'He killed him.',
        },
      ],
    });
    expect(reviewLine('prefix_verbs', 'umbringen')).toEqual(['umbringen', 'to kill, to murder']);
  });
});

describe('the irregular verbs drill', () => {
  const gehen = irregularVerb('gehen')!;

  it('checks both forms, and a typed auxiliary', () => {
    expect(checkIrregular(gehen, 'ging', 'gegangen')).toEqual({
      praeteritum: true,
      partizip2: true,
      parts: { praeteritum: true, partizip2: true, auxiliary: null },
    });
    expect(checkIrregular(gehen, 'ging', 'ist gegangen').parts.auxiliary).toBe(true);
    const wrongAuxiliary = checkIrregular(gehen, 'Ging ', 'hat gegangen');
    expect(wrongAuxiliary).toEqual({
      praeteritum: true,
      partizip2: false,
      parts: { praeteritum: true, partizip2: true, auxiliary: false },
    });
    expect(vouchedParts(wrongAuxiliary.parts)).toEqual({
      praeteritum: true,
      partizip2: true,
      auxiliary: true,
    });
    expect(vouchedParts({ praeteritum: false, partizip2: false, auxiliary: null }).auxiliary).toBe(
      null,
    );
    expect(checkIrregular(gehen, '', '').praeteritum).toBe(false);
  });

  it('shows every form', () => {
    expect(irregularForms(gehen)).toBe('er geht, ging, ist gegangen');
    expect(irregularForms(irregularVerb('abbrechen')!)).toBe(
      'er bricht ab, brach ab, hat/ist abgebrochen',
    );
    expect(details('irregular_verbs', 'abbrechen')?.rows.map((row) => row.label)).toEqual([
      'Forms',
      'English',
      'Note',
    ]);
    expect(reviewLine('irregular_verbs', 'gehen')).toEqual(['gehen', 'ging, ist gegangen']);
  });
});

describe('the vocabulary drills', () => {
  it('ask in either direction, with the first letter as the hint', () => {
    expect(prompt('vocabulary_en_de', 'Wasser')).toEqual({
      text: 'water',
      level: 'A1',
      hint: 'das W…',
    });
    expect(prompt('vocabulary_de_en', 'Wasser')).toEqual({
      text: 'das Wasser',
      level: 'A1',
      hint: 'w…',
    });
    expect(prompt('vocabulary_de_en', 'tragen')?.hint).toBe('to w…');
    expect(prompt('vocabulary_en_de', 'tragen')?.hint).toBe('t…');
    expect(prompt('vocabulary_en_de', 'USA')?.hint).toBe('die U… (plural)');
    expect(prompt('vocabulary_de_en', 'Deutsche')?.text).toBe('der/die Deutsche');
  });

  it('check the article only when it is typed', () => {
    expect(checkTyped('vocabulary_en_de', 'Wasser', 'wasser')).toEqual({
      verdict: 'correct',
      wrongArticle: false,
    });
    expect(checkTyped('vocabulary_en_de', 'Wasser', 'der Wasser')).toEqual({
      verdict: 'wrong',
      wrongArticle: true,
    });
    expect(checkTyped('vocabulary_de_en', 'tragen', 'carry')?.verdict).toBe('correct');
    expect(checkTyped('articles', 'Käse', 'der')).toBeNull();
  });

  it('show what there is to know about the word', () => {
    expect(details('vocabulary_en_de', 'tragen')).toEqual({
      title: 'tragen',
      tag: 'verb',
      rows: [
        { label: 'English', value: 'to wear; to carry' },
        { label: 'Note', value: 'du trägst, er trägt' },
        { label: 'Lesson', value: 'Kleidung – Clothes', muted: true },
      ],
    });
    const wasser = details('vocabulary_de_en', 'Wasser')!;
    expect([wasser.title, wasser.tag, wasser.rows[0]]).toEqual([
      'das Wasser',
      'noun',
      { label: 'Plural', value: 'no plural' },
    ]);
    expect(wasser.rows.at(-1)?.label).toBe('Lessons');
    expect(details('vocabulary_en_de', 'USA')?.rows[0]?.value).toBe('plural only');
    expect(reviewLine('vocabulary_en_de', 'tragen')).toEqual(['to wear; to carry', 'tragen']);
    expect(reviewLine('vocabulary_de_en', 'tragen')).toEqual(['tragen', 'to wear, to carry']);
    expect(word('nicht ein Wort')).toBeUndefined();
  });
});
