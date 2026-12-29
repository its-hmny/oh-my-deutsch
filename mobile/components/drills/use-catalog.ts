import { catalog, drillCatalog } from '@/lib/drills';
import type { Drill } from '@/lib/practice/drill';
import type { Catalog } from '@/lib/practice/setup';
import { useStoreQuery } from '@/lib/store';

/**
 * The drill's items and filters for this learner (see {@link drillCatalog}): the lesson review's
 * depend on the lessons done, so it's `undefined` until they're read; any other drill's is there
 * straight away.
 */
export function useCatalog(drill: Drill | null): Catalog | undefined {
  const review = useStoreQuery(
    async (store) => (drill === 'lesson_review' ? drillCatalog(store, drill) : undefined),
    [drill],
  );
  if (drill === null) return undefined;
  return drill === 'lesson_review' ? review : catalog(drill);
}
