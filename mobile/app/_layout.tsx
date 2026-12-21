import '../global.css';

import { PortalHost } from '@rn-primitives/portal';
import { Stack } from 'expo-router';
import { ThemeProvider } from 'expo-router/react-navigation';
import * as SplashScreen from 'expo-splash-screen';
import { SQLiteProvider, type SQLiteDatabase } from 'expo-sqlite';
import { StatusBar } from 'expo-status-bar';
import { useColorScheme } from 'nativewind';
import { useEffect } from 'react';

import { appDatabase, DATABASE_NAME, migrate } from '@/lib/db';
import { StoreProvider } from '@/lib/store';
import { NAV_THEME } from '@/lib/theme';

// The splash screen (the icon, see app.config.ts) stays up until the database is open and
// migrated, so the app doesn't flash an empty screen while SQLiteProvider waits.
void SplashScreen.preventAutoHideAsync();
SplashScreen.setOptions({ fade: true, duration: 200 });

// Outside the component: SQLiteProvider opens the database again whenever `onInit` changes.
const init = (db: SQLiteDatabase) => migrate(appDatabase(db));

const hideSplash = (error: Error) => {
  SplashScreen.hide();
  throw error;
};

export default function RootLayout() {
  // NativeWind follows the system's light or dark mode.
  const { colorScheme = 'light' } = useColorScheme();
  return (
    <ThemeProvider value={NAV_THEME[colorScheme]}>
      <SQLiteProvider databaseName={DATABASE_NAME} onInit={init} onError={hideSplash}>
        <StoreProvider>
          <SplashGone />
          <StatusBar style={colorScheme === 'dark' ? 'light' : 'dark'} />
          <Stack screenOptions={{ headerShown: false }} />
          <PortalHost />
        </StoreProvider>
      </SQLiteProvider>
    </ThemeProvider>
  );
}

/** Hides the splash screen once it mounts: SQLiteProvider only renders it when the database is ready. */
function SplashGone() {
  useEffect(() => SplashScreen.hide(), []);
  return null;
}
