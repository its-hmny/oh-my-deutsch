import {
  caseSentences,
  irregularVerbs,
  nouns,
  prefixVerbs,
  TOPICS,
  vocabulary,
} from '@/lib/content';

import type { DrillContent } from './types';

/**
 * The drills' content, from content/drills/ and the lessons' Wortschatz tables: the one place that
 * reads it. Each list is read when first used, so opening the app doesn't parse the drills.
 */
export const drillContent: DrillContent = {
  get nouns() {
    return nouns();
  },
  get prefixVerbs() {
    return prefixVerbs();
  },
  get irregularVerbs() {
    return irregularVerbs();
  },
  get vocabulary() {
    return vocabulary();
  },
  get caseSentences() {
    return caseSentences();
  },
  topics: [...TOPICS],
};
