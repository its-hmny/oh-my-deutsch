import { fireEvent, render, screen, waitFor } from '@testing-library/react-native';
import { SQLiteProvider } from 'expo-sqlite';
import { Dimensions } from 'react-native';

import { Blocks, plainText } from '@/components/lessons/blocks';
import { COMPACT, pieceEms, REGULAR, tableLayout } from '@/components/lessons/table';
import { Exercises } from '@/components/lessons/exercises';
import { LessonView } from '@/components/lessons/lesson-view';
import { course, lessonById, type Block } from '@/lib/course';
import { Run } from '@/lib/practice/lesson';
import { Store, StoreProvider } from '@/lib/store';
import LessonsScreen from '@/app/(tabs)/index';
import { openTestDatabase, type TestDatabase } from '@/test/sqlite';

jest.mock(
  'react-native-safe-area-context',
  () => jest.requireActual('react-native-safe-area-context/jest/mock').default,
);

// The store's provider takes its database from expo-sqlite's, which can't run in Jest: hand it a
// migrated in-memory one instead.
let mockDb: TestDatabase;
jest.mock('expo-sqlite', () => ({
  SQLiteProvider: ({ children }: { children: React.ReactNode }) => children,
  useSQLiteContext: () => mockDb,
}));
// The list links to each lesson; there's no router to follow them here.
jest.mock('expo-router', () => ({
  useNavigation: () => ({ isFocused: () => true, addListener: () => () => {} }),
  Link: ({ children }: { children: React.ReactNode }) => children,
}));
beforeEach(async () => {
  mockDb = openTestDatabase();
  await Store.open(mockDb);
});

function withStore(children: React.ReactNode) {
  return (
    <SQLiteProvider databaseName="test.db">
      <StoreProvider>{children}</StoreProvider>
    </SQLiteProvider>
  );
}

const lessons = course.lessons;

describe('the reader', () => {
  it.each(lessons.map((lesson) => [lesson.id, lesson] as const))(
    'renders %s',
    async (_, lesson) => {
      await render(<Blocks blocks={lesson.body} />);
      // Its first section heading, at least, is on screen.
      const heading = lesson.body.find((block) => block.type === 'heading');
      if (heading?.type === 'heading') {
        expect(screen.getAllByText(plainText(heading.content)).length).toBeGreaterThan(0);
      }
    },
  );

  it('draws a table that is too wide for a grid as cards', async () => {
    // Its Wortschatz has words like Krankenpflegerinnen: four columns of them don't fit a phone.
    const lesson = lessonById('07-arbeit/01-berufe')!;
    // A table starts at the window's text width, and Jest's window is a tablet's: make it a phone's.
    const window = Dimensions.get('window');
    Dimensions.set({ window: { ...window, width: 390 }, screen: { ...window, width: 390 } });
    try {
      await render(<Blocks blocks={lesson.body} />);
    } finally {
      Dimensions.set({ window, screen: window });
    }
    expect(screen.getAllByText('Artikel').length).toBeGreaterThan(10);
    expect(screen.getByText('nurse (woman)')).toBeTruthy();
  });
});

type Table = Extract<Block, { type: 'table' }>;
const tables = lessons
  .flatMap((lesson) => lesson.body)
  .filter((block): block is Table => block.type === 'table');
const table = (id: string, first: string) =>
  lessonById(id)!.body.find(
    (block): block is Table => block.type === 'table' && plainText(block.header[0] ?? []) === first,
  )!;
const kind = (t: Table, width: number) => {
  const layout = tableLayout(t.header, t.rows, width);
  if (layout.kind === 'cards') return 'cards';
  return layout.type === REGULAR ? 'grid' : 'compact';
};

describe('a lesson table', () => {
  it('is a grid as wide as the text when it fits', () => {
    for (const t of tables) {
      const layout = tableLayout(t.header, t.rows, 356);
      if (layout.kind === 'grid') {
        expect(layout.widths.reduce((sum, width) => sum + width, 0)).toBeCloseTo(356);
      }
    }
    // Two columns (German and English examples) always fit at the usual size.
    expect(tables.filter((t) => t.header.length === 2).every((t) => kind(t, 356) === 'grid')).toBe(
      true,
    );
  });

  it('shrinks its type, then turns into cards, as the screen narrows', () => {
    const order = ['grid', 'compact', 'cards'];
    for (const t of tables) {
      const kinds = [600, 396, 356, 326, 280].map((width) => order.indexOf(kind(t, width)));
      expect(kinds).toEqual([...kinds].sort((a, b) => a - b));
    }
    const wortschatz = table('07-arbeit/01-berufe', 'Wort');
    expect(kind(wortschatz, 600)).toBe('grid');
    expect(kind(wortschatz, 356)).toBe('cards');
    // The ten pronouns don't fit a phone even in small type.
    expect(kind(table('05-wohnen/04-dativ', 'Nominativ'), 396)).toBe('cards');
    // The articles do, in small type.
    expect(kind(table('05-wohnen/04-dativ', ''), 356)).toBe('compact');
  });

  it("never squeezes a grid's column below its longest word", () => {
    for (const t of tables) {
      const layout = tableLayout(t.header, t.rows, 356);
      if (layout.kind !== 'grid') continue;
      const { type, widths } = layout;
      widths.forEach((width, column) => {
        const cells = [
          { content: t.header[column] ?? [], bold: true },
          ...t.rows.map((row) => ({ content: row[column] ?? [], bold: false })),
        ];
        const word = Math.max(
          ...cells.flatMap(({ content, bold }) => pieceEms(content, bold, true)),
        );
        expect(width).toBeGreaterThanOrEqual(word * type.font + type.padding - 0.01);
      });
    }
    expect(COMPACT.font).toBeLessThan(REGULAR.font);
  });

  it('measures words as a line can break them', () => {
    // At spaces and after a hyphen inside a word, but not after a slash.
    expect(pieceEms(['E-Mail Adresse'], false, true)).toHaveLength(3);
    expect(pieceEms(['der/die/das'], false, true)).toHaveLength(1);
    expect(pieceEms(['-in'], false, true)).toHaveLength(1);
    expect(pieceEms(['eins zwei', { type: 'break' }, 'drei'], false, false)).toHaveLength(2);
    // Bold text is wider, and only the bold part counts as bold.
    const [plain] = pieceEms(['Mannes'], false, true);
    const [ending] = pieceEms(['Mann', { type: 'strong', content: ['es'] }], false, true);
    const [bold] = pieceEms(['Mannes'], true, true);
    expect(plain!).toBeLessThan(ending!);
    expect(ending!).toBeLessThan(bold!);
  });
});

