import { BookOpen } from 'lucide-react-native';
import { useRef } from 'react';
import {
  Keyboard,
  ScrollView,
  View,
  type ScrollViewInstance,
  type TextInputInstance,
} from 'react-native';

import { Blocks } from '@/components/lessons/blocks';
import { ChoiceExercise, MatchingExercise } from '@/components/lessons/choices';
import { Footer } from '@/components/footer';
import { TypedExercise } from '@/components/lessons/typed-item';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { answerLanguage, exerciseName } from '@/lib/course';
import { isAnswered, isComplete, type Run } from '@/lib/practice/lesson';

type ExercisesProps = {
  run: Run;
  /** What's typed in each field of the run, by `"<group>-<item>"`, kept across pages. */
  texts: Map<string, string>;
  /** Runs `change` on the run, then re-renders. */
  update: (change: (run: Run) => void) => void;
  onCheck: (g: number, i: number, text: string) => void;
  onReading: () => void;
  onFinish: () => void;
};

/**
 * The current exercise group of a run, one page per group (key it by the group, so each page
 * starts at the top). Return in an answer field checks it
 * and moves to the next open field; the last one closes the keyboard.
 */
export function Exercises({ run, texts, update, onCheck, onReading, onFinish }: ExercisesProps) {
  const g = run.current;
  const group = run.group();
  const scroll = useRef<ScrollViewInstance>(null);
  const inputs = useRef(new Map<number, TextInputInstance>());
  /** Where each item sits in the page, to scroll a focused field into view. */
  const offsets = useRef({ items: 0, item: new Map<number, number>() });

  const instructions =
    group.group.kind === 'konjugiere'
      ? `Conjugate ${group.group.instructions}`
      : group.group.instructions;

  /** Focuses the first open item if it's an answer field; otherwise closes the keyboard. */
  const focusNextOpen = () => {
    const next = group.items.findIndex((item) => !isAnswered(item));
    const input = next >= 0 ? inputs.current.get(next) : undefined;
    if (input) input.focus();
    else Keyboard.dismiss();
  };

  const check = (i: number, text: string) => {
    onCheck(g, i, text);
    focusNextOpen();
  };

  const scrollTo = (i: number) => {
    const y = offsets.current.items + (offsets.current.item.get(i) ?? 0);
    scroll.current?.scrollTo({ y: Math.max(0, y - 24), animated: true });
  };

  /** Whether an open answer field follows item `i`, for the keyboard's return key. */
  const fieldAfter = (i: number) =>
    group.items.some((item, j) => j > i && item.item.type === 'typed' && !isAnswered(item));

  const answered = group.items.filter(isAnswered).length;
  const complete = isComplete(group);

  return (
    <View className="flex-1">
      <ScrollView
        ref={scroll}
        keyboardShouldPersistTaps="handled"
        contentContainerClassName="gap-6 p-4 pb-8"
      >
        <View className="gap-2">
          <View className="flex-row flex-wrap items-center gap-2">
            <Text variant="muted">
              Übungen · {g + 1} of {run.groups.length}
            </Text>
            {!run.scored && (
              <Badge variant="outline" className="border-warning">
                <Text>Practice round</Text>
              </Badge>
            )}
          </View>
          <View className="flex-row flex-wrap items-center gap-2">
            <Badge variant="secondary">
              <Text>{exerciseName(group.group.kind)}</Text>
            </Badge>
            <Text role="heading" aria-level={2} className="shrink text-xl font-semibold">
              {instructions}
            </Text>
          </View>
        </View>

        {group.group.text && (
          <View className="rounded-lg bg-muted p-4">
            <Blocks blocks={group.group.text} className="gap-3" />
          </View>
        )}

        {group.matching ? (
          <MatchingExercise
            group={group}
            onLeft={(index) => update((run) => run.selectLeft(g, index))}
            onRight={(index) => update((run) => run.selectRight(g, index))}
          />
        ) : (
          <View
            className="gap-6"
            onLayout={(event) => (offsets.current.items = event.nativeEvent.layout.y)}
          >
            {group.items.map((runItem, i) => {
              const { item, answer } = runItem;
              let exercise: React.ReactNode;
              switch (item.type) {
                case 'typed':
                  exercise = (
                    <TypedExercise
                      number={i + 1}
                      item={item}
                      answer={answer}
                      kind={group.group.kind}
                      language={answerLanguage(group.group)}
                      text={texts.get(`${g}-${i}`) ?? ''}
                      onChangeText={(text) => texts.set(`${g}-${i}`, text)}
                      returnKeyType={fieldAfter(i) ? 'next' : 'done'}
                      inputRef={(input) => {
                        if (input) inputs.current.set(i, input);
                        else inputs.current.delete(i);
                      }}
                      onCheck={(text) => check(i, text)}
                      onOverride={() => update((run) => run.overrideCorrect(g, i))}
                      onFocus={() => scrollTo(i)}
                    />
                  );
                  break;
                case 'choice':
                case 'trueFalse':
                  exercise = (
                    <ChoiceExercise
                      number={i + 1}
                      item={item}
                      answer={answer}
                      onPick={(option) => update((run) => run.pick(g, i, option))}
                    />
                  );
                  break;
                case 'pair':
                  throw new Error('Pairs are only in Zuordnen groups, which have a board.');
              }
              return (
                <View
                  key={i}
                  onLayout={(event) => offsets.current.item.set(i, event.nativeEvent.layout.y)}
                >
                  {exercise}
                </View>
              );
            })}
          </View>
        )}
      </ScrollView>

      <Footer>
        <Button variant="ghost" size="sm" onPress={onReading}>
          <Icon as={BookOpen} size={16} />
          <Text>Lesson</Text>
        </Button>
        <View className="flex-row items-center gap-2">
          <Text variant="muted">
            {answered} of {group.items.length}
          </Text>
          {g > 0 && (
            <Button variant="outline" onPress={() => update((run) => (run.current = g - 1))}>
              <Text>Previous</Text>
            </Button>
          )}
          <Button
            disabled={!complete}
            onPress={() => {
              if (run.isLastGroup()) onFinish();
              else update((run) => (run.current = g + 1));
            }}
          >
            <Text>{run.isLastGroup() ? 'Finish' : 'Next'}</Text>
          </Button>
        </View>
      </Footer>
    </View>
  );
}
