import { course, itemCount, type ExerciseGroup, type ExerciseKind, type Item } from '@/lib/course';
import { gapCount, isComplete, isCorrect, Run, type Matching } from '@/lib/practice/lesson';

function group(kind: ExerciseKind, items: Item[]): ExerciseGroup {
  return { kind, instructions: '', text: null, items };
}

function typed(prompt: string, accepted: string[]): Item {
  return { type: 'typed', prompt, hint: null, accepted };
}

function pair(left: string, right: string): Item {
  return { type: 'pair', left, right };
}

function run(groups: ExerciseGroup[]): Run {
  return new Run(
    true,
    groups.map((group) => [group, group.items]),
  );
}

/** The prompts (or left sides) of a run's items, group by group. */
function prompts(run: Run): string[][] {
  return run.groups.map((group) =>
    group.items.map(({ item }) => (item.type === 'pair' ? item.left : item.prompt)),
  );
}

function board(run: Run, g = 0): Matching {
  return run.groups[g]!.matching!;
}

test('counts gaps', () => {
  expect(gapCount(typed('Ich ___ aus Rom und ___ Italiener.', []))).toBe(2);
  expect(gapCount(typed('Du ___ Deutsch.', []))).toBe(1);
  expect(gapCount(typed('Translate: I am here.', []))).toBe(0);
  expect(gapCount(pair('das Brot', 'bread'))).toBe(0);
});

test('typed answers get one attempt', () => {
  const r = run([group('luecke', [typed('Du ___ Deutsch.', ['sprichst'])])]);
  const item = () => r.groups[0]!.items[0]!;

  expect(r.checkTyped(0, 0, '   ')).toBe(false); // a blank answer isn't checked
  expect(item().answer).toEqual({ type: 'open' });

  expect(r.checkTyped(0, 0, 'sprechst')).toBe(true);
  expect(isCorrect(item())).toBe(false);
  expect(r.checkTyped(0, 0, 'sprichst')).toBe(false); // a checked answer can't be retried
  expect(isCorrect(item())).toBe(false);

  r.overrideCorrect(0, 0);
  expect(isCorrect(item())).toBe(true);
  expect(r.correct()).toBe(1);
});

test('translations must match exactly', () => {
  const r = run([
    group(
      'uebersetze',
      Array(2).fill(typed('I would like a coffee.', ['Ich möchte einen Kaffee.'])),
    ),
  ]);
  r.checkTyped(0, 0, 'ich moechte einen kaffee');
  r.checkTyped(0, 1, 'Ich möchte einen Kafee');
  expect(r.groups[0]!.items[0]!.answer).toEqual({
    type: 'typed',
    verdict: 'correct',
    overridden: false,
  });
  expect(r.groups[0]!.items[1]!.answer).toEqual({
    type: 'typed',
    verdict: 'wrong',
    overridden: false,
  });
});

test("an iPhone's curly apostrophe matches a straight one", () => {
  const r = run([group('luecke', [typed('Wie ___?', ["geht's"])])]);
  r.checkTyped(0, 0, 'geht’s');
  expect(isCorrect(r.groups[0]!.items[0]!)).toBe(true);
});

test('picks', () => {
  const r = run([
    group('lesen', [
      { type: 'choice', prompt: 'Was trinkt Lena?', options: ['Tee', 'Kaffee'], correct: 0 },
      { type: 'trueFalse', prompt: 'Lena trinkt Kaffee.', answer: false },
      { type: 'trueFalse', prompt: 'Lena trinkt Tee.', answer: true },
    ]),
  ]);
  const items = r.groups[0]!.items;

  r.pick(0, 0, 1);
  r.pick(0, 0, 0);
  expect(items[0]!.answer).toEqual({ type: 'picked', option: 1 }); // the first pick counts
  expect(isCorrect(items[0]!)).toBe(false);

  // `0` is "richtig", `1` is "falsch".
  r.pick(0, 1, 1);
  r.pick(0, 2, 0);
  expect(isCorrect(items[1]!)).toBe(true);
  expect(isCorrect(items[2]!)).toBe(true);
  expect(isComplete(r.groups[0]!)).toBe(true);
  expect([r.correct(), r.total()]).toEqual([2, 3]);
});

