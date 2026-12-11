import { ScrollView, View } from 'react-native';

import { Blocks } from '@/components/lessons/blocks';
import { Footer } from '@/components/lessons/footer';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { itemCount, kindLabel, type Lesson } from '@/lib/course';

/** What the learner reads before the exercises, with the button that starts them. */
export function Reader({
  lesson,
  inProgress,
  onStart,
}: {
  lesson: Lesson;
  /** A run was started and hasn't reached its summary: the button continues it. */
  inProgress: boolean;
  onStart: () => void;
}) {
  const groups = lesson.exercises.length;
  return (
    <View className="flex-1">
      <ScrollView contentContainerClassName="gap-6 p-4 pb-10">
        <LessonHeader lesson={lesson} />
        <Blocks blocks={lesson.body} />
      </ScrollView>
      {groups > 0 && (
        <Footer>
          <Text variant="muted" className="shrink">
            {itemCount(lesson)} exercises in {groups} groups
          </Text>
          <Button onPress={onStart}>
            <Text>{inProgress ? 'Continue exercises' : 'Start exercises'}</Text>
          </Button>
        </Footer>
      )}
    </View>
  );
}

export function LessonHeader({ lesson }: { lesson: Lesson }) {
  return (
    <View className="gap-2">
      <Text role="heading" aria-level={1} className="text-2xl font-semibold">
        {lesson.title}
      </Text>
      <View className="flex-row gap-2">
        <Badge variant="secondary">
          <Text>{lesson.level}</Text>
        </Badge>
        <Badge variant="outline">
          <Text>{kindLabel(lesson.kind)}</Text>
        </Badge>
      </View>
      <Text variant="muted" className="text-[15px] leading-6">
        {lesson.summary}
      </Text>
    </View>
  );
}
