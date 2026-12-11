import { act, render, screen } from '@testing-library/react-native';
import { useEffect } from 'react';
import { Text } from 'react-native';

import { Store, StoreProvider, useStore, useStoreQuery } from '@/lib/store';
import { openTestDatabase, type TestDatabase } from '@/test/sqlite';

let mockDb: TestDatabase;
jest.mock('expo-sqlite', () => ({ useSQLiteContext: () => mockDb }));
let mockFocused = true;
jest.mock('expo-router', () => ({ useIsFocused: () => mockFocused }));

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
        <Answers />
      </StoreProvider>
    );
    const { rerender } = await render(ui());
    expect(await screen.findByText('0 answers')).toBeTruthy();
    // Writes go through the provider's store, as the screens' do.
    const write = (item: string) =>
      act(() => provided.record('articles', item, true, 'der').then(() => undefined));

    // Out of view, a write changes nothing on screen and runs no query.
    mockFocused = false;
    await rerender(ui());
    const before = runs;
    await write('Hund');
    expect(runs).toBe(before);
    expect(screen.getByText('0 answers')).toBeTruthy();

    // Back in view, it runs once and shows the write.
    mockFocused = true;
    await rerender(ui());
    expect(await screen.findByText('1 answers')).toBeTruthy();
  });
});
