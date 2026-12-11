import { useImperativeHandle, useRef, useState, type Ref } from 'react';
import { View, type ReturnKeyTypeOptions, type TextInputInstance } from 'react-native';

import { Input } from '@/components/ui/input';
import { UmlautKeys } from '@/components/umlaut-keys';
import { cn } from '@/lib/utils';

/** What a screen can do with an {@link AnswerInput}. */
export type AnswerInputHandle = { focus: () => void };

type AnswerInputProps = {
  value: string;
  onChangeText: (text: string) => void;
  /** The return key was pressed. */
  onSubmit: () => void;
  returnKeyType: ReturnKeyTypeOptions;
  /**
   * The answer was checked: the field keeps its text and its focus, so the keyboard stays up
   * and the return key can go on, but typing no longer changes it. It's framed in the verdict's
   * colour, `correct` when it was right.
   */
  checked?: { correct: boolean } | null;
  placeholder?: string;
  autoFocus?: boolean;
  'aria-label': string;
  ref?: Ref<AnswerInputHandle>;
};

/**
 * A typed German or English answer, as the phone shouldn't change it: no autocorrect, no
 * capitals, no spell check, no smart insertion. While it's focused, keys under it type the
 * umlauts and ß.
 */
export function AnswerInput({
  value,
  onChangeText,
  onSubmit,
  returnKeyType,
  checked = null,
  placeholder,
  autoFocus,
  'aria-label': label,
  ref,
}: AnswerInputProps) {
  const input = useRef<TextInputInstance | null>(null);
  const selection = useRef({ start: 0, end: 0 });
  const [focused, setFocused] = useState(false);

  useImperativeHandle(ref, () => ({ focus: () => input.current?.focus() }), []);

  const change = (text: string) => {
    if (!checked) onChangeText(text);
  };

  /** Puts `insert` where the cursor is, replacing any selection. */
  const insert = (insert: string) => {
    const { start, end } = selection.current;
    const cursor = start + insert.length;
    change(value.slice(0, start) + insert + value.slice(end));
    selection.current = { start: cursor, end: cursor };
    requestAnimationFrame(() => input.current?.setSelection(cursor, cursor));
  };

  return (
    <View className="gap-2">
      <Input
        ref={input}
        className={cn(
          'h-12 text-lg sm:h-12',
          checked && 'bg-muted dark:bg-muted',
          checked && (checked.correct ? 'border-success' : 'border-destructive'),
        )}
        value={value}
        onChangeText={change}
        onSelectionChange={(event) => (selection.current = event.nativeEvent.selection)}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
        placeholder={placeholder}
        autoFocus={autoFocus}
        // Answers are typed as meant; the phone's own corrections would change them.
        autoCorrect={false}
        autoCapitalize="none"
        autoComplete="off"
        spellCheck={false}
        smartInsertDelete={false}
        textContentType="none"
        returnKeyType={returnKeyType}
        // Keep the keyboard up after the return key: it checks, then goes on.
        submitBehavior="submit"
        onSubmitEditing={onSubmit}
        aria-label={label}
      />
      {focused && !checked && <UmlautKeys onInsert={insert} />}
    </View>
  );
}
