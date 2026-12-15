import { useEffect, useState } from 'react';

import { drillSetup } from '@/lib/drills';
import type { Drill } from '@/lib/practice/drill';
import type { Setup } from '@/lib/practice/setup';
import { useStore } from '@/lib/store';

/**
 * The setup `drill` last started with (see {@link drillSetup}), `null` while it loads or without a
 * drill. Loaded once: later writes to the store mustn't undo the learner's changes.
 */
export function useSavedSetup(drill: Drill | null): Setup | null {
  const store = useStore();
  const [saved, setSaved] = useState<Setup | null>(null);
  useEffect(() => {
    if (!drill) return;
    let current = true;
    drillSetup(store, drill).then((setup) => current && setSaved(setup));
    return () => {
      current = false;
    };
  }, [drill, store]);
  return saved;
}
