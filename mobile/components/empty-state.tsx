import type { LucideIcon } from 'lucide-react-native';
import { View } from 'react-native';

import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';

type EmptyStateProps = {
  icon: LucideIcon;
  title: string;
  description: string;
  children?: React.ReactNode;
};

/** What a page shows while it has nothing to list: what's missing, and what fills it. */
export function EmptyState({ icon, title, description, children }: EmptyStateProps) {
  return (
    <View className="flex-1 items-center justify-center gap-3 px-6 py-12">
      <View className="size-12 items-center justify-center rounded-full bg-muted">
        <Icon as={icon} size={24} className="text-muted-foreground" />
      </View>
      <View className="items-center gap-1">
        <Text className="text-center font-medium">{title}</Text>
        <Text variant="muted" className="text-center">
          {description}
        </Text>
      </View>
      {children}
    </View>
  );
}
