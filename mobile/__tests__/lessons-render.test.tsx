import { fireEvent, render, screen, waitFor } from '@testing-library/react-native';
import { SQLiteProvider } from 'expo-sqlite';

import { Blocks, columnWidths, plainText } from '@/components/lessons/blocks';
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
  useIsFocused: () => true,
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

  it('fits tables to a phone when their columns can wrap, and scrolls the others', () => {
    const tables = lessons
      .flatMap((lesson) => lesson.body)
      .filter((block): block is Extract<Block, { type: 'table' }> => block.type === 'table');
    const width = (table: (typeof tables)[number]) =>
      columnWidths(table.header, table.rows, 358).reduce((sum, column) => sum + column, 0);
    const scrolling = tables.filter((table) => width(table) > 358 + 0.5);
    // Two columns (German and English examples) always fit; wider ones scroll if they must.
    expect(scrolling.every((table) => table.header.length >= 3)).toBe(true);
    expect(scrolling.some((table) => table.header.length === 10)).toBe(true);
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
