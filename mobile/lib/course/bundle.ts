import type * as Bundle from '@content/types';

import { bundle } from '@/lib/content';

import type { Course } from './types';

/**
 * The course, from the content bundle: the one place that knows its shape. Today the bundle's
 * types match the app's, so this only checks that they do (it stops compiling when they drift);
 * a different source of lessons replaces this file.
 */
export const course: Course = bundle.course satisfies Bundle.Course;
