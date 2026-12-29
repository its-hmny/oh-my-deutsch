import { ArrowRight, RotateCw, Settings2 } from 'lucide-react-native';
import { ScrollView, View } from 'react-native';

import { Footer } from '@/components/footer';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { reviewLine } from '@/lib/drills';
import type { Session } from '@/lib/practice/session';
import { counts } from '@/lib/practice/setup';
import { useStoreQuery } from '@/lib/store';

/** The line under "Session complete": first tries and accuracy. */
export function sessionResult(session: Session): string {
  if (session.answered === 0) return 'Nothing to practise right now.';
  // Wrong items come back until answered right, so `correct` is the number of distinct items.
  const accuracy = Math.floor((100 * session.correct) / session.answered);
  return `${session.firstTry} of ${session.correct} right on the first try · ${accuracy}% of answers correct`;
}

/**
 * The end of a session: how it went, the selection's progress, the missed items to review, and
 * a new session or a change of setup. With `onContinue`, a warm-up's: only "Continue to the lesson".
 */
export function SessionSummary({
  session,
  onNewSession,
  onChangeSetup,
  onContinue,
}: {
  session: Session;
  onNewSession: () => void;
  onChangeSetup: () => void;
  onContinue?: () => void;
}) {
  const selection = useStoreQuery(
    (store) => counts(store, session.drill, session.pool()),
    [session],
  );
  const review = session.missed().flatMap((key) => {
    const line = reviewLine(session.drill, key);
    return line ? [line] : [];
  });

  return (
    <View className="flex-1">
      <ScrollView contentContainerClassName="gap-6 p-4 pb-10">
        <View className="gap-1">
          <Text role="heading" aria-level={1} className="text-2xl font-semibold">
            Session complete
          </Text>
          <Text>{sessionResult(session)}</Text>
          {selection && (
            <Text variant="muted" className="text-muted-foreground">
              Your selection: {selection.items} items · {selection.seen} seen · {selection.mastered}{' '}
              mastered · {selection.due} due
            </Text>
          )}
        </View>
        <Card className="gap-3 py-5">
          <CardHeader className="px-5">
            <CardTitle>To review</CardTitle>
          </CardHeader>
          <CardContent className="gap-3 px-5">
            {review.length === 0 ? (
              <Text variant="muted" className="text-muted-foreground">
                No mistakes this session.
              </Text>
            ) : (
              review.map(([item, remember]) => (
                <View key={item} className="gap-0.5">
                  <Text className="font-medium">{item}</Text>
                  <Text variant="muted" className="text-muted-foreground">
                    {remember}
                  </Text>
                </View>
              ))
            )}
          </CardContent>
        </Card>
      </ScrollView>
      <Footer>
        {onContinue ? (
          <Button size="lg" className="ml-auto px-4" onPress={onContinue}>
            <Text>Continue to the lesson</Text>
            <Icon as={ArrowRight} size={16} />
          </Button>
        ) : (
          <>
            <Button variant="outline" size="lg" className="px-4" onPress={onChangeSetup}>
              <Icon as={Settings2} size={16} />
              <Text>Change setup</Text>
            </Button>
            <Button size="lg" className="px-4" onPress={onNewSession}>
              <Icon as={RotateCw} size={16} />
              <Text>New session</Text>
            </Button>
          </>
        )}
      </Footer>
    </View>
  );
}
