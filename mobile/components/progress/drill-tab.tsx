import { ChartPie } from 'lucide-react-native';
import { View } from 'react-native';

import { BarList } from '@/components/charts/bar-list';
import { LineChart } from '@/components/charts/line-chart';
import { EmptyState } from '@/components/empty-state';
import { Table } from '@/components/table';
import { Text } from '@/components/ui/text';
import type { Drill } from '@/lib/practice/drill';
import { formatPercent, type Detail, type DrillReport, type Trouble } from '@/lib/stats';

import { tabColor, type TabColor } from './tabs';
import { AccuracyBars, Figures, FIRST_TRIES, Muted, percentOf, Section } from './widgets';

/** A drill's tab: one template for every drill, with each drill's own breakdowns. */
export function DrillTab({ drill, report }: { drill: Drill; report: DrillReport }) {
  const color = tabColor(drill);
  const head = (
    <Figures
      items={[
        ['Seen', `${report.seen} / ${report.total}`],
        ['Mastered', String(report.mastered)],
        ['Due now', String(report.due)],
        ['Accuracy', formatPercent(report.accuracy)],
      ]}
    />
  );
  if (report.seen === 0) {
    return (
      <View className="gap-8">
        {head}
        <EmptyState
          icon={ChartPie}
          title="No answers yet."
          description="Practise this drill to see your progress here."
        />
      </View>
    );
  }

  const boxes = report.boxes.map((count, i) => ({
    label: `Box ${i + 1}`,
    value: count,
    text: String(count),
  }));
  const mastery = report.mastery.map(([bucket, count]) => ({
    ...bucket,
    value: count,
    detail: `${count} mastered`,
  }));
  const top = Math.max(...mastery.map((point) => point.value), 0);

  return (
    <View className="gap-8">
      {head}
      <Section title="Boxes" description="Box 5 counts as mastered.">
        <BarList rows={boxes} max={Math.max(...report.boxes)} barClassName={color.bar} />
        <Text variant="muted">{Math.max(0, report.total - report.seen)} not seen yet</Text>
      </Section>
      <Section title="Accuracy by level" description={FIRST_TRIES}>
        <AccuracyBars categories={report.byLevel} color={color} />
      </Section>
      <Section title="Mastered over time">
        <LineChart
          points={mastery}
          color={color.chart}
          max={top}
          tickFormat={(value) => (Number.isInteger(value) ? String(value) : value.toFixed(1))}
          area
          label="Mastered items over time"
        />
      </Section>
      <DetailBlocks detail={report.detail} color={color} />
      <Section
        title="Trouble items"
        description="The items you got wrong most often in this period."
      >
        {report.trouble.length === 0 ? (
          <Muted>No mistakes in this period.</Muted>
        ) : (
          <TroubleList items={report.trouble} />
        )}
      </Section>
    </View>
  );
}

/**
 * The trouble items, two lines each: the desktop's six columns don't fit a phone's width, so each
 * row reads as the item and its wrong count, then the right answer and the rest.
 */
function TroubleList({ items }: { items: readonly Trouble[] }) {
  return (
    <View>
      {items.map((item) => (
        <View key={item.item} className="gap-0.5 border-b border-border py-2">
          <View className="flex-row items-baseline justify-between gap-3">
            <Text className="shrink font-medium">{item.item}</Text>
            <Text className="text-sm">{item.wrong} wrong</Text>
          </View>
          <Text variant="muted">
            {[
              item.expected,
              `first try ${formatPercent(item.accuracy)}`,
              `box ${item.leitnerBox ?? '–'}`,
            ].join(' · ')}
          </Text>
          <Text variant="muted">Your last wrong answer: {item.lastWrong || '–'}</Text>
        </View>
      ))}
    </View>
  );
}

