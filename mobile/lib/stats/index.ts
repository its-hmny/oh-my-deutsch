// The numbers behind the Progress tab: a port of the desktop's desktop/src/stats/. The reports
// read the store once and return what a tab shows, so the screens only lay it out. Both apps run
// the cases in helpers/parity/stats.json. See docs/design/stats.md.

export { statsContent, type StatsContent } from './content';
export { drillReport, itemCount, type Detail, type DrillReport, type Trouble } from './drill';
export { lessonsReport, type LessonsReport } from './lessons';
export { overview, type Overview } from './overview';
export {
  dateLabel,
  daysAgo,
  DEFAULT_RANGE,
  Period,
  rangeLabel,
  RANGES,
  type Bucket,
  type Range,
} from './period';
export {
  formatPercent,
  isReliable,
  MIN_ANSWERS,
  percent,
  roundHalfEven,
  type Category,
  type Tally,
} from './tally';
