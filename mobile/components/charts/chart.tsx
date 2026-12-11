// What the charts share: their data, the theme's colours for SVG, the width they're laid out at,
// and the line naming the point that was tapped (a phone has no hover for a tooltip).

import { useColorScheme } from 'nativewind';
import { useState } from 'react';
import { Pressable, View, type GestureResponderEvent, type LayoutChangeEvent } from 'react-native';

import { Text } from '@/components/ui/text';
import { THEME } from '@/lib/theme';

/** One bar or point of a chart over time. */
export type ChartPoint = {
  /** Short axis label, e.g. `"Nov 3"`. */
  label: string;
  /** Names the point when it's tapped, e.g. `"Mon, Nov 3"`. */
  title: string;
  value: number;
  /** Its number, shown after the title when it's tapped, e.g. `"25 answers"`. */
  detail: string;
};

/** The five chart colours, as the theme names them. */
export type ChartColor = 'chart1' | 'chart2' | 'chart3' | 'chart4' | 'chart5';

/** The theme's colours in light or dark mode, for SVG, which can't take a class name. */
export function useThemeColors() {
  const { colorScheme = 'light' } = useColorScheme();
  return THEME[colorScheme];
}

/** Height of a chart over time, in points, as the desktop's 11 rem. */
export const CHART_HEIGHT = 176;
/** Room under a chart for its axis labels. */
export const AXIS_HEIGHT = 20;
/** Font size of axis labels. */
export const AXIS_FONT = 11;

/** About how many axis labels fit across `width` points without overlapping. */
export function labelCount(width: number, points: number): number {
  return Math.max(1, Math.min(points, Math.floor(width / 72), 6));
}

/** Which of `points` indices get an axis label: `count` of them, evenly, first and last included. */
export function labelIndices(points: number, count: number): number[] {
  if (points === 0) return [];
  if (count <= 1 || points === 1) return [points - 1];
  return Array.from({ length: count }, (_, i) => Math.round((i * (points - 1)) / (count - 1)));
}

/** The text anchor that keeps an axis label inside the chart at its ends. */
export function labelAnchor(index: number, points: number): 'start' | 'middle' | 'end' {
  if (points > 1 && index === 0) return 'start';
  if (points > 1 && index === points - 1) return 'end';
  return 'middle';
}

type ChartFrameProps = {
  points: readonly ChartPoint[];
  /** The point under `x`, from the left edge of the chart, or `null`. */
  pointAt: (x: number, width: number) => number | null;
  /** The chart itself, at the width the frame was laid out at. */
  children: (width: number, selected: number) => React.ReactNode;
  /** Describes the chart for screen readers. */
  label: string;
};

/**
 * Lays a chart out at its width, and names one point above it: the last one, or the one tapped.
 */
export function ChartFrame({ points, pointAt, children, label }: ChartFrameProps) {
  const [width, setWidth] = useState(0);
  const [tapped, setTapped] = useState<number | null>(null);
  const selected = tapped !== null && tapped < points.length ? tapped : points.length - 1;
  const point = points[selected];
  const onLayout = (event: LayoutChangeEvent) => setWidth(event.nativeEvent.layout.width);
  const onPress = (event: GestureResponderEvent) => {
    // On the web, a press is a DOM click, which measures from the frame as `offsetX`.
    const { locationX, offsetX } = event.nativeEvent as typeof event.nativeEvent & {
      offsetX?: number;
    };
    const index = pointAt(Number.isFinite(locationX) ? locationX : (offsetX ?? NaN), width);
    if (index !== null && Number.isFinite(index)) setTapped(index);
  };
  return (
    <View className="gap-2">
      <Text variant="muted" numberOfLines={1}>
        {point ? `${point.title} · ${point.detail}` : ' '}
      </Text>
      <Pressable
        onLayout={onLayout}
        onPress={onPress}
        accessibilityLabel={label}
        accessibilityHint="Tap a point to see its number."
        style={{ height: CHART_HEIGHT }}
      >
        {/* The drawing takes no touches, so `locationX` is measured from the frame, not a bar. */}
        <View pointerEvents="none">{width > 0 && children(width, selected)}</View>
      </Pressable>
    </View>
  );
}
