// The desktop's vocabulary tests (content/src/vocabulary_tests.rs), ported.

import type { Lesson, Unit } from '@/lib/content/lessons';
import { fromLessons } from '@/lib/content/vocabulary';
import type { Level } from '@/lib/course/types';

function lesson(id: string, level: Level, topic: string | null, body: string): Lesson {
  return { id, title: id, level, kind: 'vocabulary', topic, summary: '', body, exercises: '' };
}

const unit = (lessons: Lesson[]): Unit[] => [{ id: '01', title: 'Unit', lessons }];

test('parses tables', () => {
  const body =
    '## Explanation\n\n| Wort | English |\n|--|--|\n| nein | no |\n\n## Wortschatz\n\n' +
    '| Wort | Artikel | Plural | English |\n|------|---|---|---|\n' +
    '| Mütze | die | Mützen | (woolly) hat, cap |\n' +
    '| Leute | die | (nur Plural) | people |\n' +
    '| WG (Wohngemeinschaft) | die | WGs | shared flat |\n\n' +
    '| Verb / phrase | English | Gegenteil |\n|---|---|---|\n' +
    '| tragen (du trägst, er trägt) | to wear; to carry | |\n' +
    '| gefallen (es gefällt) + Dativ | to please | |\n' +
    '| gern (oder gerne) | *gladly* | |\n' +
    '| hell / dunkel | bright / dark | |\n' +
    '| groß | big, tall | klein |\n' +
    '| von … bis | from … to | |\n' +
    '| Was kostet das? | How much is it? | |\n\n## Beispiele\n\n| Wort | English |\n|--|--|\n| ja | yes |\n';
  const words = fromLessons(unit([lesson('01/01', 'A1', 'body', body)]), []);
  expect(words.map((word) => word.key)).toEqual([
    'Mütze',
    'Leute',
    'WG',
    'tragen',
    'gefallen',
    'gern',
    'hell',
    'dunkel',
    'groß',
  ]);

  const [muetze, leute, wg, tragen, gefallen, gern, , dunkel, gross] = words;
  expect([muetze?.articles, muetze?.plural]).toEqual([['die'], 'Mützen']);
  expect(muetze?.glosses).toEqual(['(woolly) hat, cap']);
  expect(muetze?.meanings).toEqual(['hat', 'cap']);
  expect([muetze?.part, muetze?.topics]).toEqual(['noun', ['body']]);
  expect([leute?.pluralOnly, leute?.plural]).toEqual([true, null]);
  expect(wg?.note).toBe('Wohngemeinschaft');

  expect([tragen?.part, tragen?.note]).toEqual(['verb', 'du trägst, er trägt']);
  expect(tragen?.meanings).toEqual(['to wear', 'to carry']);
  expect(gefallen?.note).toBe('es gefällt; + Dativ');
  expect([gern?.alternatives, gern?.meanings[0]]).toEqual([['gerne'], 'gladly']);
  expect([dunkel?.glosses[0], dunkel?.part]).toEqual(['dark', 'other']);
  expect(gross?.extra).toEqual([{ column: 'Gegenteil', value: 'klein' }]);
});

test('merges words across lessons', () => {
  const first = '## Wortschatz\n\n| Verb | English |\n|---|---|\n| nehmen | to take |\n';
  const second =
    '## Wortschatz\n\n| Verb | English |\n|---|---|\n| nehmen | to take; to have (food) |\n';
  const words = fromLessons(
    unit([lesson('01/01', 'A2', 'food', first), lesson('01/02', 'A1', 'travel', second)]),
    [],
  );
  expect(words).toHaveLength(1);
  expect(words[0]?.meanings).toEqual(['to take', 'to have']);
  expect(words[0]?.glosses).toEqual(['to take', 'to take; to have (food)']);
  expect(words[0]?.lessons).toEqual(['01/01', '01/02']);
  expect([words[0]?.level, words[0]?.topics]).toEqual(['A1', ['food', 'travel']]);
});

test.each([
  '| oft, manchmal | often, sometimes |',
  '| bar / mit Karte zahlen | to pay in cash |',
  '| groß | big – small |',
  '| Herr | Mr / gentleman |',
])('rejects a row that is not one word: %s', (row) => {
  const body = `## Wortschatz\n\n| Wort | English |\n|---|---|\n${row}\n`;
  expect(() => fromLessons(unit([lesson('01/01', 'A1', null, body)]), [])).toThrow();
});

test('rejects other plural-only markers', () => {
  const body =
    '## Wortschatz\n\n| Wort | Artikel | Plural | English |\n|---|---|---|---|\n| Eltern | die | (plural only) | parents |\n';
  expect(() => fromLessons(unit([lesson('01/01', 'A1', null, body)]), [])).toThrow();
});

test.each([
  ['–', '–', true],
  ['Käse', '–', false],
  ['–', '(nur Plural)', false],
])('a noun with the plurals %s and %s is fine: %s', (first, second, ok) => {
  const table = (plural: string) =>
    `## Wortschatz\n\n| Wort | Artikel | Plural | English |\n|---|---|---|---|\n| Käse | der | ${plural} | cheese |\n`;
  const read = () =>
    fromLessons(
      unit([lesson('01/01', 'A1', null, table(first)), lesson('01/02', 'A1', null, table(second))]),
      [],
    );
  if (ok) expect(read).not.toThrow();
  else expect(read).toThrow('has the plural');
});
