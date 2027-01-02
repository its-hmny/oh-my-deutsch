import { memo, useCallback, useMemo } from 'react';
import { FlatList, useWindowDimensions, View, type ListRenderItem } from 'react-native';

import { BlockNode, plainText } from '@/components/lessons/blocks';
import { Table, type TablePart } from '@/components/lessons/table';
import { Footer } from '@/components/footer';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import {
  groupCount,
  itemCount,
  kindLabel,
  type Block,
  type Inline,
  type Lesson,
} from '@/lib/course';

/**
 * A row of the reader: the lesson's header, then each top-level block of its body, with a long
 * table split into parts of a few rows. `height` is a rough guess, in points.
 */
type Row = { key: string; height: number } & (
  | { type: 'header' }
  | { type: 'block'; block: Block; index: number }
  | { type: 'table'; block: Extract<Block, { type: 'table' }>; index: number; part: TablePart }
);

/**
 * What the learner reads before the exercises, with the button that starts them.
 *
 * The body is a list of its top-level blocks, and of a few table rows at a time, so opening a
 * lesson builds only what fills its first screen: a lesson is hundreds of native views, and
 * building them all at once held the screen for seconds on a phone. The list adds the rest a few
 * rows at a time right after, and keeps them unless the reader is many screens away.
 */
export function Reader({
  lesson,
  inProgress,
  onStart,
}: {
  lesson: Lesson;
  /** A run was started and hasn't reached its summary: the button continues it. */
  inProgress: boolean;
  onStart: () => void;
}) {
  const groups = groupCount(lesson);
  const { height, width } = useWindowDimensions();
  const rows = useMemo(() => readerRows(lesson.body, width - 32), [lesson, width]);
  const first = useMemo(() => firstScreen(rows, height), [rows, height]);
  const renderRow: ListRenderItem<Row> = useCallback(
    ({ item }) => <ReaderRow row={item} lesson={lesson} />,
    [lesson],
  );
  return (
    <View className="flex-1">
      <FlatList
        data={rows}
        keyExtractor={rowKey}
        renderItem={renderRow}
        contentContainerClassName="p-4 pb-10"
        initialNumToRender={first}
        // Small batches, so the screen can draw between them.
        maxToRenderPerBatch={3}
      />
      {groups > 0 && (
        <Footer>
          <Text variant="muted" className="shrink">
            {itemCount(lesson)} exercises in {groups} groups
          </Text>
          <Button onPress={onStart}>
            <Text>{inProgress ? 'Continue exercises' : 'Start exercises'}</Text>
          </Button>
        </Footer>
      )}
    </View>
  );
}

/** Rough heights in points, to fill the first screen without building much past it. */
const LINE = 28;
const TABLE_ROW = 44;
const HEADER = 140;
/** Table rows per part of a long table. */
const TABLE_PART = 4;

/** The reader's rows for a body `width` points wide. */
function readerRows(body: Block[], width: number): Row[] {
  const rows: Row[] = [{ key: 'header', type: 'header', height: HEADER }];
  body.forEach((block, index) => {
    if (block.type !== 'table') {
      rows.push({
        key: String(index),
        type: 'block',
        block,
        index,
        height: blockHeight(block, width),
      });
      return;
    }
    for (let from = 0; from < Math.max(1, block.rows.length); from += TABLE_PART) {
      const to = Math.min(from + TABLE_PART, block.rows.length);
      const part = { from, to };
      rows.push({
        key: `${index}.${from}`,
        type: 'table',
        block,
        index,
        part,
        height: (to - from + (from === 0 ? 1 : 0)) * TABLE_ROW,
      });
    }
  });
  return rows;
}

/** How many rows fill a bit more than a screen `height` points tall. */
function firstScreen(rows: Row[], height: number): number {
  let used = 0;
  let count = 0;
  while (count < rows.length && used < height * 1.1) {
    used += rows[count]!.height + 16;
    count += 1;
  }
  return Math.max(2, count);
}

/** A guess at a block's height `width` points wide: lines of about 8 points a character. */
function blockHeight(block: Block, width: number): number {
  const lines = (content: Inline[]) =>
    Math.max(1, Math.ceil((plainText(content).length * 8) / width));
  const all = (blocks: Block[]) =>
    blocks.reduce((sum, inner) => sum + blockHeight(inner, width), 0);
  switch (block.type) {
    case 'heading':
      return 48;
    case 'paragraph':
      return lines(block.content) * LINE;
    case 'list':
      return block.items.reduce((sum, item) => sum + all(item) + 8, 0);
    case 'table':
      return (block.rows.length + 1) * TABLE_ROW;
    case 'tip':
    case 'quote':
      return all(block.content) + 64;
  }
}

const rowKey = (row: Row) => row.key;

/**
 * A row, with the spacing the body had as one column: `gap-6` after the header, `gap-4` between
 * blocks, and none between the parts of a table.
 */
const ReaderRow = memo(function ReaderRow({ row, lesson }: { row: Row; lesson: Lesson }) {
  switch (row.type) {
    case 'header':
      return (
        <View className="pb-6">
          <LessonHeader lesson={lesson} />
        </View>
      );
    case 'block':
      return (
        <View className={row.index > 0 ? 'pt-4' : undefined}>
          <BlockNode block={row.block} first={row.index === 0} />
        </View>
      );
    case 'table':
      return (
        <View className={row.index > 0 && row.part.from === 0 ? 'pt-4' : undefined}>
          <Table header={row.block.header} rows={row.block.rows} part={row.part} />
        </View>
      );
  }
});

export function LessonHeader({ lesson }: { lesson: Lesson }) {
  return (
    <View className="gap-2">
      <Text role="heading" aria-level={1} className="text-2xl font-semibold">
        {lesson.title}
      </Text>
      <View className="flex-row gap-2">
        <Badge variant="secondary">
          <Text>{lesson.level}</Text>
        </Badge>
        <Badge variant="outline">
          <Text>{kindLabel(lesson.kind)}</Text>
        </Badge>
      </View>
      <Text variant="muted" className="text-[15px] leading-6">
        {lesson.summary}
      </Text>
    </View>
  );
}
