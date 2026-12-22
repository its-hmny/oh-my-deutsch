import { fireEvent, render, screen } from '@testing-library/react-native';

import ProgressScreen from '@/app/(tabs)/progress';
import { Store, StoreProvider } from '@/lib/store';
import { openTestDatabase, type TestDatabase } from '@/test/sqlite';

jest.mock(
  'react-native-safe-area-context',
  () => jest.requireActual('react-native-safe-area-context/jest/mock').default,
);

// The store's provider takes its database from expo-sqlite's, which can't run in Jest: hand it a
// migrated in-memory one instead.
let mockDb: TestDatabase;
jest.mock('expo-sqlite', () => ({
  useSQLiteContext: () => mockDb,
}));
// The screen is always focused here: it reads the store once, as on its first visit.
jest.mock('expo-router', () => ({
  useNavigation: () => ({ isFocused: () => true, addListener: () => () => {} }),
  useFocusEffect: (effect: () => void) => jest.requireActual('react').useEffect(effect, [effect]),
}));

let store: Store;
beforeEach(async () => {
  mockDb = openTestDatabase();
  store = await Store.open(mockDb);
});

const renderScreen = () =>
  render(
    <StoreProvider>
      <ProgressScreen />
    </StoreProvider>,
  );

const openTab = (name: string) => fireEvent.press(screen.getByRole('tab', { name }));

describe('Progress for a new user', () => {
  it('says how to fill each tab', async () => {
    await renderScreen();
    expect(await screen.findByText('No answers yet.')).toBeTruthy();
    expect(
      screen.getByText('Practise a drill or a lesson to see your progress here.'),
    ).toBeTruthy();
    expect(screen.getByText('0 days')).toBeTruthy();

    for (const drill of ['Articles', 'Prefix verbs', 'Irregular verbs', 'Vocab EN → DE']) {
      await openTab(drill);
      expect(
        await screen.findByText('Practise this drill to see your progress here.'),
      ).toBeTruthy();
    }

    await openTab('Lessons');
    expect(await screen.findByText('No lessons run yet.')).toBeTruthy();
    expect(screen.getByText(/^0 of \d+ lessons done$/)).toBeTruthy();
  });
});

describe('Progress with answers', () => {
  beforeEach(async () => {
    await store.record('articles', 'Zeitung', false, 'der');
    await store.record('articles', 'Zeitung', false, 'das');
    await store.record('articles', 'Tisch', true, 'der');
    await store.record('irregular_verbs', 'trinken', true, 'trank | getrunken');
    await store.recordLessonRun('01-erste-schritte/01-alphabet-und-aussprache', store.now() - 60, [
      { kind: 'luecke', correct: 2, total: 5 },
    ]);
  });

  it('shows the overview', async () => {
    await renderScreen();
    expect(await screen.findByText('Activity')).toBeTruthy();
    expect(screen.getByText('1 day')).toBeTruthy();
    // Four drill answers and five lesson items, 4 of 9 right.
    expect(screen.getByText('9')).toBeTruthy();
    expect(screen.getByText('44%')).toBeTruthy();
    expect(screen.getByText(/^0 mastered · 2 seen of \d+$/)).toBeTruthy();
    // One day of answers is no trend yet.
    expect(screen.getByText('Practise on at least two days to see a trend.')).toBeTruthy();
  });

  it("shows a drill's breakdowns and trouble items", async () => {
    await renderScreen();
    await screen.findByText('Activity');
    await openTab('Articles');
    expect(await screen.findByText('Article mix-ups')).toBeTruthy();
    expect(screen.getByText('Zeitung')).toBeTruthy();
    expect(screen.getByText('2 wrong')).toBeTruthy();
    expect(screen.getByText('Your last wrong answer: das')).toBeTruthy();
    expect(screen.getByText('die nouns')).toBeTruthy();

    await openTab('Irregular verbs');
    expect(await screen.findByText('Which part goes wrong')).toBeTruthy();
    expect(screen.getByText('No mistakes in this period.')).toBeTruthy();
  });

  it('shows the lessons, and follows the range', async () => {
    await renderScreen();
    await screen.findByText('Activity');
    await openTab('Lessons');
    expect(await screen.findByText('Lessons to revisit')).toBeTruthy();
    expect(
      screen.getAllByText('Das Alphabet & Aussprache – Alphabet and pronunciation'),
    ).toHaveLength(2);
    expect(screen.getByText('Unit 01 · Erste Schritte (first steps)')).toBeTruthy();

    await fireEvent.press(screen.getByRole('radio', { name: '7 days' }));
    expect(screen.getByRole('radio', { name: '7 days', checked: true })).toBeTruthy();
    expect(await screen.findByText('Lessons to revisit')).toBeTruthy();
  });
});

describe('chart axis labels', () => {
  it('spread evenly, first and last included, and stay inside the chart', () => {
    const { labelAnchor, labelIndices } = jest.requireActual('@/components/charts/chart');
    expect(labelIndices(30, 4)).toEqual([0, 10, 19, 29]);
    expect(labelIndices(1, 4)).toEqual([0]);
    expect(labelIndices(0, 4)).toEqual([]);
    expect([labelAnchor(0, 7), labelAnchor(3, 7), labelAnchor(6, 7)]).toEqual([
      'start',
      'middle',
      'end',
    ]);
  });
});