test('matching', () => {
  const r = run([group('zuordnen', [pair('das Brot', 'bread'), pair('der Tee', 'tea')])]);
  const state = () => [board(r).selected, board(r).wrong];

  r.selectRight(0, 1);
  expect(state()).toEqual([null, null]); // a right side does nothing without a left one

  r.selectLeft(0, 0);
  r.selectLeft(0, 0);
  expect(state()).toEqual([null, null]); // tapping the selected left side again deselects it

  r.selectLeft(0, 0);
  r.selectRight(0, 1);
  expect(state()).toEqual([null, [0, 1]]);
  expect(r.groups[0]!.items[0]!.answer).toEqual({ type: 'open' });

  r.selectLeft(0, 0);
  expect(state()).toEqual([0, null]); // the next tap clears the wrong guess
  r.selectRight(0, 0);
  expect(r.groups[0]!.items[0]!.answer).toEqual({ type: 'matched', missed: true });
  // A pair matched after a wrong guess counts as missed.
  expect(isCorrect(r.groups[0]!.items[0]!)).toBe(false);

  r.selectLeft(0, 1);
  r.selectRight(0, 1);
  expect(r.groups[0]!.items[1]!.answer).toEqual({ type: 'matched', missed: false });
  expect(isComplete(r.groups[0]!)).toBe(true);
  expect(r.correct()).toBe(1);
});

test('pairs with the same right side are interchangeable', () => {
  const r = run([group('zuordnen', [pair('der Junge', 'boy'), pair('der Knabe', 'boy')])]);
  board(r).rightOrder = [0, 1];

  // "der Junge" matched with the second "boy": correct, and the two swap places so the button
  // that was tapped is the one that shows as matched.
  r.selectLeft(0, 0);
  r.selectRight(0, 1);
  expect(r.groups[0]!.items[0]!.answer).toEqual({ type: 'matched', missed: false });
  expect(board(r).rightOrder).toEqual([1, 0]);
});

test('practice round of missed items', () => {
  const r = run([
    group('luecke', [typed('eins', ['eins']), typed('zwei', ['zwei'])]),
    group('zuordnen', [pair('das Brot', 'bread'), pair('der Tee', 'tea')]),
    group('konjugiere', [typed('ich', ['bin'])]),
  ]);
  r.checkTyped(0, 0, 'eins');
  r.checkTyped(0, 1, 'drei');
  r.selectLeft(1, 0);
  r.selectRight(1, 1);
  r.selectLeft(1, 0);
  r.selectRight(1, 0);
  r.selectLeft(1, 1);
  r.selectRight(1, 1);
  r.checkTyped(2, 0, 'bin');

  const missed = r.missed();
  expect(missed.scored).toBe(false);
  // Only the wrong typed item comes back; the matching board comes back whole; a group without
  // misses is left out.
  expect(prompts(missed)).toEqual([['zwei'], ['das Brot', 'der Tee']]);
  expect(missed.groups.flatMap((g) => g.items).every((item) => item.answer.type === 'open')).toBe(
    true,
  );
  expect(missed.groups[1]!.matching).not.toBeNull();

  missed.checkTyped(0, 0, 'zwei');
  missed.current = 1;
  expect(missed.isLastGroup()).toBe(true);
  for (const i of [0, 1]) {
    missed.selectLeft(1, i);
    missed.selectRight(1, i);
  }
  expect(missed.missed().groups).toEqual([]);
});

test('a full run covers every item', () => {
  for (const lesson of course.lessons) {
    const r = Run.full(lesson);
    expect(r.scored).toBe(true);
    expect(r.total()).toBe(itemCount(lesson));
    expect(r.correct()).toBe(0);
    for (const g of r.groups) {
      expect(g.matching !== null).toBe(g.group.kind === 'zuordnen');
    }
  }
});

test('the matching board shows every right side once', () => {
  const r = run([
    group(
      'zuordnen',
      ['a', 'b', 'c', 'd'].map((x) => pair(x, x.toUpperCase())),
    ),
  ]);
  expect([...board(r).rightOrder].sort()).toEqual([0, 1, 2, 3]);
});
