import { Pressable, View } from 'react-native';

import { Text } from '@/components/ui/text';
import {
  CASE_LABELS,
  CASE_SHORT,
  CASES,
  cellId,
  GENDER_LABELS,
  GENDER_SHORT,
  GENDERS,
  sameCell,
  type Cell,
} from '@/lib/drills/cases';
import { cn } from '@/lib/utils';

/** What a cell shows after answering. */
type CellState = 'open' | 'right' | 'wrong' | 'slip' | 'near' | 'other';

/**
 * The cases drill's answer pad: cases down, genders across, each cell the cue's form there. One
 * tap answers. After answering (`picked` given), the right cell is green, the picked one red, or
 * amber for a slip; the right cell's row and column stay, and every other cell is dimmed.
 */
export function CaseGrid({
  formAt,
  expected,
  picked,
  slip,
  onPick,
}: {
  formAt: (cell: Cell) => string | null;
  expected: Cell;
  picked: Cell | null;
  slip: boolean;
  onPick: (cell: Cell) => void;
}) {
  const state = (cell: Cell): CellState => {
    if (!picked) return 'open';
    if (sameCell(cell, expected)) return 'right';
    if (sameCell(cell, picked)) return slip ? 'slip' : 'wrong';
    return cell.case === expected.case || cell.gender === expected.gender ? 'near' : 'other';
  };
  return (
    <View className="gap-2">
      <View className="flex-row gap-2">
        <View className="w-11" />
        {GENDERS.map((gender) => (
          <Text
            key={gender}
            aria-label={GENDER_LABELS[gender]}
            className="flex-1 text-center text-sm text-muted-foreground"
          >
            {GENDER_SHORT[gender]}
          </Text>
        ))}
      </View>
      {CASES.map((kase) => (
        <View key={kase} className="flex-row items-center gap-2">
          <Text
            aria-label={CASE_LABELS[kase]}
            className={cn(
              'w-11 text-sm text-muted-foreground',
              picked?.case === kase && 'font-semibold text-foreground',
            )}
          >
            {CASE_SHORT[kase]}
          </Text>
          {GENDERS.map((gender) => {
            const cell = { case: kase, gender };
            return (
              <GridCell
                key={cellId(cell)}
                cell={cell}
                form={formAt(cell)}
                state={state(cell)}
                onPress={() => onPick(cell)}
              />
            );
          })}
        </View>
      ))}
    </View>
  );
}

function GridCell({
  cell,
  form,
  state,
  onPress,
}: {
  cell: Cell;
  form: string | null;
  state: CellState;
  onPress: () => void;
}) {
  const disabled = state !== 'open' || form === null;
  return (
    <Pressable
      role="button"
      aria-label={`${form ?? 'no form'}, ${CASE_LABELS[cell.case]} ${GENDER_LABELS[cell.gender]}`}
      aria-disabled={disabled}
      disabled={disabled}
      onPress={onPress}
      className={cn(
        'h-14 flex-1 items-center justify-center rounded-lg border',
        state === 'open' &&
          (form === null
            ? 'border-border opacity-50'
            : 'border-border bg-background active:bg-accent dark:bg-input/30'),
        state === 'right' && 'border-success bg-success/20',
        state === 'wrong' && 'border-destructive bg-destructive/15',
        state === 'slip' && 'border-warning bg-warning/20',
        state === 'near' && 'border-border',
        state === 'other' && 'border-border opacity-40',
      )}
    >
      <Text
        className={cn(
          'text-lg font-medium',
          state === 'right' && 'text-success',
          state === 'wrong' && 'text-destructive',
        )}
      >
        {form ?? '–'}
      </Text>
    </Pressable>
  );
}
