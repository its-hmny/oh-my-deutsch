import { useNavigation } from 'expo-router';
import { useSQLiteContext } from 'expo-sqlite';
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type DependencyList,
  type ReactNode,
} from 'react';

import { appDatabase } from '@/lib/db';

import { Store } from './store';

const StoreContext = createContext<Store | null>(null);

/**
 * Gives the screens below it one store, on the database of the `SQLiteProvider` above it, which
 * opens and migrates it (app/_layout.tsx).
 */
export function StoreProvider({ children }: { children: ReactNode }) {
  const db = useSQLiteContext();
  const [store] = useState(() => new Store(appDatabase(db)));
  return <StoreContext.Provider value={store}>{children}</StoreContext.Provider>;
}

/** The app's store. Only inside a {@link StoreProvider}. */
export function useStore(): Store {
  const store = useContext(StoreContext);
  if (!store) {
    throw new Error('useStore() needs a <StoreProvider> above it, as in app/_layout.tsx.');
  }
  return store;
}

/** The store's revision: it changes on every write, re-rendering the component. */
export function useStoreRevision(): number {
  const store = useStore();
  return useSyncExternalStore(store.subscribe, store.revision);
}

/**
 * The result of `query`, run again after writes to the store and whenever `deps` change;
 * `undefined` until the first run finishes. A failed query throws to the nearest error boundary.
 *
 * Only a screen in view re-runs on a write. One out of view (a tab behind another, a screen
 * under the drill being practised) waits until it comes back into view, then runs once if the
 * store changed meanwhile: on a phone, re-rendering every mounted screen after each answer kept
 * the JS thread busy for seconds. Coming into or going out of view doesn't re-render the screen
 * by itself, either: switching tabs re-rendered the tab left behind, a whole list of lessons.
 *
 * ```tsx
 * const progress = useStoreQuery((store) => store.lessonProgress());
 * ```
 */
export function useStoreQuery<T>(
  query: (store: Store) => Promise<T>,
  deps: DependencyList = [],
): T | undefined {
  const store = useStore();
  const navigation = useNavigation();
  // The revision the screen last saw in view: out of view, it stays put. Coming back into view
  // reads the store's again, which picks up the writes made meanwhile.
  const seen = useRef(store.revision());
  const subscribe = useCallback(
    (changed: () => void) => {
      const stopWrites = store.subscribe(() => navigation.isFocused() && changed());
      const stopFocus = navigation.addListener('focus', changed);
      return () => {
        stopWrites();
        stopFocus();
      };
    },
    [store, navigation],
  );
  const revision = useSyncExternalStore(subscribe, () => {
    if (navigation.isFocused()) seen.current = store.revision();
    return seen.current;
  });

  const [result, setResult] = useState<{ value: T } | undefined>(undefined);
  useEffect(() => {
    let current = true;
    query(store).then(
      (value) => current && setResult({ value }),
      (error: unknown) =>
        current &&
        setResult(() => {
          throw error;
        }),
    );
    // A slower, older run mustn't overwrite a newer one.
    return () => {
      current = false;
    };
    // `query` is usually an inline function: `deps` stands for what it reads.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [store, revision, ...deps]);
  return result?.value;
}
