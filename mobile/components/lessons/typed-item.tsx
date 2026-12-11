import { useRef, useState } from 'react';
import { Pressable, View, type ReturnKeyTypeOptions, type TextInputInstance } from 'react-native';

import { Inlines } from '@/components/lessons/blocks';
import { Status } from '@/components/lessons/status';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Text } from '@/components/ui/text';
import type { ExerciseKind, Item } from '@/lib/course';
import { gapCount, isCorrect, type Answer } from '@/lib/practice/lesson';
import { cn } from '@/lib/utils';

type TypedItem = Extract<Item, { type: 'typed' }>;

type TypedItemProps = {
  number: number;
  item: TypedItem;
  answer: Answer;
  kind: ExerciseKind;
  /** What was typed before the field was last shown. */
  text: string;
  onChangeText: (text: string) => void;
  /** `next` while another open field follows in the group, `done` for the last. */
  returnKeyType: ReturnKeyTypeOptions;
  inputRef: (input: TextInputInstance | null) => void;
  onCheck: (text: string) => void;
  onOverride: () => void;
  onFocus: () => void;
};

/** Letters a keyboard without a German layout hides behind a long press. */
const UMLAUTS = ['ä', 'ö', 'ü', 'ß', 'Ä', 'Ö', 'Ü'];

/**
 * A typed item: its prompt and hint, the answer field with a Check button, and once checked its
 * verdict, with "I was right" and the right answer after a miss. A `Konjugiere` item is one row,
 * the person then the field; an `Ordne` item's words can be tapped into the field.
 */
export function TypedExercise({
  number,
  item,
  answer,
  kind,
  text: initialText,
  onChangeText,
  returnKeyType,
  inputRef,
  onCheck,
  onOverride,
  onFocus,
}: TypedItemProps) {
  const [text, setTextState] = useState(initialText);
  const setText = (text: string) => {
    setTextState(text);
    onChangeText(text);
  };
  const [focused, setFocused] = useState(false);
  const selection = useRef({ start: 0, end: 0 });
  const input = useRef<TextInputInstance | null>(null);
  const answered = answer.type !== 'open';

  /** Puts `insert` where the cursor is, replacing any selection. */
  const insert = (insert: string) => {
    const { start, end } = selection.current;
    const next = text.slice(0, start) + insert + text.slice(end);
    const cursor = start + insert.length;
    setText(next);
    selection.current = { start: cursor, end: cursor };
    requestAnimationFrame(() => input.current?.setSelection(cursor, cursor));
  };

  const placeholder =
    kind === 'luecke' && gapCount(item) > 1 ? 'Answers, separated by commas' : 'Your answer';

  const field = (
    <View className="flex-row items-center gap-2">
      <Input
        ref={(ref: TextInputInstance | null) => {
          input.current = ref;
          inputRef(ref);
        }}
        className={cn(
          'flex-1',
          // A checked answer stays readable, framed in its verdict's colour.
          answered && 'bg-muted opacity-100 dark:bg-muted',
          answered && (isCorrect({ item, answer }) ? 'border-success' : 'border-destructive'),
        )}
        value={text}
        onChangeText={setText}
        onSelectionChange={(event) => (selection.current = event.nativeEvent.selection)}
        onFocus={() => {
          setFocused(true);
          onFocus();
        }}
        onBlur={() => setFocused(false)}
        editable={!answered}
        placeholder={placeholder}
        // Answers are German; the phone's own corrections would change them.
        autoCorrect={false}
        autoCapitalize="none"
        autoComplete="off"
        spellCheck={false}
        smartInsertDelete={false}
        textContentType="none"
        returnKeyType={returnKeyType}
        submitBehavior="submit"
        onSubmitEditing={() => onCheck(text)}
        aria-label={`Answer ${number}`}
      />
      {!answered && (
        <Button variant="outline" onPress={() => onCheck(text)}>
          <Text>Check</Text>
        </Button>
      )}
    </View>
  );

  const keys = focused && !answered && (
    <View className="flex-row flex-wrap gap-1.5">
      {UMLAUTS.map((letter) => (
        <Key key={letter} label={letter} onPress={() => insert(letter)} />
      ))}
    </View>
  );

  const words = kind === 'ordne' && !answered && (
    <View className="flex-row flex-wrap gap-1.5">
      {item.prompt.split(' / ').map((word, index) => (
        <Key
          key={index}
          label={word}
          onPress={() => {
            setText(text.trim() === '' ? word : `${text.trimEnd()} ${word}`);
            input.current?.focus();
          }}
        />
      ))}
    </View>
  );

  const verdict = <Verdict answer={answer} accepted={item.accepted} onOverride={onOverride} />;

  if (kind === 'konjugiere') {
    return (
      <View className="gap-2">
        <View className="flex-row items-center gap-3">
          <Text className="w-24 font-medium">{item.prompt}</Text>
          <View className="flex-1">{field}</View>
        </View>
        {keys}
        {verdict}
      </View>
    );
  }

  return (
    <View className="flex-row gap-2">
      <Text className="w-6 leading-7 text-muted-foreground">{number}.</Text>
      <View className="min-w-0 flex-1 gap-2">
        <Text className="leading-7">
          {item.prompt}
          {item.hint && (
            <Text className="text-sm text-muted-foreground">
              {' ('}
              <Inlines content={item.hint} />)
            </Text>
          )}
        </Text>
        {words}
        {field}
        {keys}
        {verdict}
      </View>
    </View>
  );
}

function Key({ label, onPress }: { label: string; onPress: () => void }) {
  return (
    <Pressable
      onPress={onPress}
      role="button"
      aria-label={`Insert ${label}`}
      className="min-h-9 min-w-9 items-center justify-center rounded-md border border-border bg-muted px-2.5 active:bg-accent"
    >
      <Text className="text-base">{label}</Text>
    </Pressable>
  );
}

/** A checked answer's verdict; after a miss, "I was right" and the right answer. */
function Verdict({
  answer,
  accepted,
  onOverride,
}: {
  answer: Answer;
  accepted: string[];
  onOverride: () => void;
}) {
  if (answer.type !== 'typed') return null;
  if (answer.verdict === 'correct') return <Status correct label="Correct" />;
  if (answer.overridden) return <Status correct label="Counted as correct" />;
  return (
    <View className="gap-2">
      <View className="flex-row flex-wrap items-center gap-3">
        <Status correct={false} label="Wrong" />
        <Button variant="outline" size="sm" onPress={onOverride}>
          <Text>I was right</Text>
        </Button>
      </View>
      <Text className="text-sm">
        <Text className="text-sm text-muted-foreground">Answer: </Text>
        {accepted.join(' / ')}
      </Text>
    </View>
  );
}
