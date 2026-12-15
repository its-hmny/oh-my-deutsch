import { useState } from 'react';
import { View } from 'react-native';

import { Inlines, plainText } from '@/components/lessons/inlines';
import { Text } from '@/components/ui/text';
import type { Inline } from '@/lib/course';
import { cn } from '@/lib/utils';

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

/** Each column's natural width (its longest line) and floor (its longest word), in points. */
function measure(header: Inline[][], rows: Inline[][][], type: TableType) {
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

/** A lesson's table, laid out to the width of the text (see {@link tableLayout}). */
export function Table({ header, rows }: { header: Inline[][]; rows: Inline[][][] }) {
  // Until the first layout, assume a phone's text width.
  const [available, setAvailable] = useState(358);
  // The frame's border takes a point on each side.
  const layout = tableLayout(header, rows, available - 2);
  return (
    <View
      className="overflow-hidden rounded-lg border border-border"
      onLayout={(event) => setAvailable(event.nativeEvent.layout.width)}
    >
      {layout.kind === 'grid' ? (
        <Grid header={header} rows={rows} type={layout.type} widths={layout.widths} />
      ) : (
        <Cards header={header} rows={rows} />
      )}
    </View>
  );
}

function Grid({
  header,
  rows,
  type,
  widths,
}: {
  header: Inline[][];
  rows: Inline[][][];
  type: TableType;
  widths: number[];
}) {
  const text = { fontSize: type.font, lineHeight: type.leading };
  const row = (cells: Inline[][], heading: boolean, key: string | number, last = false) => (
    <View
      key={key}
      className={cn('flex-row', heading ? 'bg-muted' : !last && 'border-b border-border')}
    >
      {widths.map((width, column) => (
        <View key={column} className="py-2" style={{ width, paddingHorizontal: type.padding / 2 }}>
          <Text className={cn(heading && 'font-semibold')} style={text}>
            <Inlines content={cells[column] ?? []} />
          </Text>
        </View>
      ))}
    </View>
  );
  return (
    <>
      {row(header, true, 'header')}
      {rows.map((cells, index) => row(cells, false, index, index === rows.length - 1))}
    </>
  );
}

/**
 * A row per card: its first cell as the title, then each other cell beside its column's header.
 * Empty cells are left out.
 */
function Cards({ header, rows }: { header: Inline[][]; rows: Inline[][][] }) {
  return rows.map((cells, index) => (
    <View
      key={index}
      className={cn('gap-1 px-3 py-2.5', index < rows.length - 1 && 'border-b border-border')}
    >
      <Text className="text-[15px] font-semibold leading-6">
        <Inlines content={cells[0] ?? []} />
      </Text>
      {cells.slice(1).map((cell, i) =>
        plainText(cell).trim() === '' ? null : (
          <View key={i} className="flex-row gap-3">
            <Text className="w-24 text-[13px] leading-6 text-muted-foreground">
              <Inlines content={header[i + 1] ?? []} />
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
