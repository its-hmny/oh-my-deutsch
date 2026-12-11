import { useSQLiteContext } from 'expo-sqlite';
import {
  createContext,
  useContext,
  useEffect,
  useState,
  useSyncExternalStore,
  type DependencyList,
  type ReactNode,
} from 'react';

import { forPlatform } from '@/lib/db';

import { Store } from './store';

const StoreContext = createContext<Store | null>(null);

/**
 * Gives the screens below it one store, on the database of the `SQLiteProvider` above it, which
 * opens and migrates it (app/_layout.tsx).
 */
export function StoreProvider({ children }: { children: ReactNode }) {
  const db = useSQLiteContext();
  const [store] = useState(() => new Store(forPlatform(db)));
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
 * The result of `query`, run again after every write to the store and whenever `deps` change;
 * `undefined` until the first run finishes. A failed query throws to the nearest error boundary.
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
  const revision = useStoreRevision();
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
