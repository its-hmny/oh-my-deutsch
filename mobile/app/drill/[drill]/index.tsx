import { router, useLocalSearchParams } from 'expo-router';
import { FileQuestion, Play } from 'lucide-react-native';
import { useEffect, useState } from 'react';
import { ScrollView, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { TopBar } from '@/components/drills/kit';
import { SetupForm } from '@/components/drills/setup-form';
import { useCatalog } from '@/components/drills/use-catalog';
import { useDrillCounts } from '@/components/drills/use-drill-counts';
import { useSavedSetup } from '@/components/drills/use-saved-setup';
import { EmptyState } from '@/components/empty-state';
import { Footer } from '@/components/footer';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { course } from '@/lib/course';
import { DRILL_TITLES, type Level } from '@/lib/drills';
import { parseDrill, type Drill } from '@/lib/practice/drill';
import { lessonLevel, saveSetup, setupToJson, type Setup } from '@/lib/practice/setup';
import { useStore } from '@/lib/store';

/** A drill's setup screen, `/drill/<drill id>`: what to practise, then Start session. */
export default function DrillSetupScreen() {
  const params = useLocalSearchParams<{ drill: string }>();
  const drill = parseDrill(params.drill);
  return (
    <SafeAreaView edges={['top']} className="flex-1 bg-background">
      <TopBar back="All drills" title={drill ? DRILL_TITLES[drill] : 'Drills'} />
      {drill ? (
        <SetupScreen key={drill} drill={drill} />
      ) : (
        <EmptyState
          icon={FileQuestion}
          title="This drill doesn't exist."
          description="Pick one from the list of drills."
        />
      )}
    </SafeAreaView>
  );
}

function SetupScreen({ drill }: { drill: Drill }) {
  const store = useStore();
  const items = useCatalog(drill);
  const saved = useSavedSetup(drill);
  const [changed, setSetup] = useState<Setup | null>(null);
  const setup = changed ?? saved;
  const [lessons, setLessons] = useState<Level>();

  useEffect(() => {
    let current = true;
    lessonLevel(store, course.lessons).then((level) => current && setLessons(level));
    return () => {
      current = false;
    };
  }, [store]);

  const { keys, counts: selection } = useDrillCounts(drill, setup);

  if (!setup || !items) return <View className="flex-1" />;

  const start = async () => {
    if (keys.length === 0) return;
    // A failed save only loses the remembered choice; the session still starts.
    await saveSetup(store, drill, setup).catch(() => {});
    router.push({
      pathname: '/drill/[drill]/session',
      params: { drill, setup: setupToJson(setup) },
    });
  };

  const status =
    items.items.length === 0 && drill === 'lesson_review'
      ? "Finish a lesson's exercises first: the review draws on the lessons you've done."
      : keys.length === 0
        ? 'Nothing matches. Pick a higher level or more options.'
        : `${keys.length} of ${items.items.length} items match · ${selection?.due ?? 0} due · ${Math.min(setup.length, keys.length)} in this session`;

  return (
    <View className="flex-1">
      <ScrollView contentContainerClassName="gap-6 p-4 pb-10">
        <View className="gap-1">
          <Text role="heading" aria-level={1} className="text-2xl font-semibold">
            Set up a session
          </Text>
          <Text variant="muted">Choose what to practise. Your choice is remembered.</Text>
        </View>
        <SetupForm catalog={items} setup={setup} lessonLevel={lessons} onChange={setSetup} />
      </ScrollView>
      <Footer>
        <Text variant="muted" className="shrink">
          {status}
        </Text>
        <Button size="lg" className="px-4" onPress={start} disabled={keys.length === 0}>
          <Icon as={Play} size={16} className="text-primary-foreground" />
          <Text>Start session</Text>
        </Button>
      </Footer>
    </View>
  );
}
