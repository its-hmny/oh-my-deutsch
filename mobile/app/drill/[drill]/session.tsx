import { router, useLocalSearchParams } from 'expo-router';
import { FileQuestion } from 'lucide-react-native';
import { useEffect, useMemo, useState } from 'react';
import { KeyboardAvoidingView, Platform, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { ArticlesSession } from '@/components/drills/articles-session';
import { IrregularSession } from '@/components/drills/irregular-session';
import { ErrorNote, TopBar } from '@/components/drills/kit';
import { SessionSummary } from '@/components/drills/summary';
import { TypedSession } from '@/components/drills/typed-session';
import { useDrillSession } from '@/components/drills/use-drill-session';
import { EmptyState } from '@/components/empty-state';
import { catalog, DRILL_TITLES, drillSetup } from '@/lib/drills';
import { parseDrill, type Drill } from '@/lib/practice/drill';
import { parseSetup, type Setup } from '@/lib/practice/setup';
import { useStore } from '@/lib/store';

/**
 * A drill's session, `/drill/<drill id>/session?setup=<JSON>`, started from its setup screen with
 * that setup (or the saved one, without it). Back, and "Change setup", return to the setup.
 */
export default function DrillSessionScreen() {
  const params = useLocalSearchParams<{ drill: string; setup?: string }>();
  const drill = parseDrill(params.drill);
  const store = useStore();
  // The setup the setup screen started with, or else the saved one.
  const given = useMemo(
    () => (drill && params.setup ? parseSetup(params.setup, catalog(drill)) : null),
    [drill, params.setup],
  );
  const [saved, setSaved] = useState<Setup | null>(null);

  useEffect(() => {
    if (!drill || given) return;
    let current = true;
    drillSetup(store, drill).then((setup) => current && setSaved(setup));
    return () => {
      current = false;
    };
  }, [drill, given, store]);
  const setup = given ?? saved;

  const toSetup = () =>
    router.canGoBack()
      ? router.back()
      : router.replace({ pathname: '/drill/[drill]', params: { drill: drill ?? '' } });

  return (
    <SafeAreaView edges={['top']} className="flex-1 bg-background">
      <TopBar
        back="All drills"
        title={drill ? DRILL_TITLES[drill] : 'Drills'}
        onBack={() => router.dismissTo('/drills')}
      />
      {!drill ? (
        <EmptyState
          icon={FileQuestion}
          title="This drill doesn't exist."
          description="Pick one from the list of drills."
        />
      ) : (
        setup && <DrillRun drill={drill} setup={setup} onChangeSetup={toSetup} />
      )}
    </SafeAreaView>
  );
}

function DrillRun({
  drill,
  setup,
  onChangeSetup,
}: {
  drill: Drill;
  setup: Setup;
  onChangeSetup: () => void;
}) {
  const run = useDrillSession(drill, setup);
  const { session } = run;
  const current = session?.current() ?? null;

  let body: React.ReactNode = null;
  if (session && current === null) {
    body = (
      <SessionSummary session={session} onNewSession={run.restart} onChangeSetup={onChangeSetup} />
    );
  } else if (session) {
    // Each session starts fresh.
    const key = `${run.round}`;
    switch (drill) {
      case 'articles':
        body = <ArticlesSession key={key} session={session} drill={run} />;
        break;
      case 'irregular_verbs':
        body = <IrregularSession key={key} session={session} drill={run} />;
        break;
      default:
        body = <TypedSession key={key} kind={drill} session={session} drill={run} />;
    }
  }

  return (
    <KeyboardAvoidingView
      className="flex-1"
      behavior={Platform.OS === 'ios' ? 'padding' : 'height'}
    >
      {run.error && (
        <View className="px-4 pt-4">
          <ErrorNote message={run.error} />
        </View>
      )}
      {body}
    </KeyboardAvoidingView>
  );
}
