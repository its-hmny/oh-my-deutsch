import { useState } from 'react';
import { useWindowDimensions, View } from 'react-native';

import { Inlines, plainText } from '@/components/lessons/inlines';
import { Text } from '@/components/ui/text';
import type { Inline } from '@/lib/course';

/**
 * How wide a character is, in ems, in the system font: the widest of San Francisco at 13 and 15
 * points (Roboto is narrower). Anything not listed (arrows, symbols) counts as `WIDE`.
 */
const GLYPHS: [chars: string, em: number][] = [
  ['ijlI', 0.25],
  [".,:;'·/!|\\", 0.31],
  ['ftr()²', 0.38],
  ['1-"„“?`', 0.51],
  ['acksvxyzäJ', 0.555],
  ['ehnouéöüEFL–', 0.59],
  ['bdgpqß0123456789+=€−PST', 0.64],
  ['ABKRVXYZÄ', 0.675],
  ['CDGHNOQUÖÜw&', 0.77],
  ['mM%—…', 0.87],
  ['W', 0.97],
];
const EM = new Map(GLYPHS.flatMap(([chars, em]) => [...chars].map((char) => [char, em] as const)));
const WIDE = 0.92;
/** Emoji are wider still. */
const EMOJI = 1.3;
/** Semibold text is this much wider than regular. */
const BOLD = 1.1;

const ems = (char: string) => EM.get(char) ?? (char.codePointAt(0)! > 0xffff ? EMOJI : WIDE);

/** A size of table text: the grid's usual one, and a smaller one for tables that need it. */
export type TableType = { font: number; leading: number; padding: number; min: number };
export const REGULAR: TableType = { font: 15, leading: 24, padding: 24, min: 64 };
export const COMPACT: TableType = { font: 13, leading: 20, padding: 16, min: 40 };
const MAX_COLUMN = 220;

/** Each character of `content`, and whether it's set in semibold. */
function characters(content: Inline[], bold: boolean): [char: string, bold: boolean][] {
  return content.flatMap((inline): [string, boolean][] => {
    if (typeof inline === 'string') return [...inline].map((char) => [char, bold]);
    switch (inline.type) {
      case 'strong':
        return characters(inline.content, true);
      case 'emphasis':
        return characters(inline.content, bold);
      case 'break':
        return [['\n', bold]];
    }
  });
}

/**
 * The widths, in ems, of the pieces of a cell that a line can't break inside: its lines, or with
 * `words`, its words. A line breaks at spaces, and after a hyphen inside a word (`E-Mail`), but
 * not after a slash (`der/die/das`).
 */
export function pieceEms(content: Inline[], bold: boolean, words: boolean): number[] {
  const pieces: number[] = [];
  let width = 0;
  let previous = ' ';
  for (const [char, semibold] of characters(content, bold)) {
    if (char === '\n' || (words && /\s/.test(char))) {
      pieces.push(width);
      width = 0;
    } else {
      width += ems(char) * (semibold ? BOLD : 1);
      if (words && char === '-' && /\p{L}/u.test(previous)) {
        pieces.push(width);
        width = 0;
      }
    }
    previous = char;
  }
  pieces.push(width);
  return pieces;
}

type Column = { natural: number; floor: number };

/** {@link measure}'s answers, by table (its rows) and type: a lesson's tables never change. */
const MEASURED = new WeakMap<Inline[][][], Map<TableType, Column[]>>();

/** Each column's natural width (its longest line) and floor (its longest word), in points. */
function measure(header: Inline[][], rows: Inline[][][], type: TableType): Column[] {
  let byType = MEASURED.get(rows);
  if (!byType) MEASURED.set(rows, (byType = new Map()));
  let columns = byType.get(type);
  if (!columns) byType.set(type, (columns = measureColumns(header, rows, type)));
  return columns;
}

function measureColumns(header: Inline[][], rows: Inline[][][], type: TableType): Column[] {
  return header.map((_, column) => {
    const cells = [
      { content: header[column] ?? [], bold: true },
      ...rows.map((row) => ({ content: row[column] ?? [], bold: false })),
    ];
    const longest = (words: boolean) =>
      type.font *
      Math.max(0, ...cells.flatMap(({ content, bold }) => pieceEms(content, bold, words)));
    const natural = Math.min(MAX_COLUMN, Math.max(type.min, longest(false) + type.padding));
    const floor = Math.max(type.min, longest(true) + type.padding);
    return { natural, floor: Math.min(natural, floor) };
  });
}

const sum = (widths: number[]) => widths.reduce((total, width) => total + width, 0);

/**
 * Each column's width for a table `available` points wide, or `undefined` when it can't fit.
 * A column's natural width fits its longest line, capped so long text wraps; columns that fit
 * grow to fill the width. When they don't fit, the columns shrink towards their longest word, so
 * text wraps between words. A table whose longest words alone are wider than `available` doesn't
 * fit: its words would break in the middle.
 */
export function columnWidths(
  header: Inline[][],
  rows: Inline[][][],
  available: number,
  type: TableType = REGULAR,
): number[] | undefined {
  const columns = measure(header, rows, type);
  const natural = sum(columns.map((column) => column.natural));
  const floor = sum(columns.map((column) => column.floor));
  if (natural <= available) {
    return columns.map((column) => (column.natural * available) / natural);
  }
  if (floor > available) return undefined;
  const share = (available - floor) / (natural - floor);
  return columns.map(({ natural, floor }) => floor + (natural - floor) * share);
}

