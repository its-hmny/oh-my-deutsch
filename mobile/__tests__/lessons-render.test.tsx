import { fireEvent, render, screen } from '@testing-library/react-native';

import { Blocks, columnWidths, plainText } from '@/components/lessons/blocks';
import { Exercises } from '@/components/lessons/exercises';
import { LessonView } from '@/components/lessons/lesson-view';
import { course, lessonById, type Block } from '@/lib/course';
import { Run } from '@/lib/practice/lesson';

jest.mock(
  'react-native-safe-area-context',
  () => jest.requireActual('react-native-safe-area-context/jest/mock').default,
);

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
    await render(<LessonView lesson={lesson} hasNext onNext={() => {}} />);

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
    await render(<LessonView lesson={lesson} hasNext={false} onNext={() => {}} />);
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
});
