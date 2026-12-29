import { View } from 'react-native';

import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { WARM_UP_LENGTH } from '@/lib/practice/review';

/**
 * The offer of a short review before a new lesson after a break, as the desktop's lesson has it:
 * a quiet card above the lesson, which can be skipped and never blocks it.
 */
export function WarmUpCard({
  days,
  onSkip,
  onReview,
}: {
  days: number;
  onSkip: () => void;
  onReview: () => void;
}) {
  return (
    <View className="mx-4 mt-4 gap-3 rounded-lg border border-border p-4">
      <View className="gap-1">
        <Text className="font-medium">It&apos;s been {days} days. A 5-minute review first?</Text>
        <Text variant="muted">{WARM_UP_LENGTH} items from the lessons you&apos;ve done.</Text>
      </View>
      <View className="flex-row justify-end gap-2">
        <Button variant="ghost" size="sm" onPress={onSkip}>
          <Text>Skip</Text>
        </Button>
        <Button variant="outline" size="sm" onPress={onReview}>
          <Text>Review first</Text>
        </Button>
      </View>
    </View>
  );
}