function DetailBlocks({ detail, color }: { detail: Detail; color: TabColor }) {
  switch (detail.kind) {
    case 'articles': {
      const rows = (['der', 'die', 'das'] as const).map((article, i) => [
        `${article} nouns`,
        ...(detail.confusion[i] ?? []).map(String),
      ]);
      return (
        <>
          <Section
            title="Article mix-ups"
            description="What you chose on the first try, by the right article."
          >
            <Table
              columns={[
                { title: 'Right article' },
                { title: 'der', width: 44, numeric: true },
                { title: 'die', width: 44, numeric: true },
                { title: 'das', width: 44, numeric: true },
              ]}
              rows={rows}
            />
          </Section>
          <Section title="Accuracy by article" description={FIRST_TRIES}>
            <AccuracyBars categories={detail.byArticle} color={color} />
          </Section>
          <Section
            title="Accuracy by gender rule"
            description="Rules shared by at least 3 nouns; answers after showing the hint don't count."
          >
            <AccuracyBars categories={detail.byRule} color={color} />
          </Section>
        </>
      );
    }
    case 'prefix_verbs': {
      const families = detail.families.map((family) => [
        family.base,
        String(family.verbs),
        String(family.tally.answers),
        formatPercent(family.tally),
      ]);
      return (
        <>
          <Section
            title="Accuracy by prefix"
            description="Prefixes with at least 5 verbs, weakest first."
          >
            <AccuracyBars categories={detail.byPrefix} color={color} />
          </Section>
          <Section title="Separable or not" description="First-try accuracy.">
            <Figures
              items={[
                ['Separable', percentOf(detail.separable)],
                ['Inseparable', percentOf(detail.inseparable)],
              ]}
            />
          </Section>
          <Section
            title="Verb families"
            description="Base verbs with at least 3 prefix verbs, weakest first."
          >
            {families.length === 0 ? (
              <Muted>Nothing in this period.</Muted>
            ) : (
              <Table
                columns={[
                  { title: 'Base verb' },
                  { title: 'Verbs', width: 44, numeric: true },
                  { title: 'Answers', width: 60, numeric: true },
                  { title: 'First try', width: 64, numeric: true },
                ]}
                rows={families}
              />
            )}
          </Section>
        </>
      );
    }
    case 'vocabulary':
      return (
        <>
          <Section title="Accuracy by word type" description={FIRST_TRIES}>
            <AccuracyBars categories={detail.byPart} color={color} />
          </Section>
          <Section
            title="Accuracy by topic"
            description="Topics of the lessons the words come from, weakest first."
          >
            <AccuracyBars categories={detail.byTopic} color={color} />
          </Section>
        </>
      );
    case 'lesson_review':
      return (
        <>
          <Section title="Accuracy by exercise type" description={FIRST_TRIES}>
            <AccuracyBars categories={detail.byKind} color={color} />
          </Section>
          <Section title="Accuracy by unit" description="Units you've reviewed, weakest first.">
            <AccuracyBars categories={detail.byUnit} color={color} />
          </Section>
        </>
      );
    case 'cases': {
      const cases = ['Nom', 'Akk', 'Dat', 'Gen'];
      const weak = detail.grid.map((row, i) => [
        cases[i]!,
        ...row.map((cell) =>
          cell.answers === 0 ? '–' : `${formatPercent(cell)} of ${cell.answers}`,
        ),
      ]);
      const mixups = detail.confusion.map((row, i) => [cases[i]!, ...row.map(String)]);
      const numeric = (title: string, width?: number) => ({ title, width, numeric: true });
      return (
        <>
          <Section
            title="Weak spots"
            description="First-try accuracy by the right case and gender; answers after the hint don't count."
          >
            <Table
              columns={[
                { title: 'Case', width: 34 },
                ...['m', 'f', 'n', 'Pl'].map((t) => numeric(t)),
              ]}
              rows={weak}
            />
          </Section>
          <Section
            title="Case mix-ups"
            description="The case you picked on the first try, by the right case."
          >
            <Table
              columns={[{ title: 'Right case' }, ...cases.map((t) => numeric(t, 40))]}
              rows={mixups}
            />
          </Section>
          <Section title="Accuracy by trigger" description={FIRST_TRIES}>
            <AccuracyBars categories={detail.byTrigger} color={color} />
          </Section>
          <Section
            title="Right word, wrong reason"
            description="Wrong answers with the right word in another cell: the forms are known, the reasoning isn't yet."
          >
            <Figures items={[['Slips', `${detail.slips.correct} of ${detail.slips.answers}`]]} />
          </Section>
        </>
      );
    }
    case 'irregular_verbs':
      return (
        <>
          <Section
            title="Which part goes wrong"
            description="The auxiliary counts only when you typed one."
          >
            <AccuracyBars categories={detail.parts} color={color} />
          </Section>
          <Section title="Accuracy by verb kind" description={FIRST_TRIES}>
            <AccuracyBars categories={detail.byKind} color={color} />
          </Section>
          <Section
            title="Accuracy by ablaut pattern"
            description="Stem vowels of infinitive–Präteritum–Partizip II, shared by at least 3 strong verbs."
          >
            <AccuracyBars categories={detail.byAblaut} color={color} />
          </Section>
        </>
      );
  }
}
