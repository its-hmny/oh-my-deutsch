import { router, useLocalSearchParams } from 'expo-router';
import { FileQuestion } from 'lucide-react-native';
import { useMemo } from 'react';
import { KeyboardAvoidingView, Platform, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { ArticlesSession } from '@/components/drills/articles-session';
import { CasesSession } from '@/components/drills/cases-session';
import { IrregularSession } from '@/components/drills/irregular-session';
import { ErrorNote, TopBar } from '@/components/drills/kit';
import { SessionSummary } from '@/components/drills/summary';
import { TypedSession } from '@/components/drills/typed-session';
import { ReviewSession } from '@/components/drills/review-session';
import { useCatalog } from '@/components/drills/use-catalog';
import { useDrillSession } from '@/components/drills/use-drill-session';
import { useSavedSetup } from '@/components/drills/use-saved-setup';
import { EmptyState } from '@/components/empty-state';
import { DRILL_TITLES } from '@/lib/drills';
import { parseDrill, type Drill } from '@/lib/practice/drill';
import { parseSetup, type Setup } from '@/lib/practice/setup';

/**
 * A drill's session, `/drill/<drill id>/session?setup=<JSON>`, started from its setup screen with
 * that setup (or the saved one, without it). Back, and "Change setup", return to the setup.
 * `&warmUp=1` is the lesson review offered before a lesson: back, and the summary, return to it.
 */
export default function DrillSessionScreen() {
  const params = useLocalSearchParams<{ drill: string; setup?: string; warmUp?: string }>();
  const drill = parseDrill(params.drill);
  // The setup the setup screen started with, or else the saved one.
  const items = useCatalog(drill);
  const given = useMemo(
    () => (items && params.setup ? parseSetup(params.setup, items) : null),
    [items, params.setup],
  );
  const saved = useSavedSetup(drill);
  // With a setup in the link, wait for the catalog to check it against; without, the saved one.
  const setup = params.setup ? (items ? (given ?? saved) : null) : saved;

  const warmUp = params.warmUp === '1';
  const toLesson = () => (router.canGoBack() ? router.back() : router.replace('/'));
  const toSetup = () =>
    router.canGoBack()
      ? router.back()
      : router.replace({ pathname: '/drill/[drill]', params: { drill: drill ?? '' } });

  return (
    <SafeAreaView edges={['top']} className="flex-1 bg-background">
      <TopBar
        back={warmUp ? 'Back to the lesson' : 'All drills'}
        title={drill ? DRILL_TITLES[drill] : 'Drills'}
        onBack={warmUp ? toLesson : () => router.dismissTo('/drills')}
      />
      {!drill ? (
        <EmptyState
          icon={FileQuestion}
          title="This drill doesn't exist."
          description="Pick one from the list of drills."
        />
      ) : (
        setup && (
          <DrillRun
            drill={drill}
            setup={setup}
            onChangeSetup={toSetup}
            onContinue={warmUp ? toLesson : undefined}
          />
        )
      )}
    </SafeAreaView>
  );
}

function DrillRun({
  drill,
  setup,
  onChangeSetup,
  onContinue,
}: {
  drill: Drill;
  setup: Setup;
  onChangeSetup: () => void;
  onContinue?: () => void;
}) {
  const run = useDrillSession(drill, setup);
  const { session } = run;
  const current = session?.current() ?? null;

  let body: React.ReactNode = null;
  if (session && current === null) {
    body = (
      <SessionSummary
        session={session}
        onNewSession={run.restart}
        onChangeSetup={onChangeSetup}
        onContinue={onContinue}
      />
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
      case 'lesson_review':
        body = <ReviewSession key={key} session={session} drill={run} />;
        break;
      case 'cases':
        body = <CasesSession key={key} session={session} drill={run} />;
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
