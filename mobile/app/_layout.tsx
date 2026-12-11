import '../global.css';

import { PortalHost } from '@rn-primitives/portal';
import { Stack } from 'expo-router';
import { ThemeProvider } from 'expo-router/react-navigation';
import { SQLiteProvider } from 'expo-sqlite';
import { StatusBar } from 'expo-status-bar';
import { useColorScheme } from 'nativewind';

import { appDatabase, DATABASE_NAME, migrate } from '@/lib/db';
import { StoreProvider } from '@/lib/store';
import { NAV_THEME } from '@/lib/theme';

export default function RootLayout() {
  // NativeWind follows the system's light or dark mode.
  const { colorScheme = 'light' } = useColorScheme();
  return (
    <ThemeProvider value={NAV_THEME[colorScheme]}>
      <SQLiteProvider databaseName={DATABASE_NAME} onInit={(db) => migrate(appDatabase(db))}>
        <StoreProvider>
          <StatusBar style={colorScheme === 'dark' ? 'light' : 'dark'} />
          <Stack screenOptions={{ headerShown: false }} />
          <PortalHost />
        </StoreProvider>
      </SQLiteProvider>
    </ThemeProvider>
  );
}
