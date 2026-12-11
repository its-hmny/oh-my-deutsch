// The time ranges Progress offers and how they're cut into chart buckets, as the desktop's
// desktop/src/stats/mod.rs has them. Days are the store's local days, numbered from 1970-01-01.

/** The time range picked in Progress. */
export type Range = 'week' | 'month' | 'quarter' | 'all';

/** Every range, in the selector's order. */
export const RANGES: readonly Range[] = ['week', 'month', 'quarter', 'all'];

/** The range Progress opens on. */
export const DEFAULT_RANGE: Range = 'month';

const RANGE_LABELS: Readonly<Record<Range, string>> = {
  week: '7 days',
  month: '30 days',
  quarter: '90 days',
  all: 'All',
};

export function rangeLabel(range: Range): string {
  return RANGE_LABELS[range];
}

const RANGE_DAYS: Readonly<Record<Range, number | null>> = {
  week: 7,
  month: 30,
  quarter: 90,
  all: null,
};

/** How a period is split into chart buckets. */
type Unit = 'day' | 'week' | 'month';

/** One bar or point of a chart over a {@link Period}. */
export type Bucket = {
  /** Short axis label, e.g. `"Nov 3"`. */
  label: string;
  /** Longer title, e.g. `"Mon, Nov 3"` or `"Nov 3 – Nov 9"`. */
  title: string;
};

/** The local days a {@link Range} covers, ending today, and how they're bucketed. */
export class Period {
  private constructor(
    /** First day, inclusive. */
    readonly from: number,
    /** Last day (today), inclusive. */
    readonly to: number,
    readonly unit: Unit,
  ) {}

  /** `firstDay` is the first day with any practice; it bounds the `all` range. */
  static of(range: Range, today: number, firstDay: number | null): Period {
    const days = RANGE_DAYS[range];
    if (days !== null) return new Period(today - days + 1, today, days <= 31 ? 'day' : 'week');
    const from = Math.min(firstDay ?? today, today);
    const span = today - from + 1;
    return new Period(from, today, span <= 31 ? 'day' : span <= 182 ? 'week' : 'month');
  }

  /** The buckets from the first to today. */
  buckets(): Bucket[] {
    switch (this.unit) {
      case 'day': {
        const buckets: Bucket[] = [];
        for (let day = this.from; day <= this.to; day++) {
          buckets.push({ label: dayLabel(day), title: `${weekday(day)}, ${dayLabel(day)}` });
        }
        return buckets;
      }
      case 'week': {
        const count = this.weekCount();
        return Array.from({ length: count }, (_, i) => {
          const end = this.to - 7 * (count - 1 - i);
          const start = Math.max(end - 6, this.from);
          return { label: dayLabel(start), title: `${dayLabel(start)} – ${dayLabel(end)}` };
        });
      }
      case 'month': {
        const buckets: Bucket[] = [];
        for (let index = monthIndex(this.from); index <= monthIndex(this.to); index++) {
          const year = Math.floor(index / 12);
          const month = index - year * 12;
          buckets.push({
            label: `${MONTHS[month]} ${year}`,
            title: `${MONTH_NAMES[month]} ${year}`,
          });
        }
        return buckets;
      }
    }
  }

  /** Index into {@link buckets} of a day, or `null` outside the period. */
  bucketOf(day: number): number | null {
    if (day < this.from || day > this.to) return null;
    switch (this.unit) {
      case 'day':
        return day - this.from;
      case 'week':
        return this.weekCount() - 1 - Math.floor((this.to - day) / 7);
      case 'month':
        return monthIndex(day) - monthIndex(this.from);
    }
  }

  /** Weeks end on `to`, so the last bucket is always a full week ending today. */
  private weekCount(): number {
    return Math.floor((this.to - this.from) / 7) + 1;
  }
}

/** `"today"`, `"yesterday"` or `"N days ago"`. */
export function daysAgo(today: number, day: number): string {
  const days = today - day;
  if (days <= 0) return 'today';
  if (days === 1) return 'yesterday';
  return `${days} days ago`;
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const MONTH_NAMES = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

/** Floored division and modulo, as Rust's `div_euclid` and `rem_euclid` for a positive divisor. */
const div = (a: number, b: number) => Math.floor(a / b);
const mod = (a: number, b: number) => a - b * Math.floor(a / b);

/**
 * `[year, month 1–12, day 1–31]` of a day numbered from 1970-01-01 (Howard Hinnant's
 * `civil_from_days`).
 */
export function civil(day: number): [year: number, month: number, day: number] {
  const z = day + 719_468;
  const era = div(z, 146_097);
  const doe = mod(z, 146_097);
  const yoe = div(doe - div(doe, 1460) + div(doe, 36_524) - div(doe, 146_096), 365);
  const doy = doe - (365 * yoe + div(yoe, 4) - div(yoe, 100));
  const mp = div(5 * doy + 2, 153);
  const d = doy - div(153 * mp + 2, 5) + 1;
  const m = mp < 10 ? mp + 3 : mp - 9;
  return [yoe + era * 400 + (m <= 2 ? 1 : 0), m, d];
}

/** Months since year 0, for month buckets. */
function monthIndex(day: number): number {
  const [year, month] = civil(day);
  return year * 12 + month - 1;
}

/** `"Nov 3"`. */
export function dayLabel(day: number): string {
  const [, month, d] = civil(day);
  return `${MONTHS[month - 1]} ${d}`;
}

/** `"December 3, 2026"`. */
export function dateLabel(day: number): string {
  const [year, month, d] = civil(day);
  return `${MONTH_NAMES[month - 1] ?? '?'} ${d}, ${year}`;
}

/** `"Mon"`. */
export function weekday(day: number): string {
  // 1970-01-01 was a Thursday.
  return ['Thu', 'Fri', 'Sat', 'Sun', 'Mon', 'Tue', 'Wed'][mod(day, 7)]!;
}
