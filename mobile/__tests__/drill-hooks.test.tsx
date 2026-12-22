import { act, renderHook, waitFor } from '@testing-library/react-native';
import type { ScrollViewInstance } from 'react-native';

import { useAnswerStep } from '@/components/drills/use-answer-step';
import { useDrillCounts } from '@/components/drills/use-drill-counts';
import type { DrillSession } from '@/components/drills/use-drill-session';
import { useSavedSetup } from '@/components/drills/use-saved-setup';
import type { Drill } from '@/lib/practice/drill';
import { newSetup, saveSetup, type Setup } from '@/lib/practice/setup';
import { Store, StoreProvider, useStore } from '@/lib/store';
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
beforeEach(async () => {
  mockDb = openTestDatabase();
  await Store.open(mockDb);
  mockFocused = true;
});

/** Moves the screen into or out of view, as a tab switch does. */
const focus = (focused: boolean) =>
  act(async () => {
    mockFocused = focused;
    mockFocusListeners.forEach((listener) => listener());
  });

/** A drill session whose saves succeed while `saves` says so. */
function fakeDrill(saves = true) {
  const finish = jest.fn(async () => saves);
  const drill: DrillSession = {
    session: null,
    round: 0,
    error: null,
    saving: false,
    restart: () => {},
    finish,
  };
  return { drill, finish };
}

/** A scroll view's ref, recording where it's scrolled to. */
function fakeScroll() {
  const scrollTo = jest.fn();
  return { scroll: { current: { scrollTo } as unknown as ScrollViewInstance }, scrollTo };
}

describe('useAnswerStep', () => {
  it('tracks whether the hint was shown before answering', async () => {
    const { drill } = fakeDrill();
    const { scroll } = fakeScroll();
    const { result } = await renderHook(() => useAnswerStep<{ chosen: string }>(drill, scroll));
    expect(result.current.phase).toEqual({ type: 'answering', hintShown: false });
    expect(result.current.hint('a hint')).toMatchObject({ text: 'a hint', revealed: false });

    await act(() => result.current.hint('a hint')!.onReveal());
    expect(result.current.hint('a hint')).toMatchObject({ revealed: true });

    await act(() => result.current.answer({ chosen: 'der' }));
    expect(result.current.phase).toEqual({ type: 'feedback', chosen: 'der', hinted: true });
    // After answering, the hint is gone.
    expect(result.current.hint('a hint')).toBeNull();
  });

  it('records the outcome with the hint, then shows the next item at the top', async () => {
    const { drill, finish } = fakeDrill();
    const { scroll, scrollTo } = fakeScroll();
    const onNext = jest.fn();
    const { result } = await renderHook(() =>
      useAnswerStep<{ chosen: string }>(drill, scroll, onNext),
    );

    // Nothing to record before answering.
    await act(() => result.current.next(() => ({ correct: true, answer: '' })));
    expect(finish).not.toHaveBeenCalled();

    await act(() => result.current.answer({ chosen: 'die' }));
    // A second answer doesn't replace the first.
    await act(() => result.current.answer({ chosen: 'das' }));
    await act(() =>
      result.current.next(({ chosen }) => ({ correct: chosen === 'die', answer: chosen })),
    );
    expect(finish).toHaveBeenCalledWith({ correct: true, answer: 'die', hinted: false });
    expect(result.current.phase).toEqual({ type: 'answering', hintShown: false });
    expect(scrollTo).toHaveBeenCalledWith({ y: 0, animated: false });
    expect(onNext).toHaveBeenCalledTimes(1);
  });

  it('keeps the feedback when the answer couldn’t be saved', async () => {
    const { drill, finish } = fakeDrill(false);
    const { scroll, scrollTo } = fakeScroll();
    const onNext = jest.fn();
    const { result } = await renderHook(() =>
      useAnswerStep<{ chosen: string }>(drill, scroll, onNext),
    );
    await act(() => result.current.hint('a hint')!.onReveal());
    await act(() => result.current.answer({ chosen: 'der' }));
    // "I was right" counts it as correct.
    await act(() => result.current.next(({ chosen }) => ({ correct: true, answer: chosen })));
    expect(finish).toHaveBeenCalledWith({ correct: true, answer: 'der', hinted: true });
    expect(result.current.phase).toEqual({ type: 'feedback', chosen: 'der', hinted: true });
    expect(scrollTo).not.toHaveBeenCalled();
    expect(onNext).not.toHaveBeenCalled();
  });
});

describe('useDrillCounts', () => {
  const setup = newSetup('C1');

  async function renderCounts(drill: Drill, setup: Setup | null) {
    const { result, rerender } = await renderHook(
      () => ({ counts: useDrillCounts(drill, setup), store: useStore() }),
      { wrapper: StoreProvider },
    );
    return { result, rerender };
  }

  it('counts the items a setup picks, and none without one', async () => {
    const { result } = await renderCounts('articles', null);
    expect(result.current.counts.keys).toEqual([]);
    await waitFor(() =>
      expect(result.current.counts.counts).toEqual({ items: 0, seen: 0, mastered: 0, due: 0 }),
    );

    const picked = await renderCounts('articles', setup);
    const keys = picked.result.current.counts.keys;
    expect(keys.length).toBeGreaterThan(0);
    await waitFor(() =>
      expect(picked.result.current.counts.counts).toEqual({
        items: keys.length,
        seen: 0,
        mastered: 0,
        due: 0,
      }),
    );
  });

  it('counts again after an answer while in view, and on coming back into view', async () => {
    const { result } = await renderCounts('articles', setup);
    const [first, second] = result.current.counts.keys;
    await waitFor(() => expect(result.current.counts.counts?.seen).toBe(0));

    await act(() => result.current.store.record('articles', first!, true, 'der').then(() => {}));
    await waitFor(() => expect(result.current.counts.counts?.seen).toBe(1));

    await focus(false);
    await act(() => result.current.store.record('articles', second!, true, 'der').then(() => {}));
    expect(result.current.counts.counts?.seen).toBe(1);

    await focus(true);
    await waitFor(() => expect(result.current.counts.counts?.seen).toBe(2));
  });
});

describe('useSavedSetup', () => {
  it('loads the setup the drill last started with, once', async () => {
    const store = await Store.open(mockDb);
    const saved = { ...newSetup('A2'), length: 40 };
    await saveSetup(store, 'articles', saved);

    const { result } = await renderHook(() => useSavedSetup('articles'), {
      wrapper: StoreProvider,
    });
    await waitFor(() => expect(result.current).toEqual(saved));
  });

  it('loads nothing without a drill', async () => {
    const { result } = await renderHook(() => useSavedSetup(null), { wrapper: StoreProvider });
    await act(async () => {});
    expect(result.current).toBeNull();
  });
});
