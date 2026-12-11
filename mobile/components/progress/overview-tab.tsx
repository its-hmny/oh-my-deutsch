import { ChartPie } from 'lucide-react-native';
import { View } from 'react-native';

import { LineChart } from '@/components/charts/line-chart';
import { TimeBars } from '@/components/charts/time-bars';
import { EmptyState } from '@/components/empty-state';
import { formatPercent, percent, roundHalfEven, type Overview } from '@/lib/stats';

import { DRILL_LABELS, tabColor } from './tabs';
import { Figures, Muted, plural, ProgressRow, Section } from './widgets';

/** The Overview tab: today's figures, activity, accuracy and time over the period, vocabulary. */
export function OverviewTab({ overview }: { overview: Overview }) {
  const color = tabColor('overview');
  const head = (
    <Figures
      items={[
        ['Due now', String(overview.due)],
        ['Streak', plural(overview.streak, 'day')],
        ['Answers', String(overview.answers)],
        ['Accuracy', formatPercent(overview.accuracy)],
      ]}
    />
  );
  if (overview.answers === 0 && overview.vocabulary.every((vocabulary) => vocabulary.seen === 0)) {
    return (
      <View className="gap-8">
        {head}
        <EmptyState
          icon={ChartPie}
          title="No answers yet."
          description="Practise a drill or a lesson to see your progress here."
        />
      </View>
    );
  }

  const activity = overview.activity.map(({ bucket, answers }) => ({
    ...bucket,
    value: answers,
    detail: plural(answers, 'answer'),
  }));
  // Buckets without answers are left out of the line, rather than drawn as 0%.
  const accuracy = overview.activity
    .filter((point) => point.accuracy.answers > 0)
    .map(({ bucket, accuracy }) => ({
      ...bucket,
      value: percent(accuracy) ?? 0,
      detail: `${formatPercent(accuracy)} · ${accuracy.correct} of ${accuracy.answers} right`,
    }));
  const minutes = overview.activity.map(({ bucket, minutes }) => ({
    ...bucket,
    value: minutes,
    detail: `${roundHalfEven(minutes)} min`,
  }));

  return (
    <View className="gap-8">
      {head}
      <Section title="Activity" description="Drill answers and lesson exercises.">
        <TimeBars points={activity} color={color.chart} label="Answers over time" />
      </Section>
      <Section
        title="Accuracy"
        description="Right on the first try; retries in a session don't count."
      >
        {accuracy.length < 2 ? (
          <Muted>Practise on at least two days to see a trend.</Muted>
        ) : (
          <LineChart
            points={accuracy}
            color={color.chart}
            max={100}
            tickFormat={(value) => `${value}%`}
            dots
            label="First-try accuracy over time"
          />
        )}
      </Section>
      <Section
        title="Time practised"
        description="Estimated from your answers; long breaks don't count."
      >
        {minutes.every((point) => point.value === 0) ? (
          <Muted>No timed sessions in this period.</Muted>
        ) : (
          <TimeBars points={minutes} color={color.chart} label="Minutes practised over time" />
        )}
      </Section>
      <Section title="Vocabulary">
        <View className="gap-4">
          {overview.vocabulary.map(({ drill, total, seen, mastered }) => (
            <ProgressRow
              key={drill}
              label={DRILL_LABELS[drill]}
              value={(100 * mastered) / Math.max(total, 1)}
              numbers={`${mastered} mastered · ${seen} seen of ${total}`}
              color={tabColor(drill)}
            />
          ))}
        </View>
      </Section>
    </View>
  );
}
