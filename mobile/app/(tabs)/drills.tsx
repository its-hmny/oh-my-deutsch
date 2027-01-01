import { router } from 'expo-router';
import {
  BookOpen,
  CaseSensitive,
  ChevronRight,
  Frame,
  Globe,
  RefreshCw,
  Replace,
  type LucideIcon,
} from 'lucide-react-native';
import { Pressable, View } from 'react-native';

import { Page } from '@/components/page';
import { Card } from '@/components/ui/card';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { DRILL_TITLES, drillCatalog, drillSetup } from '@/lib/drills';
import { DRILLS, type Drill } from '@/lib/practice/drill';
import { counts, describe, setupKeys, type Counts } from '@/lib/practice/setup';
import { useStoreQuery, type Store } from '@/lib/store';

/** Each drill's icon, as the desktop's drill list has it. */
const ICONS: Record<Drill, LucideIcon> = {
  articles: CaseSensitive,
  prefix_verbs: Replace,
  irregular_verbs: RefreshCw,
  vocabulary_en_de: Globe,
  vocabulary_de_en: Globe,
  lesson_review: BookOpen,
  cases: Frame,
};

type Entry = { drill: Drill; setup: string; counts: Counts; total: number };

/** Every drill with its saved setup and how its selection is doing. */
function entries(store: Store): Promise<Entry[]> {
  return Promise.all(
    DRILLS.map(async (drill) => {
      const items = await drillCatalog(store, drill);
      const setup = await drillSetup(store, drill);
      const selection = await counts(store, drill, setupKeys(setup, items));
      return { drill, setup: describe(setup, items), counts: selection, total: items.items.length };
    }),
  );
}

export default function DrillsScreen() {
  const list = useStoreQuery(entries);
  return (
    <Page title="Drills" description="Quick, focused practice on tricky vocabulary.">
      <View className="gap-3">
        {list?.map((entry) => (
          <DrillRow key={entry.drill} entry={entry} />
        ))}
      </View>
    </Page>
  );
}

/** One drill: its title, setup and progress. Tapping it opens its setup screen. */
function DrillRow({ entry: { drill, setup, counts, total } }: { entry: Entry }) {
  const title = DRILL_TITLES[drill];
  return (
    <Pressable
      role="button"
      aria-label={`${title}, ${counts.due} due`}
      onPress={() => router.push({ pathname: '/drill/[drill]', params: { drill } })}
    >
      {({ pressed }) => (
        <Card className={pressed ? 'bg-accent py-4' : 'py-4'}>
          <View className="flex-row items-center gap-3 px-4">
            <Icon as={ICONS[drill]} size={20} />
            <View className="min-w-0 flex-1 gap-0.5">
              <Text className="font-medium">{title}</Text>
              <Text variant="muted">{setup}</Text>
              <Text variant="muted">
                {counts.items} of {total} items · {counts.seen} seen · {counts.mastered} mastered ·{' '}
                {counts.due} due
              </Text>
            </View>
            <Icon as={ChevronRight} size={18} className="text-muted-foreground" />
          </View>
        </Card>
      )}
    </Pressable>
  );
}
