import { Link } from 'expo-router';
import { ChevronRight } from 'lucide-react-native';
import { Pressable, SectionList, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { PageHeader } from '@/components/page';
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

type Section = { unit: Unit; data: Lesson[] };

const SECTIONS: Section[] = course.units.map((unit) => ({
  unit,
  data: unitLessons(unit),
}));

export default function LessonsScreen() {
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
        renderSectionHeader={({ section }) => <UnitHeader unit={section.unit} />}
        renderItem={({ item }) => <LessonRow lesson={item} />}
        contentContainerClassName="pb-6"
      />
    </SafeAreaView>
  );
}

function UnitHeader({ unit }: { unit: Unit }) {
  const levels = levelRange(unit);
  return (
    <View className="gap-1 border-b border-border bg-background px-4 pb-2 pt-6">
      <Text variant="muted">
        {unitNumber(unit)}
        {levels ? ` · ${levels}` : ''} · {unit.lessons.length} lessons
      </Text>
      <Text role="heading" aria-level={2} className="text-lg font-semibold">
        {unit.title}
      </Text>
    </View>
  );
}

function LessonRow({ lesson }: { lesson: Lesson }) {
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
            <Text variant="muted">{itemCount(lesson)} exercises</Text>
          </View>
        </View>
        <Icon as={ChevronRight} size={16} className="text-muted-foreground" />
      </Pressable>
    </Link>
  );
}
