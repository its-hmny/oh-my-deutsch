import { BookOpen } from 'lucide-react-native';
import { View } from 'react-native';

import { EmptyState } from '@/components/empty-state';
import { ProgressBar } from '@/components/progress-bar';
import { Table, type Column } from '@/components/table';
import { Text } from '@/components/ui/text';
import type { LessonsReport } from '@/lib/stats';

import { tabColor } from './tabs';
import { AccuracyBars, Muted, ProgressRow, Section } from './widgets';

const score = ([correct, total]: [number, number]) => `${correct}/${total}`;

const LAST_RUN: Column = { title: 'Last run', width: 84, numeric: true };

/** The Lessons tab: completion, lessons to revisit, accuracy, and every unit's lessons. */
export function LessonsTab({ report }: { report: LessonsReport }) {
  const color = tabColor('lessons');
  const course = (
    <ProgressRow
      label="Whole course"
      value={(100 * report.done) / Math.max(report.total, 1)}
      numbers={`${report.done} of ${report.total} lessons done`}
      color={color}
    />
  );
  if (report.done === 0) {
    return (
      <View className="gap-8">
        {course}
        <EmptyState
          icon={BookOpen}
          title="No lessons run yet."
          description="Finish a lesson's exercises to see it here."
        />
      </View>
    );
  }

  return (
    <View className="gap-8">
      {course}
      <Section
        title="Lessons to revisit"
        description="Best score under 80%, or last run 30 or more days ago."
      >
        {report.revisit.length === 0 ? (
          <Muted>
            Nothing to revisit: every lesson you&apos;ve done scored 80% or more in the last 30
            days.
          </Muted>
        ) : (
          <Table
            columns={[{ title: 'Lesson' }, { title: 'Best', width: 48, numeric: true }, LAST_RUN]}
            rows={report.revisit.map((lesson) => [
              lesson.title,
              score(lesson.best),
              lesson.lastRun,
            ])}
          />
        )}
      </Section>
      <Section
        title="Accuracy by exercise type"
        description="Scored runs in this period, weakest first."
      >
        <AccuracyBars categories={report.byExercise} color={color} />
      </Section>
      <Section title="Accuracy by lesson kind" description="Scored runs in this period.">
        <AccuracyBars categories={report.byKind} color={color} />
      </Section>
      <Section title="Units">
        <View className="gap-8">
          {report.units.map((unit) => (
            <View key={unit.title} className="gap-2">
              <View className="flex-row items-baseline gap-3">
                <Text className="min-w-0 flex-1 font-medium">{unit.title}</Text>
                <Text variant="muted">
                  {unit.done} of {unit.lessons.length} done
                </Text>
              </View>
              <ProgressBar
                value={(100 * unit.done) / Math.max(unit.lessons.length, 1)}
                className="h-1.5 bg-muted"
                indicatorClassName={color.bar}
              />
              <Table
                columns={[
                  { title: 'Lesson' },
                  { title: 'Best', width: 48, numeric: true },
                  { title: 'Runs', width: 40, numeric: true },
                  LAST_RUN,
                ]}
                rows={unit.lessons.map((lesson) => [
                  lesson.title,
                  lesson.best ? score(lesson.best) : '–',
                  String(lesson.runs),
                  lesson.lastRun ?? '–',
                ])}
              />
            </View>
          ))}
        </View>
      </Section>
    </View>
  );
}
