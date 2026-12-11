import { router, useLocalSearchParams } from 'expo-router';
import { ChevronLeft, FileQuestion } from 'lucide-react-native';
import { View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { EmptyState } from '@/components/empty-state';
import { LessonView } from '@/components/lessons/lesson-view';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { lessonById, nextLesson, shortTitle, unitById, unitNumber } from '@/lib/course';

/** One lesson, opened from the Lessons tab: `/lesson/<unit id>/<file stem>`. */
export default function LessonScreen() {
  const params = useLocalSearchParams<{ unit: string; lesson: string }>();
  const id = `${params.unit}/${params.lesson}`;
  const lesson = lessonById(id);
  const unit = unitById(params.unit);
  const next = nextLesson(id);

  const back = () => (router.canGoBack() ? router.back() : router.replace('/'));

  return (
    <SafeAreaView edges={['top']} className="flex-1 bg-background">
      <View className="flex-row items-center gap-1 border-b border-border px-2 py-1">
        <Button variant="ghost" size="sm" onPress={back} aria-label="Back to the lessons">
          <Icon as={ChevronLeft} size={18} />
          <Text>{unit ? shortTitle(unit) : 'Lessons'}</Text>
        </Button>
        {unit && lesson && (
          <Text variant="muted" className="ml-auto pr-2">
            {unitNumber(unit)} · Lesson {unit.lessons.indexOf(lesson.id) + 1} of{' '}
            {unit.lessons.length}
          </Text>
        )}
      </View>
      {lesson ? (
        <LessonView
          // A new lesson starts fresh.
          key={lesson.id}
          lesson={lesson}
          hasNext={next !== undefined}
          onNext={() => {
            if (!next) return;
            const [unit, slug] = next.id.split('/') as [string, string];
            router.replace({ pathname: '/lesson/[unit]/[lesson]', params: { unit, lesson: slug } });
          }}
        />
      ) : (
        <EmptyState
          icon={FileQuestion}
          title="This lesson doesn't exist."
          description="It may have been renamed. Pick it again from the list."
        />
      )}
    </SafeAreaView>
  );
}
