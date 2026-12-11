import Svg, { Circle, Line, Path, Text as SvgText } from 'react-native-svg';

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

/** Room left of the plot for the value axis. */
const VALUE_AXIS = 36;
/** Room above the top tick, so its label and the line's stroke aren't cut off. */
const TOP = 6;

type LineChartProps = {
  points: readonly ChartPoint[];
  color: ChartColor;
  /** The value at the top of the chart; the bottom is 0. */
  max: number;
  /** Formats the value axis' labels, e.g. `"50%"`. */
  tickFormat?: (value: number) => string;
  /** Fills the area under the line, as for a count that builds up. */
  area?: boolean;
  /** Marks each point with a dot. */
  dots?: boolean;
  /** Describes the chart for screen readers. */
  label: string;
};

/**
 * A line over time with a value axis of three ticks (0, half, top), like the desktop's line and
 * area charts. Points are spread evenly across the width.
 */
export function LineChart({
  points,
  color,
  max,
  tickFormat = String,
  area = false,
  dots = false,
  label,
}: LineChartProps) {
  const theme = useThemeColors();
  const bottom = CHART_HEIGHT - AXIS_HEIGHT;
  const top = max > 0 ? max : 1;
  const y = (value: number) => bottom - (value / top) * (bottom - TOP);
  const step = (width: number) => (width - VALUE_AXIS) / Math.max(points.length - 1, 1);
  const x = (i: number, width: number) =>
    points.length === 1 ? (VALUE_AXIS + width) / 2 : VALUE_AXIS + i * step(width);
  return (
    <ChartFrame
      points={points}
      label={label}
      pointAt={(at, width) =>
        points.length
          ? Math.min(points.length - 1, Math.max(0, Math.round((at - VALUE_AXIS) / step(width))))
          : null
      }
    >
      {(width, selected) => {
        const line = points
          .map((point, i) => `${i === 0 ? 'M' : 'L'}${x(i, width)},${y(point.value)}`)
          .join(' ');
        const fill = `${line} L${x(points.length - 1, width)},${bottom} L${x(0, width)},${bottom} Z`;
        const ticks = [0, top / 2, top];
        return (
          <Svg width={width} height={CHART_HEIGHT}>
            {ticks.map((tick) => (
              <Line
                key={`grid-${tick}`}
                x1={VALUE_AXIS}
                x2={width}
                y1={y(tick)}
                y2={y(tick)}
                stroke={theme.border}
                strokeWidth={1}
                strokeDasharray={tick === 0 ? undefined : '4 4'}
              />
            ))}
            {ticks.map((tick) => (
              <SvgText
                key={`tick-${tick}`}
                x={VALUE_AXIS - 6}
                y={y(tick) + AXIS_FONT / 3}
                fontSize={AXIS_FONT}
                fill={theme.mutedForeground}
                textAnchor="end"
              >
                {tickFormat(tick)}
              </SvgText>
            ))}
            {area && points.length > 1 && <Path d={fill} fill={theme[color]} fillOpacity={0.2} />}
            {points.length > 1 && (
              <Path d={line} stroke={theme[color]} strokeWidth={2} fill="none" />
            )}
            {points.map((point, i) =>
              dots || i === selected || points.length === 1 ? (
                <Circle
                  key={i}
                  cx={x(i, width)}
                  cy={y(point.value)}
                  r={i === selected ? 4.5 : 3}
                  fill={theme[color]}
                />
              ) : null,
            )}
            {labelIndices(points.length, labelCount(width - VALUE_AXIS, points.length)).map((i) => {
              const anchor = points.length === 1 ? 'middle' : labelAnchor(i, points.length);
              return (
                <SvgText
                  key={`label-${i}`}
                  x={x(i, width)}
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
