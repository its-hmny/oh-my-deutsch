import { Lightbulb } from 'lucide-react-native';
import { memo } from 'react';
import { View } from 'react-native';

import { Inlines } from '@/components/lessons/inlines';
import { Table } from '@/components/lessons/table';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import type { Block } from '@/lib/course';
import { cn } from '@/lib/utils';

export { Inlines, plainText } from '@/components/lessons/inlines';

/** Fails to compile when a `switch` misses a case of the course's types. */
function unreachable(value: never): never {
  throw new Error(`Unknown content node: ${JSON.stringify(value)}`);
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

/** One block; memoized, since a lesson's blocks never change once parsed. */
export const BlockNode = memo(function BlockNode({
  block,
  first,
}: {
  block: Block;
  first: boolean;
}) {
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
});
