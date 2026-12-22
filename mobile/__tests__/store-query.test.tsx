import { act, render, screen } from '@testing-library/react-native';
import { Profiler, useEffect } from 'react';
import { Text } from 'react-native';

import { Store, StoreProvider, useStore, useStoreQuery } from '@/lib/store';
import { openTestDatabase, type TestDatabase } from '@/test/sqlite';

let mockDb: TestDatabase;
jest.mock('expo-sqlite', () => ({ useSQLiteContext: () => mockDb }));
// The screen's navigation: whether it's in view, and its `focus` listeners.
let mockFocused = true;
const mockFocusListeners = new Set<() => void>();
const mockNavigation = {
  isFocused: () => mockFocused,
  addListener: (_: 'focus', listener: () => void) => {
    mockFocusListeners.add(listener);
    return () => mockFocusListeners.delete(listener);
  },
};
jest.mock('expo-router', () => ({ useNavigation: () => mockNavigation }));

// Counts the screen's renders, through a Profiler: the component itself must stay pure.
let renders = 0;
const counted = () => {
  renders += 1;
};

let runs = 0;
let provided: Store;
function Answers() {
  const store = useStore();
  useEffect(() => {
    provided = store;
  }, [store]);
  const count = useStoreQuery(async (store) => {
    runs += 1;
    return (await store.attempts(null, null)).length;
  });
  return <Text>{count === undefined ? 'loading' : `${count} answers`}</Text>;
}

describe('useStoreQuery', () => {
  it('re-runs after a write only while its screen is in view, and catches up on return', async () => {
    mockDb = openTestDatabase();
    await Store.open(mockDb);
    runs = 0;
    mockFocused = true;
    const ui = () => (
      <StoreProvider>
        <Profiler id="answers" onRender={counted}>
          <Answers />
        </Profiler>
      </StoreProvider>
    );
    await render(ui());
    expect(await screen.findByText('0 answers')).toBeTruthy();
    // Writes go through the provider's store, as the screens' do.
    const write = (item: string) =>
      act(() => provided.record('articles', item, true, 'der').then(() => undefined));

    // Out of view, a write changes nothing on screen and runs no query.
    mockFocused = false;
    const before = runs;
    const rendered = renders;
    await write('Hund');
    expect(runs).toBe(before);
    expect(renders).toBe(rendered);
    expect(screen.getByText('0 answers')).toBeTruthy();

    // Back in view, it runs once and shows the write.
    mockFocused = true;
    await act(async () => mockFocusListeners.forEach((listener) => listener()));
    expect(await screen.findByText('1 answers')).toBeTruthy();
    expect(runs).toBe(before + 1);
  });

  it("doesn't re-render on coming back into view when nothing was written", async () => {
    mockDb = openTestDatabase();
    await Store.open(mockDb);
    mockFocused = true;
    await render(
      <StoreProvider>
        <Profiler id="answers" onRender={counted}>
          <Answers />
        </Profiler>
      </StoreProvider>,
    );
    expect(await screen.findByText('0 answers')).toBeTruthy();
    const [before, rendered] = [runs, renders];

    mockFocused = false;
    await act(async () => mockFocusListeners.forEach((listener) => listener()));
    mockFocused = true;
    await act(async () => mockFocusListeners.forEach((listener) => listener()));
    expect(runs).toBe(before);
    expect(renders).toBe(rendered);
  });
});
