import type * as Bundle from '@content/types';

import { bundle } from '@/lib/content';

import type { DrillContent, LessonInfo } from './types';

const lessons: LessonInfo[] = bundle.course.lessons.map(({ id, title, level }) => ({
  id,
  title,
  level,
}));

/**
 * The drills' content, from the content bundle: the one place that knows its shape. Today the
 * bundle's drill types match the app's, so this only checks that they do (it stops compiling when
 * they drift); a different source of content replaces this file.
 */
export const drillContent: DrillContent = {
  ...(bundle.drills satisfies Bundle.Drills),
  lessons,
};
