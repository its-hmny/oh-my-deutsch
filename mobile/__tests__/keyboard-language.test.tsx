// Which keyboard each answer asks for, and that asking needs no native code.

import { render, screen } from '@testing-library/react-native';
import { Text } from 'react-native';

import { answerLanguage, course, translationTarget } from '@/lib/course';
import type { ExerciseGroup } from '@/lib/course/types';
import { drillLanguage } from '@/lib/drills';
import { KeyboardLanguage } from '@/modules/keyboard-language';

const groups = course.lessons.flatMap((lesson) =>
  lesson.exercises.map((group) => ({ lesson: lesson.id, group })),
);

describe('lesson answers', () => {
  test('every Übersetze heading names the language it translates into', () => {
    const translations = groups.filter(({ group }) => group.kind === 'uebersetze');
    expect(translations.length).toBeGreaterThan(0);
    const unnamed = translations
      .filter(({ group }) => translationTarget(group.instructions) === null)
      .map(({ lesson, group }) => `${lesson}: ${group.instructions}`);
    expect(unnamed).toEqual([]);
  });

  test('an Übersetze group takes its heading’s language', () => {
    expect(translationTarget('Translate into German')).toBe('de');
    expect(translationTarget('Translate into German (use the passive)')).toBe('de');
    expect(translationTarget('Translate into English')).toBe('en');
    expect(translationTarget('Translate')).toBeNull();
    const group = (kind: ExerciseGroup['kind'], instructions: string): ExerciseGroup => ({
      kind,
      instructions,
      text: null,
      items: [],
    });
    expect(answerLanguage(group('uebersetze', 'Translate into English'))).toBe('en');
    expect(answerLanguage(group('uebersetze', 'Translate into German'))).toBe('de');
  });

  test('the other exercises are answered in German, Lesen questions in English too', () => {
    const others = groups.filter(({ group }) => group.kind !== 'uebersetze');
    expect(others.some(({ group }) => group.kind === 'lesen')).toBe(true);
    for (const { group } of others) expect(answerLanguage(group)).toBe('de');
  });
});

test('drills ask for German forms and words, English meanings', () => {
  expect(drillLanguage('irregular_verbs')).toBe('de');
  expect(drillLanguage('vocabulary_en_de')).toBe('de');
  expect(drillLanguage('prefix_verbs')).toBe('en');
  expect(drillLanguage('vocabulary_de_en')).toBe('en');
});

test('without the native module, the wrapper is a plain view around its fields', async () => {
  await render(
    <KeyboardLanguage language="de">
      <Text>Answer</Text>
    </KeyboardLanguage>,
  );
  expect(screen.getByText('Answer')).toBeTruthy();
});