describe('the exercises', () => {
  it.each(lessons.map((lesson) => [lesson.id, lesson] as const))(
    'renders every group of %s',
    async (_, lesson) => {
      const run = Run.full(lesson);
      for (let g = 0; g < run.groups.length; g++) {
        run.current = g;
        await render(
          <Exercises
            run={run}
            texts={new Map()}
            update={() => {}}
            onCheck={() => {}}
            onReading={() => {}}
            onFinish={() => {}}
          />,
        );
        expect(screen.getByText(`Übungen · ${g + 1} of ${run.groups.length}`)).toBeTruthy();
      }
    },
  );
});

describe('a lesson', () => {
  it('goes from the reader through the exercises to the summary', async () => {
    const lesson = lessonById('01-erste-schritte/03-pronomen-und-sein')!;
    await render(withStore(<LessonView lesson={lesson} hasNext onNext={() => {}} />));

    await fireEvent.press(screen.getByText('Start exercises'));
    const first = lesson.exercises[0]!;
    expect(screen.getByText(first.instructions, { exact: false })).toBeTruthy();

    // Every item of the first group, answered: typed ones with their first accepted answer.
    for (const [i, item] of first.items.entries()) {
      if (item.type === 'typed') {
        const field = screen.getByLabelText(`Answer ${i + 1}`);
        await fireEvent.changeText(field, item.accepted[0]!);
        await fireEvent(field, 'submitEditing');
      }
    }
    expect(screen.getAllByText('Correct')).toHaveLength(
      first.items.filter((item) => item.type === 'typed').length,
    );
    expect(screen.getByText('Next')).toBeTruthy();
  });

  it('shows the right answer after a miss, and takes "I was right"', async () => {
    const lesson = lessonById('01-erste-schritte/03-pronomen-und-sein')!;
    await render(withStore(<LessonView lesson={lesson} hasNext={false} onNext={() => {}} />));
    await fireEvent.press(screen.getByText('Start exercises'));

    const item = lesson.exercises[0]!.items[0]!;
    if (item.type !== 'typed') throw new Error('the first item is typed');
    const field = screen.getByLabelText('Answer 1');
    await fireEvent.changeText(field, 'falsch');
    await fireEvent.press(screen.getAllByText('Check')[0]!);
    expect(screen.getByText('Wrong')).toBeTruthy();
    expect(screen.getByText(`Answer: ${item.accepted.join(' / ')}`)).toBeTruthy();

    await fireEvent.press(screen.getByText('I was right'));
    expect(screen.getByText('Counted as correct')).toBeTruthy();
  });

  it('records a finished run, and the list shows its best score', async () => {
    const real = lessonById('01-erste-schritte/02-hallo-und-tschuess')!;
    // The lesson with only its first item, a pair of the matching board.
    const lesson = {
      ...real,
      exercises: [{ ...real.exercises[0]!, items: real.exercises[0]!.items.slice(0, 1) }],
    };
    const pair = lesson.exercises[0]!.items[0]!;
    if (pair.type !== 'pair') throw new Error('the first item is a pair');

    await render(withStore(<LessonView lesson={lesson} hasNext onNext={() => {}} />));
    await fireEvent.press(screen.getByText('Start exercises'));
    await fireEvent.press(screen.getByText(pair.left));
    await fireEvent.press(screen.getByText(pair.right));
    await fireEvent.press(screen.getByText('Finish'));
    expect(screen.getByText('Perfect!')).toBeTruthy();

    const progress = await waitFor(async () => {
      const progress = await new Store(mockDb).lessonProgress();
      expect(progress.size).toBe(1);
      return progress;
    });
    expect(progress.get(lesson.id)).toMatchObject({ runs: 1, best: [1, 1] });

    await render(withStore(<LessonsScreen />));
    expect(await screen.findByText('Best 1/1')).toBeTruthy();
    expect(screen.getByText('1 of 8 lessons done')).toBeTruthy();
  });
});
