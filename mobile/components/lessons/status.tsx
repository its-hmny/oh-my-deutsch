import { CircleCheck, CircleX } from 'lucide-react-native';
import { View } from 'react-native';

import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';

/** The inline verdict after an answer: a coloured icon, and the word in the text colour. */
export function Status({ correct, label }: { correct: boolean; label: string }) {
  return (
    <View className="flex-row items-center gap-1.5">
      <Icon
        as={correct ? CircleCheck : CircleX}
        size={16}
        className={correct ? 'text-success' : 'text-destructive'}
      />
      <Text className="text-sm font-medium">{label}</Text>
    </View>
  );
}
