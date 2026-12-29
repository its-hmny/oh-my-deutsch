import { useMemo } from 'react';

import { useCatalog } from '@/components/drills/use-catalog';
import type { Drill } from '@/lib/practice/drill';
import { counts as countKeys, setupKeys, type Counts, type Setup } from '@/lib/practice/setup';
import { useStoreQuery } from '@/lib/store';

/** The items `setup` picks from `drill`, none without one, and how they're doing. */
export type DrillCounts = {
  keys: string[];
  /** `undefined` until counted; counted again after each answer while the screen is in view. */
  counts: Counts | undefined;
};

export function useDrillCounts(drill: Drill, setup: Setup | null): DrillCounts {
  const items = useCatalog(drill);
  const keys = useMemo(() => (setup && items ? setupKeys(setup, items) : []), [setup, items]);
  const counts = useStoreQuery((store) => countKeys(store, drill, keys), [drill, keys]);
  return { keys, counts };
}
