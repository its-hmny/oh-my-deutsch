import { Tabs } from 'expo-router';
import type { ColorValue } from 'react-native';
import {
  BookOpen,
  ChartPie,
  LayoutDashboard,
  Settings,
  type LucideIcon,
} from 'lucide-react-native';

/** A tab's icon, the one its section has in the desktop's sidebar. */
function icon(Icon: LucideIcon) {
  function TabIcon({ color, size }: { color: ColorValue; size: number }) {
    return <Icon color={color} size={size} />;
  }
  return TabIcon;
}

export default function TabLayout() {
  return (
    <Tabs screenOptions={{ headerShown: false }}>
      <Tabs.Screen name="index" options={{ title: 'Lessons', tabBarIcon: icon(BookOpen) }} />
      <Tabs.Screen name="drills" options={{ title: 'Drills', tabBarIcon: icon(LayoutDashboard) }} />
      <Tabs.Screen name="progress" options={{ title: 'Progress', tabBarIcon: icon(ChartPie) }} />
      <Tabs.Screen name="settings" options={{ title: 'Settings', tabBarIcon: icon(Settings) }} />
    </Tabs>
  );
}
