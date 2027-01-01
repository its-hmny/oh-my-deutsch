import { useImperativeHandle, useRef, type Ref } from 'react';
import { type ReturnKeyTypeOptions, type TextInputInstance } from 'react-native';

import { Input } from '@/components/ui/input';
import type { Language } from '@/lib/language';
import { cn } from '@/lib/utils';
import { KeyboardLanguage } from '@/modules/keyboard-language';

/** What a screen can do with an {@link AnswerInput}. */
export type AnswerInputHandle = { focus: () => void };

type AnswerInputProps = {
  value: string;
  /** The answer's language: the keyboard opens in it. */
  language: Language;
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
 * capitals, no spell check, no smart insertion. The keyboard opens in the answer's language.
 */
export function AnswerInput({
  value,
  language,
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

  useImperativeHandle(ref, () => ({ focus: () => input.current?.focus() }), []);

  const change = (text: string) => {
    if (!checked) onChangeText(text);
  };

  return (
    <KeyboardLanguage language={language}>
      <Input
        ref={input}
        className={cn(
          'h-12 text-lg sm:h-12',
          checked && 'bg-muted dark:bg-muted',
          checked && (checked.correct ? 'border-success' : 'border-destructive'),
        )}
        value={value}
        onChangeText={change}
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
    </KeyboardLanguage>
  );
}
