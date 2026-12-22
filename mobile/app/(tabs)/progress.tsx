import { useFocusEffect } from 'expo-router';
import { useCallback, useEffect, useRef, useState } from 'react';
import { ScrollView, View, type ScrollViewInstance } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { PageHeader } from '@/components/page';
import { loadReport, ReportView } from '@/components/progress/report';
import { PROGRESS_TABS, type ProgressTab } from '@/components/progress/tabs';
import { SegmentedControl } from '@/components/segmented-control';
import { TabStrip } from '@/components/tab-strip';
import { DEFAULT_RANGE, rangeLabel, RANGES, type Range } from '@/lib/stats';
import { useStoreQuery } from '@/lib/store';

const RANGE_OPTIONS = RANGES.map((range) => ({ value: range, label: rangeLabel(range) }));

/**
 * Progress: an overview, lessons, and one tab per drill, over a chosen time range. It only shows
 * information; practice happens in Drills and Lessons. The tab and range stay while the app runs.
 */
export default function ProgressScreen() {
  const [tab, setTab] = useState<ProgressTab>('overview');
  const [range, setRange] = useState<Range>(DEFAULT_RANGE);
  // Coming back to the tab reads the store again, so "today" follows the clock past midnight.
  // The first visit is the mount, which reads it anyway: counting it would read it twice.
  const [visits, setVisits] = useState(0);
  const mounted = useRef(false);
  useFocusEffect(
    useCallback(() => {
      if (mounted.current) setVisits((count) => count + 1);
      mounted.current = true;
    }, []),
  );
  const loaded = useStoreQuery((store) => loadReport(store, tab, range), [tab, range, visits]);

  // A new tab opens at its top; the title scrolls away, the tabs and the range stay.
  const scroll = useRef<ScrollViewInstance>(null);
  useEffect(() => scroll.current?.scrollTo({ y: 0, animated: false }), [tab]);

  return (
    <SafeAreaView edges={['top']} className="flex-1 bg-background">
      <ScrollView ref={scroll} stickyHeaderIndices={[1]} contentContainerClassName="pb-8">
        <View className="px-4 pb-4 pt-4">
          <PageHeader title="Progress" description="How your German is coming along." />
        </View>
        <View className="gap-2 bg-background">
          <SegmentedControl
            options={RANGE_OPTIONS}
            selected={range}
            onSelect={setRange}
            className="mx-4"
          />
          <TabStrip tabs={PROGRESS_TABS} selected={tab} onSelect={setTab} />
        </View>
        <View className="p-4 pt-6">
          {/* While another tab's report loads, show nothing rather than the wrong tab. */}
          {loaded?.tab === tab && <ReportView loaded={loaded} />}
        </View>
      </ScrollView>
    </SafeAreaView>
  );
}