/**
 * How a table is drawn `available` points wide: as a grid at the usual size when it fits, a grid
 * in smaller type when only that fits, and otherwise as cards, one per row, so no column is ever
 * off the screen.
 */
export type TableLayout = { kind: 'grid'; type: TableType; widths: number[] } | { kind: 'cards' };

export function tableLayout(
  header: Inline[][],
  rows: Inline[][][],
  available: number,
): TableLayout {
  for (const type of [REGULAR, COMPACT]) {
    const widths = columnWidths(header, rows, available, type);
    if (widths) return { kind: 'grid', type, widths };
  }
  return { kind: 'cards' };
}

/** Rows `from` to `to` (exclusive) of a table, for a long table drawn in parts. */
export type TablePart = { from: number; to: number };

// The frame around a whole table, or around each part of one: together they draw the same frame.
const FRAME = 'overflow-hidden rounded-lg border border-border';
const FRAME_TOP = 'overflow-hidden rounded-t-lg border-x border-t border-border';
const FRAME_MIDDLE = 'overflow-hidden border-x border-border';
const FRAME_BOTTOM = 'overflow-hidden rounded-b-lg border-x border-b border-border';

/**
 * A lesson's table, laid out to the width of the text (see {@link tableLayout}). With `part`, only
 * those rows (and the header, in the first part), laid out as the whole table is: the reader draws
 * a long table a few rows at a time, so it builds only the rows near the screen.
 */
export function Table({
  header,
  rows,
  part,
}: {
  header: Inline[][];
  rows: Inline[][][];
  part?: TablePart;
}) {
  // Until the first layout, assume the reader's text width (the window less its padding): right
  // for a table at the top level, so it's laid out once.
  const windowWidth = useWindowDimensions().width;
  const [available, setAvailable] = useState(() => windowWidth - 32);
  // The frame's border takes a point on each side.
  const layout = tableLayout(header, rows, available - 2);
  const { from, to } = part ?? { from: 0, to: rows.length };
  const top = from === 0;
  const bottom = to >= rows.length;
  return (
    <View
      className={top && bottom ? FRAME : top ? FRAME_TOP : bottom ? FRAME_BOTTOM : FRAME_MIDDLE}
      onLayout={(event) => setAvailable(event.nativeEvent.layout.width)}
    >
      {layout.kind === 'grid' ? (
        <Grid
          header={top ? header : null}
          rows={rows}
          from={from}
          to={to}
          type={layout.type}
          widths={layout.widths}
        />
      ) : (
        <Cards header={header} rows={rows} from={from} to={to} />
      )}
    </View>
  );
}

// A table has many cells: their classes are worked out once, not per cell.
const HEADER_ROW = 'flex-row bg-muted';
const ROW = 'flex-row border-b border-border';
const LAST_ROW = 'flex-row';

function Grid({
  header,
  rows,
  from,
  to,
  type,
  widths,
}: {
  /** `null` in a part after the first. */
  header: Inline[][] | null;
  rows: Inline[][][];
  from: number;
  to: number;
  type: TableType;
  widths: number[];
}) {
  const text = { fontSize: type.font, lineHeight: type.leading };
  const row = (cells: Inline[][], heading: boolean, key: string | number, last = false) => (
    <View key={key} className={heading ? HEADER_ROW : last ? LAST_ROW : ROW}>
      {widths.map((width, column) => (
        <View key={column} className="py-2" style={{ width, paddingHorizontal: type.padding / 2 }}>
          <Text className={heading ? 'font-semibold' : undefined} style={text}>
            <Inlines content={cells[column] ?? []} />
          </Text>
        </View>
      ))}
    </View>
  );
  return (
    <>
      {header && row(header, true, 'header')}
      {rows
        .slice(from, to)
        .map((cells, index) => row(cells, false, from + index, from + index === rows.length - 1))}
    </>
  );
}

/**
 * A row per card: its first cell as the title, then each other cell beside its column's header.
 * Empty cells are left out.
 */
function Cards({
  header,
  rows,
  from,
  to,
}: {
  header: Inline[][];
  rows: Inline[][][];
  from: number;
  to: number;
}) {
  return rows.slice(from, to).map((cells, i) => (
    <View
      key={from + i}
      className={
        from + i < rows.length - 1
          ? 'gap-1 border-b border-border px-3 py-2.5'
          : 'gap-1 px-3 py-2.5'
      }
    >
      <Text className="text-[15px] font-semibold leading-6">
        <Inlines content={cells[0] ?? []} />
      </Text>
      {cells.slice(1).map((cell, c) =>
        plainText(cell).trim() === '' ? null : (
          <View key={c} className="flex-row gap-3">
            <Text className="w-24 text-[13px] leading-6 text-muted-foreground">
              <Inlines content={header[c + 1] ?? []} />
            </Text>
            <Text className="min-w-0 flex-1 text-[15px] leading-6">
              <Inlines content={cell} />
            </Text>
          </View>
        ),
      )}
    </View>
  ));
}
