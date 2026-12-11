import { View } from 'react-native';

import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

/** A column of a {@link Table}: its heading, and whether it holds numbers (right-aligned). */
export type Column = {
  title: string;
  /** A fixed width in points; without one, the column takes the room left. */
  width?: number;
  numeric?: boolean;
};

type TableProps = {
  columns: readonly Column[];
  /** One string per column. */
  rows: readonly (readonly string[])[];
};

/** A small read-only table, like the desktop's: a header row, then one row per entry. */
export function Table({ columns, rows }: TableProps) {
  const cell = (column: Column) =>
    cn(column.width === undefined && 'min-w-0 flex-1', column.numeric && 'text-right');
  const style = (column: Column) =>
    column.width === undefined ? undefined : { width: column.width };
  return (
    <View role="table">
      <View role="row" className="flex-row gap-3 border-b border-border pb-2">
        {columns.map((column) => (
          <Text
            key={column.title}
            role="columnheader"
            className={cn('text-sm text-muted-foreground', cell(column))}
            style={style(column)}
          >
            {column.title}
          </Text>
        ))}
      </View>
      {rows.map((row, ix) => (
        <View key={ix} role="row" className="flex-row gap-3 border-b border-border py-2">
          {columns.map((column, i) => (
            <Text
              key={column.title}
              role="cell"
              className={cn('text-sm', cell(column))}
              style={style(column)}
            >
              {row[i]}
            </Text>
          ))}
        </View>
      ))}
    </View>
  );
}
