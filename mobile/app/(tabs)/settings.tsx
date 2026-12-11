import Constants from 'expo-constants';

import { Page } from '@/components/page';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Text } from '@/components/ui/text';

export default function SettingsScreen() {
  const version = Constants.expoConfig?.version ?? 'unknown';
  return (
    <Page title="Settings" description="How the app works on this phone.">
      <Card>
        <CardHeader>
          <CardTitle>About</CardTitle>
          <CardDescription>
            The app on your phone and on your computer share one version.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex-row items-center justify-between gap-6">
          <Text className="font-medium">Oh My Deutsch</Text>
          <Text variant="muted">Version {version}</Text>
        </CardContent>
      </Card>
    </Page>
  );
}
