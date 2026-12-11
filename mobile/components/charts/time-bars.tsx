import Svg, { Line, Rect, Text as SvgText } from 'react-native-svg';

import {
  AXIS_FONT,
  AXIS_HEIGHT,
  CHART_HEIGHT,
  ChartFrame,
  labelAnchor,
  labelCount,
  labelIndices,
  useThemeColors,
  type ChartColor,
  type ChartPoint,
} from './chart';

type TimeBarsProps = {
  points: readonly ChartPoint[];
  color: ChartColor;
  /** Describes the chart for screen readers, e.g. `"Answers per day"`. */
  label: string;
};

/**
 * Vertical bars over time, one per point, like the desktop's time bars: no value axis (tapping a
 * bar names its number), and a few date labels underneath.
 */
export function TimeBars({ points, color, label }: TimeBarsProps) {
  const theme = useThemeColors();
  const max = Math.max(...points.map((point) => point.value), 0);
  const plot = CHART_HEIGHT - AXIS_HEIGHT;
  return (
    <ChartFrame
      points={points}
      label={label}
      pointAt={(x, width) =>
        points.length
          ? Math.min(points.length - 1, Math.max(0, Math.floor((x / width) * points.length)))
          : null
      }
    >
      {(width, selected) => {
        const band = width / Math.max(points.length, 1);
        const bar = Math.max(1, Math.min(band * 0.7, 32));
        return (
          <Svg width={width} height={CHART_HEIGHT}>
            {points.map((point, i) => {
              const height = max > 0 ? (point.value / max) * plot : 0;
              return (
                <Rect
                  key={i}
                  x={i * band + (band - bar) / 2}
                  y={plot - height}
                  width={bar}
                  height={height}
                  fill={theme[color]}
                  // The tapped bar stands out by dimming the others a little.
                  opacity={i === selected ? 1 : 0.75}
                />
              );
            })}
            <Line x1={0} x2={width} y1={plot} y2={plot} stroke={theme.border} strokeWidth={1} />
            {labelIndices(points.length, labelCount(width, points.length)).map((i) => {
              const anchor = labelAnchor(i, points.length);
              const x = anchor === 'start' ? 0 : anchor === 'end' ? width : (i + 0.5) * band;
              return (
                <SvgText
                  key={i}
                  x={x}
                  y={CHART_HEIGHT - 4}
                  fontSize={AXIS_FONT}
                  fill={theme.mutedForeground}
                  textAnchor={anchor}
                >
                  {points[i]!.label}
                </SvgText>
              );
            })}
          </Svg>
        );
      }}
    </ChartFrame>
  );
}
