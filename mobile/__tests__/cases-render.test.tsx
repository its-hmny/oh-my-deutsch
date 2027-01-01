// The cases drill's screen (components/drills/cases-session.tsx): the sentence and the grid, then
// a right answer, a wrong one and a slip, each with its feedback.

import { fireEvent, render, screen } from '@testing-library/react-native';

import { CasesSession } from '@/components/drills/cases-session';
import type { DrillSession } from '@/components/drills/use-drill-session';
import { Session } from '@/lib/practice/session';
import { Store } from '@/lib/store';
import { openTestDatabase } from '@/test/sqlite';

jest.mock(
  'react-native-safe-area-context',
  () => jest.requireActual('react-native-safe-area-context/jest/mock').default,
);

const drill: DrillSession = {
  session: null,
  round: 0,
  error: null,
  saving: false,
  restart: () => {},
  finish: async () => true,
};

const KEY = 'Die Vase steht auf ___ Tisch.#der';

async function show() {
  const store = await Store.open(openTestDatabase());
  const session = await Session.create('cases', [KEY], store, 1);
  await render(<CasesSession session={session} drill={drill} />);
}

const cell = (name: string) => screen.getByRole('button', { name });

describe('the cases screen', () => {
  it('asks with the cue under the gap and a grid of forms', async () => {
    await show();
    expect(screen.getByText('(der)')).toBeTruthy();
    expect(screen.getByText('Show hint')).toBeTruthy();
    expect(cell('dem, Dativ Maskulin')).toBeTruthy();
    expect(cell('des, Genitiv Neutrum')).toBeTruthy();
  });

  it('shows a right answer in the sentence, with the chain', async () => {
    await show();
    await fireEvent.press(cell('dem, Dativ Maskulin'));
    expect(screen.getByText('Correct')).toBeTruthy();
    expect(screen.getByText('Die Vase steht auf dem Tisch.')).toBeTruthy();
    expect(screen.getByText('auf + wo? (stehen: a position)')).toBeTruthy();
    expect(screen.getByText('Ich stelle die Vase auf den Tisch.')).toBeTruthy();
  });

  it('explains a wrong case', async () => {
    await show();
    await fireEvent.press(cell('den, Akkusativ Maskulin'));
    expect(screen.getByText('Wrong')).toBeTruthy();
    expect(
      screen.getByText('Right gender, but auf + wo? (stehen: a position) → Dativ.'),
    ).toBeTruthy();
  });

  it('calls the right word in the wrong cell a slip', async () => {
    await show();
    await fireEvent.press(cell('dem, Dativ Neutrum'));
    expect(screen.getByText('Right word, wrong reason')).toBeTruthy();
    expect(screen.getByText('Here dem is Dativ masculine, not Dativ neuter.')).toBeTruthy();
  });
});
