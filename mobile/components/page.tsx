import { ScrollView, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { Text } from '@/components/ui/text';

type PageProps = {
  title: string;
  /** The muted line under the title: what the page is for. */
  description: string;
  children?: React.ReactNode;
};

/** A tab's page: its title and description, as the desktop opens each section, then its content. */
export function Page({ title, description, children }: PageProps) {
  return (
    <SafeAreaView edges={['top']} className="flex-1 bg-background">
      <ScrollView contentContainerClassName="grow gap-6 p-4">
        <View className="gap-1">
          <Text role="heading" aria-level={1} className="text-2xl font-semibold">
            {title}
          </Text>
          <Text variant="muted">{description}</Text>
        </View>
        {children}
      </ScrollView>
    </SafeAreaView>
  );
}
