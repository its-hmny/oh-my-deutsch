import type { ChartColor } from '@/components/charts/chart';
import type { Drill } from '@/lib/practice/drill';

/** A tab of Progress: the Overview, Lessons, or one drill. */
export type ProgressTab = 'overview' | 'lessons' | Drill;

export const DRILL_LABELS: Readonly<Record<Drill, string>> = {
  articles: 'Articles',
  // After Articles, as on the desktop: both train articles.
  cases: 'Cases',
  prefix_verbs: 'Prefix verbs',
  irregular_verbs: 'Irregular verbs',
  vocabulary_en_de: 'Vocab EN → DE',
  vocabulary_de_en: 'Vocab DE → EN',
  lesson_review: 'Lesson review',
};

/** The tabs, in the desktop's order. */
export const PROGRESS_TABS: readonly { value: ProgressTab; label: string }[] = [
  { value: 'overview', label: 'Overview' },
  { value: 'lessons', label: 'Lessons' },
  ...(Object.entries(DRILL_LABELS) as [Drill, string][]).map(([value, label]) => ({
    value,
    label,
  })),
];

/** A tab's colour: for SVG charts, and as a class for bars made of views. */
export type TabColor = { chart: ChartColor; bar: string };

/**
 * The chart colour for a tab's subject, as the desktop picks it. The Overview's vocabulary rows
 * reuse each drill's colour, so a drill keeps one colour across tabs. The vocabulary drills' words
 * and the lesson review's items come from the lessons, and the theme has five chart colours, so
 * they share the Lessons colour.
 */
export function tabColor(tab: ProgressTab): TabColor {
  switch (tab) {
    case 'overview':
      return { chart: 'chart1', bar: 'bg-chart-1' };
    case 'lessons':
    case 'vocabulary_en_de':
    case 'vocabulary_de_en':
    case 'lesson_review':
      return { chart: 'chart2', bar: 'bg-chart-2' };
    case 'articles':
    case 'cases':
      return { chart: 'chart3', bar: 'bg-chart-3' };
    case 'prefix_verbs':
      return { chart: 'chart4', bar: 'bg-chart-4' };
    case 'irregular_verbs':
      return { chart: 'chart5', bar: 'bg-chart-5' };
  }
}
