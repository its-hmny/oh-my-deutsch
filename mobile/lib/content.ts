import data from '@content/bundle.json';
import type { Bundle } from '@content/types';

/**
 * Every lesson, drill and chat entry, compiled from content/ by helpers/content-export and
 * shipped inside the app, so it works offline. Its JSON isn't typed precisely; types.ts is.
 */
export const bundle = data as unknown as Bundle;
