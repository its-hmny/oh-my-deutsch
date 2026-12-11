import { Link } from 'expo-router';
import { ChevronRight, CircleCheck } from 'lucide-react-native';
import { Pressable, SectionList, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { PageHeader } from '@/components/page';
import { ProgressBar } from '@/components/progress-bar';
import { Badge } from '@/components/ui/badge';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import {
  itemCount,
  kindLabel,
  lessonNumber,
  levelRange,
  unitLessons,
  unitNumber,
  course,
  type Lesson,
  type Unit,
} from '@/lib/course';
import { useStoreQuery, type LessonProgress } from '@/lib/store';

type Section = { unit: Unit; data: Lesson[] };

const SECTIONS: Section[] = course.units.map((unit) => ({
  unit,
  data: unitLessons(unit),
}));

const NO_PROGRESS = new Map<string, LessonProgress>();

export default function LessonsScreen() {
  // Until the store answers, the list shows no progress.
  const progress = useStoreQuery((store) => store.lessonProgress()) ?? NO_PROGRESS;
  return (
    <SafeAreaView edges={['top']} className="flex-1 bg-background">
      <SectionList
        sections={SECTIONS}
        keyExtractor={(lesson) => lesson.id}
        ListHeaderComponent={
          <View className="px-4 pb-2 pt-4">
            <PageHeader
              title="Lessons"
              description="Work through the syllabus one lesson at a time."
            />
          </View>
        }
        renderSectionHeader={({ section }) => (
          <UnitHeader
            unit={section.unit}
            done={section.unit.lessons.filter((id) => progress.has(id)).length}
          />
        )}
        renderItem={({ item }) => <LessonRow lesson={item} progress={progress.get(item.id)} />}
        // The rows show the progress, which the list doesn't otherwise know about.
        extraData={progress}
        contentContainerClassName="pb-6"
      />
    </SafeAreaView>
  );
}

/** A unit's number, levels and title, and how many of its lessons are done. */
function UnitHeader({ unit, done }: { unit: Unit; done: number }) {
  const levels = levelRange(unit);
  const total = unit.lessons.length;
  return (
    <View className="gap-1 border-b border-border bg-background px-4 pb-2 pt-6">
      <Text variant="muted">
        {unitNumber(unit)}
        {levels ? ` · ${levels}` : ''}
      </Text>
      <Text role="heading" aria-level={2} className="text-lg font-semibold">
        {unit.title}
      </Text>
      <View className="flex-row items-center gap-3">
        <Text variant="muted">
          {done} of {total} lessons done
        </Text>
        <ProgressBar value={total === 0 ? 0 : (done * 100) / total} className="h-1.5 flex-1" />
      </View>
    </View>
  );
}

/** A lesson's number, title, level and kind; its best score once done, else its size. */
function LessonRow({ lesson, progress }: { lesson: Lesson; progress?: LessonProgress }) {
  const [unit, slug] = lesson.id.split('/') as [string, string];
  return (
    <Link href={{ pathname: '/lesson/[unit]/[lesson]', params: { unit, lesson: slug } }} asChild>
      <Pressable className="flex-row items-center gap-3 border-b border-border px-4 py-3 active:bg-accent">
        <Text className="w-6 text-sm text-muted-foreground">{lessonNumber(lesson)}</Text>
        <View className="min-w-0 flex-1 gap-1.5">
          <Text className="font-medium leading-snug">{lesson.title}</Text>
          <View className="flex-row flex-wrap items-center gap-2">
            <Badge variant="secondary">
              <Text>{lesson.level}</Text>
            </Badge>
            <Badge variant="outline">
              <Text>{kindLabel(lesson.kind)}</Text>
            </Badge>
            {progress ? (
              <View className="flex-row items-center gap-1">
                <Icon as={CircleCheck} size={14} className="text-success" />
                <Text variant="muted">
                  Best {progress.best[0]}/{progress.best[1]}
                </Text>
              </View>
            ) : (
              <Text variant="muted">{itemCount(lesson)} exercises</Text>
            )}
          </View>
        </View>
        <Icon as={ChevronRight} size={16} className="text-muted-foreground" />
      </Pressable>
    </Link>
  );
}
