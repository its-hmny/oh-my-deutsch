import { Lightbulb } from 'lucide-react-native';
import { useState } from 'react';
import { Text as RNText, ScrollView, View } from 'react-native';

import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import type { Block, Inline } from '@/lib/course';
import { cn } from '@/lib/utils';

/** Fails to compile when a `switch` misses a case of the course's types. */
function unreachable(value: never): never {
  throw new Error(`Unknown content node: ${JSON.stringify(value)}`);
}

/**
 * Styled text, to put inside a `Text`. Its spans are React Native's own `Text`, so they keep the
 * size and colour of the text around them.
 */
export function Inlines({ content }: { content: Inline[] }) {
  return content.map((inline, index) => <InlineNode key={index} inline={inline} />);
}

function InlineNode({ inline }: { inline: Inline }) {
  if (typeof inline === 'string') return inline;
  switch (inline.type) {
    case 'emphasis':
      return (
        <RNText className="italic">
          <Inlines content={inline.content} />
        </RNText>
      );
    case 'strong':
      return (
        <RNText className="font-semibold">
          <Inlines content={inline.content} />
        </RNText>
      );
    case 'break':
      return '\n';
    default:
      return unreachable(inline);
  }
}

/** The text of inlines without their styling, e.g. to measure a table column. */
export function plainText(content: Inline[]): string {
  return content
    .map((inline) => {
      if (typeof inline === 'string') return inline;
      switch (inline.type) {
        case 'emphasis':
        case 'strong':
          return plainText(inline.content);
        case 'break':
          return '\n';
        default:
          return unreachable(inline);
      }
    })
    .join('');
}

/** Reading text: a lesson body, or a `Lesen` group's text. */
export function Blocks({ blocks, className }: { blocks: Block[]; className?: string }) {
  return (
    <View className={cn('gap-4', className)}>
      {blocks.map((block, index) => (
        <BlockNode key={index} block={block} first={index === 0} />
      ))}
    </View>
  );
}

const HEADINGS: Record<number, string> = {
  // The `##` sections: Explanation, Beispiele, Wortschatz.
  2: 'mt-4 border-b border-border pb-2 text-xl font-semibold',
  3: 'mt-2 text-lg font-semibold',
  4: 'text-base font-semibold',
};

function BlockNode({ block, first }: { block: Block; first: boolean }) {
  switch (block.type) {
    case 'heading':
      return (
        <Text
          role="heading"
          aria-level={block.level}
          className={cn(HEADINGS[block.level] ?? HEADINGS[4], first && 'mt-0')}
        >
          <Inlines content={block.content} />
        </Text>
      );
    case 'paragraph':
      return (
        <Text className="leading-7">
          <Inlines content={block.content} />
        </Text>
      );
    case 'list':
      return (
        <View className="gap-2">
          {block.items.map((item, index) => (
            <View key={index} className="flex-row gap-2">
              <Text className="min-w-5 leading-7 text-muted-foreground">
                {block.ordered ? `${index + 1}.` : '•'}
              </Text>
              <Blocks blocks={item} className="flex-1 gap-2" />
            </View>
          ))}
        </View>
      );
    case 'table':
      return <Table header={block.header} rows={block.rows} />;
    case 'tip':
      return (
        <View className="gap-2 rounded-lg border border-primary/30 bg-primary/5 p-4">
          <View className="flex-row items-center gap-2">
            <Icon as={Lightbulb} size={16} className="text-primary" />
            <Text className="text-sm font-semibold text-primary">Tipp</Text>
          </View>
          <Blocks blocks={block.content} className="gap-3" />
        </View>
      );
    case 'quote':
      return (
        <View className="rounded-r-lg border-l-4 border-border bg-muted/50 py-3 pl-4 pr-3">
          <Blocks blocks={block.content} className="gap-3" />
        </View>
      );
    default:
      return unreachable(block);
  }
}

/** Roughly how wide a character of table text is, in points. */
const CHAR_WIDTH = 7.5;
const CELL_PADDING = 24;
const MIN_COLUMN = 64;
const MAX_COLUMN = 220;

const textWidth = (chars: number) => chars * CHAR_WIDTH + CELL_PADDING;

/**
 * Each column's width for a table `available` points wide. A column's natural width fits its
 * longest line, capped so long text wraps; columns that fit grow to fill the width. When they
 * don't fit, the columns shrink towards their longest word, so text wraps between words and the
 * table fits the screen. Only a table that can't fit that way (ten columns of pronouns) is wider
 * than `available`, and scrolls.
 */
export function columnWidths(header: Inline[][], rows: Inline[][][], available: number): number[] {
  const columns = header.map((_, column) => {
    const text = [header[column] ?? [], ...rows.map((row) => row[column] ?? [])].map(plainText);
    const longest = (parts: string[]) => Math.max(0, ...parts.map((part) => part.length));
    const natural = Math.min(
      MAX_COLUMN,
      Math.max(MIN_COLUMN, textWidth(longest(text.flatMap((cell) => cell.split('\n'))))),
    );
    const word = Math.max(
      MIN_COLUMN,
      textWidth(longest(text.flatMap((cell) => cell.split(/\s+/)))),
    );
    return { natural, floor: Math.min(natural, word) };
  });
  const sum = (widths: number[]) => widths.reduce((total, width) => total + width, 0);
  const natural = sum(columns.map((column) => column.natural));
  const floor = sum(columns.map((column) => column.floor));
  if (natural <= available) {
    return columns.map((column) => (column.natural * available) / natural);
  }
  if (floor >= available) return columns.map((column) => column.floor);
  const share = (available - floor) / (natural - floor);
  return columns.map(({ natural, floor }) => floor + (natural - floor) * share);
}

/**
 * A table fits the width of the text when its columns can wrap to it; otherwise it scrolls
 * sideways. Its columns have fixed widths, so every row lines up.
 */
function Table({ header, rows }: { header: Inline[][]; rows: Inline[][][] }) {
  // Until the first layout, assume a phone's text width.
  const [available, setAvailable] = useState(358);
  const widths = columnWidths(header, rows, available - 2);
  const row = (cells: Inline[][], heading: boolean, key: string | number, last = false) => (
    <View
      key={key}
      className={cn('flex-row', heading ? 'bg-muted' : !last && 'border-b border-border')}
    >
      {widths.map((width, column) => (
        <View key={column} className="px-3 py-2" style={{ width }}>
          <Text className={cn('text-[15px] leading-6', heading && 'font-semibold')}>
            <Inlines content={cells[column] ?? []} />
          </Text>
        </View>
      ))}
    </View>
  );
  return (
    <ScrollView
      horizontal
      showsHorizontalScrollIndicator
      onLayout={(event) => setAvailable(event.nativeEvent.layout.width)}
    >
      <View className="overflow-hidden rounded-lg border border-border">
        {row(header, true, 'header')}
        {rows.map((cells, index) => row(cells, false, index, index === rows.length - 1))}
      </View>
    </ScrollView>
  );
}
