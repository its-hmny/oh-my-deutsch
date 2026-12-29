// The lesson review's screen (components/drills/review-session.tsx): one item of each way of
// answering, through the lesson checker to the feedback.

import { fireEvent, render, screen } from '@testing-library/react-native';

import { ReviewSession } from '@/components/drills/review-session';
import type { DrillSession } from '@/components/drills/use-drill-session';
import { course } from '@/lib/course';
import { lessonReviewItems, reviewGroup, type ReviewItem } from '@/lib/course/review';
import { Session } from '@/lib/practice/session';
import { Store } from '@/lib/store';
import { openTestDatabase } from '@/test/sqlite';

jest.mock(
  'react-native-safe-area-context',
  () => jest.requireActual('react-native-safe-area-context/jest/mock').default,
);

const drill: DrillSession = {
  session: null,
  round: 0,
  error: null,
  saving: false,
  restart: () => {},
  finish: async () => true,
};

const items = course.lessons.flatMap(lessonReviewItems);
const find = (test: (item: ReviewItem) => boolean) => items.find(test)!;
const entry = (item: ReviewItem) => reviewGroup(item).items[item.item!]!;

async function show(item: ReviewItem) {
  const store = await Store.open(openTestDatabase());
  const session = await Session.withUnseenOrder('lesson_review', [item.key], store, 1, () => {});
  await render(<ReviewSession session={session} drill={drill} />);
}

describe('the lesson review screen', () => {
  it('checks a typed item and shows its details', async () => {
    const item = find((item) => item.item !== null && entry(item).type === 'typed');
    const typed = entry(item);
    if (typed.type !== 'typed') throw new Error('typed');
    await show(item);
    expect(screen.getByText('Show hint')).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText('Your answer'), typed.accepted[0]!);
    await fireEvent.press(screen.getByText('Check'));
    expect(screen.getByText('Correct')).toBeTruthy();
    expect(screen.getByText('Lesson')).toBeTruthy();
    expect(screen.getByText('Next')).toBeTruthy();
  });

  it('marks a wrong pick of a choice item', async () => {
    const item = find((item) => item.item !== null && entry(item).type === 'choice');
    const choice = entry(item);
    if (choice.type !== 'choice') throw new Error('choice');
    await show(item);
    const wrong = choice.options.findIndex((_, ix) => ix !== choice.correct);
    await fireEvent.press(screen.getByText(choice.options[wrong]!));
    expect(screen.getAllByText('Wrong').length).toBeGreaterThan(0);
  });

  it('takes a whole Zuordnen board as one item', async () => {
    const item = find((item) => item.item === null);
    await show(item);
    for (const pair of reviewGroup(item).items) {
      if (pair.type !== 'pair') throw new Error('pair');
      await fireEvent.press(screen.getAllByText(pair.left)[0]!);
      await fireEvent.press(screen.getAllByText(pair.right).at(-1)!);
    }
    expect(screen.getByText('Correct')).toBeTruthy();
    expect(screen.getByText('Pairs')).toBeTruthy();
  });
});
