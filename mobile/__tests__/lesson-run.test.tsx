import { act, renderHook, waitFor } from '@testing-library/react-native';

import { useLessonRun } from '@/components/lessons/use-lesson-run';
import { course, type Lesson } from '@/lib/course';
import { isAnswered } from '@/lib/practice/lesson';
import { Store, StoreProvider, useStore } from '@/lib/store';
import { openTestDatabase, type TestDatabase } from '@/test/sqlite';

let mockDb: TestDatabase;
jest.mock('expo-sqlite', () => ({ useSQLiteContext: () => mockDb }));
jest.mock('expo-router', () => ({
  useNavigation: () => ({ isFocused: () => true, addListener: () => () => {} }),
}));
beforeEach(async () => {
  mockDb = openTestDatabase();
  await Store.open(mockDb);
});

/** The hook on `lesson`, with the provider's store beside it. */
async function renderRun(lesson: Lesson) {
  const { result } = await renderHook(() => ({ run: useLessonRun(lesson), store: useStore() }), {
    wrapper: StoreProvider,
  });
  return result;
}

const lesson = course.lessons.find((lesson) => lesson.exercises.length > 1)!;

describe('useLessonRun', () => {
  it('steps from the body to the exercises and back, keeping the run in progress', async () => {
    const result = await renderRun(lesson);
    expect(result.current.run.step).toBe('reading');
    expect(result.current.run.run).toBeNull();
    expect(result.current.run.inProgress).toBe(false);

    await act(() => result.current.run.practise());
    const started = result.current.run.run;
    expect(result.current.run.step).toBe('exercises');
    expect(started?.scored).toBe(true);
    expect(result.current.run.inProgress).toBe(true);
    expect(result.current.run.round).toBe(1);

    await act(() => result.current.run.update((run) => (run.current = 1)));
    expect(result.current.run.run?.current).toBe(1);

    await act(() => result.current.run.read());
    expect(result.current.run.step).toBe('reading');
    expect(result.current.run.inProgress).toBe(true);

    // Back to the same run, on the same page.
    await act(() => result.current.run.practise());
    expect(result.current.run.step).toBe('exercises');
    expect(result.current.run.run).toBe(started);
    expect(result.current.run.run?.current).toBe(1);
    expect(result.current.run.round).toBe(1);
  });

  it('checks a typed answer in place', async () => {
    const typed = course.lessons.find((lesson) =>
      lesson.exercises[0]?.items.some((item) => item.type === 'typed'),
    )!;
    const result = await renderRun(typed);
    await act(() => result.current.run.practise());
    const run = result.current.run.run!;
    const i = run.groups[0]!.items.findIndex(({ item }) => item.type === 'typed');
    await act(() => result.current.run.check(0, i, 'not the answer'));
    expect(isAnswered(result.current.run.run!.groups[0]!.items[i]!)).toBe(true);
  });

  it('saves a scored run on finishing, and shows its score', async () => {
    const result = await renderRun(lesson);
    await act(() => result.current.run.practise());
    const total = result.current.run.run!.total();
    await act(() => result.current.run.finish());
    expect(result.current.run.step).toBe('summary');
    expect(result.current.run.inProgress).toBe(false);
    expect(result.current.run.scored).toEqual([0, total]);
    await waitFor(async () =>
      expect((await result.current.store.lessonProgress()).has(lesson.id)).toBe(true),
    );
    expect(result.current.run.error).toBeNull();
  });

  it('shows a failed save as an error, and clears it on the next save', async () => {
    const result = await renderRun(lesson);
    const save = jest
      .spyOn(result.current.store, 'recordLessonRun')
      .mockRejectedValueOnce(new Error('disk full'));
    await act(() => result.current.run.practise());
    await act(() => result.current.run.finish());
    await waitFor(() =>
      expect(result.current.run.error).toBe("Couldn't save the result: Error: disk full"),
    );
    expect(result.current.run.step).toBe('summary');

    await act(() => result.current.run.startOver());
    await act(() => result.current.run.finish());
    expect(result.current.run.error).toBeNull();
    expect(save).toHaveBeenCalledTimes(2);
  });

  it('starts each new run in a new round, with nothing typed', async () => {
    const result = await renderRun(lesson);
    await act(() => result.current.run.practise());
    const first = result.current.run.run;
    result.current.run.texts.set('0-0', 'typed');
    await act(() => result.current.run.finish());

    await act(() => result.current.run.startOver());
    expect(result.current.run.round).toBe(2);
    expect(result.current.run.run).not.toBe(first);
    expect(result.current.run.run?.scored).toBe(true);
    expect(result.current.run.texts.size).toBe(0);
    expect(result.current.run.step).toBe('exercises');
    expect(result.current.run.inProgress).toBe(true);
  });

  it('retries the missed items as a practice run, which isn’t saved', async () => {
    const result = await renderRun(lesson);
    await act(() => result.current.run.practise());
    await act(() => result.current.run.finish());
    const scored = result.current.run.scored;
    const save = jest.spyOn(result.current.store, 'recordLessonRun');

    await act(() => result.current.run.retryMissed());
    expect(result.current.run.round).toBe(2);
    expect(result.current.run.run?.scored).toBe(false);
    await act(() => result.current.run.finish());
    expect(result.current.run.step).toBe('summary');
    // The summary keeps the last scored run's score.
    expect(result.current.run.scored).toEqual(scored);
    expect(save).not.toHaveBeenCalled();
  });
});
