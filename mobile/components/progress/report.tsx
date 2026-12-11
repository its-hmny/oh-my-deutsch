import { Text } from '@/components/ui/text';
import type { Drill } from '@/lib/practice/drill';
import {
  drillReport,
  lessonsReport,
  overview,
  statsContent,
  type DrillReport,
  type LessonsReport,
  type Overview,
  type Range,
} from '@/lib/stats';
import type { Store } from '@/lib/store';

import { DrillTab } from './drill-tab';
import { LessonsTab } from './lessons-tab';
import { OverviewTab } from './overview-tab';
import type { ProgressTab } from './tabs';

/** A tab's report, or why it couldn't be read, with the tab and range it was made for. */
export type Loaded = { tab: ProgressTab; range: Range } & (
  | { kind: 'overview'; overview: Overview }
  | { kind: 'lessons'; report: LessonsReport }
  | { kind: 'drill'; drill: Drill; report: DrillReport }
  | { kind: 'error'; error: string }
);

/** Reads what `tab` shows over `range`. A store error comes back as one, for the tab to show. */
export async function loadReport(store: Store, tab: ProgressTab, range: Range): Promise<Loaded> {
  const content = statsContent();
  try {
    switch (tab) {
      case 'overview':
        return { tab, range, kind: 'overview', overview: await overview(store, content, range) };
      case 'lessons':
        return { tab, range, kind: 'lessons', report: await lessonsReport(store, content, range) };
      default:
        return {
          tab,
          range,
          kind: 'drill',
          drill: tab,
          report: await drillReport(store, content, tab, range),
        };
    }
  } catch (error) {
    return { tab, range, kind: 'error', error: String(error) };
  }
}

/** The open tab's body. */
export function ReportView({ loaded }: { loaded: Loaded }) {
  switch (loaded.kind) {
    case 'overview':
      return <OverviewTab overview={loaded.overview} />;
    case 'lessons':
      return <LessonsTab report={loaded.report} />;
    case 'drill':
      return <DrillTab drill={loaded.drill} report={loaded.report} />;
    case 'error':
      return (
        <Text className="text-sm text-destructive">
          Couldn&apos;t load progress: {loaded.error}
        </Text>
      );
  }
}
