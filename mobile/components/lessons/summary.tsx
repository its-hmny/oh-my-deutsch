import { BookOpen } from 'lucide-react-native';
import { ScrollView, View } from 'react-native';

import { Footer } from '@/components/lessons/footer';
import { ProgressBar } from '@/components/progress-bar';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { exerciseName } from '@/lib/course';
import { groupCorrect, type Run } from '@/lib/practice/lesson';

type SummaryProps = {
  run: Run;
  /** The score of the last scored run, shown after a practice round. */
  scored: [number, number] | null;
  /** Saving the result failed. */
  error: string | null;
  hasNext: boolean;
  onReading: () => void;
  onStartOver: () => void;
  onRetryMissed: () => void;
  onNext: () => void;
};

/** The end of a run: the score, each group's, and what to do next. */
export function Summary({
  run,
  scored,
  error,
  hasNext,
  onReading,
  onStartOver,
  onRetryMissed,
  onNext,
}: SummaryProps) {
  const [correct, total] = [run.correct(), run.total()];
  const missed = total - correct;
  const title = run.scored
    ? missed === 0
      ? 'Perfect!'
      : 'Lesson complete'
    : missed === 0
      ? 'All fixed'
      : 'Practice round done';
  const subtitle = run.scored
    ? 'Your result is saved.'
    : scored
      ? `Practice rounds don't change your score (${scored[0]} of ${scored[1]}).`
      : "Practice rounds don't change your score.";

  return (
    <View className="flex-1">
      <ScrollView contentContainerClassName="gap-6 p-4 pb-10">
        <View className="gap-2">
          <Text role="heading" aria-level={1} className="text-2xl font-semibold">
            {title}
          </Text>
          <Text variant="muted">{subtitle}</Text>
        </View>
        <View className="gap-2">
          <Text className="text-xl">
            {correct} of {total} correct
          </Text>
          <ProgressBar value={(correct * 100) / Math.max(total, 1)} />
        </View>
        {error && <Text className="text-sm text-destructive">{error}</Text>}
        <View>
          {run.groups.map((group, index) => (
            <View key={index} className="flex-row items-center gap-3 border-b border-border py-2.5">
              <Badge variant="secondary">
                <Text>{exerciseName(group.group.kind)}</Text>
              </Badge>
              <Text className="flex-1 text-sm">{group.group.instructions}</Text>
              <Text variant="muted">
                {groupCorrect(group)} / {group.items.length}
              </Text>
            </View>
          ))}
        </View>
        <View className="gap-3">
          {missed > 0 && (
            <Button onPress={onRetryMissed}>
              <Text>Retry {missed} missed</Text>
            </Button>
          )}
          {hasNext && (
            <Button variant={missed === 0 ? 'default' : 'outline'} onPress={onNext}>
              <Text>Next lesson</Text>
            </Button>
          )}
          <Button variant="outline" onPress={onStartOver}>
            <Text>Start over</Text>
          </Button>
        </View>
      </ScrollView>
      <Footer>
        <Button variant="ghost" size="sm" onPress={onReading}>
          <Icon as={BookOpen} size={16} />
          <Text>Lesson</Text>
        </Button>
      </Footer>
    </View>
  );
}
