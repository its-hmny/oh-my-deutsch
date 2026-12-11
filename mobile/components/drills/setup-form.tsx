import { Pressable, View } from 'react-native';

import { Card, CardContent } from '@/components/ui/card';
import { Text } from '@/components/ui/text';
import { LEVELS, type Level } from '@/lib/drills';
import {
  choose,
  LENGTHS,
  selected,
  type Catalog,
  type Facet,
  type Setup,
} from '@/lib/practice/setup';
import { cn } from '@/lib/utils';

/**
 * The setup screen's choices: the level, the drill's own filters and the session length. It
 * renders any catalog, so a drill only declares its facets.
 */
export function SetupForm({
  catalog,
  setup,
  lessonLevel,
  onChange,
}: {
  catalog: Catalog;
  setup: Setup;
  /** The level the lessons have reached, `undefined` while it loads. */
  lessonLevel: Level | undefined;
  onChange: (setup: Setup) => void;
}) {
  return (
    <Card className="py-5">
      <CardContent className="gap-5 px-5">
        <Field label="Level">
          <Text variant="muted" className="text-muted-foreground">
            Practise items up to and including this level.
            {lessonLevel && ` Your lessons have reached ${lessonLevel}.`}
          </Text>
          <Segmented
            options={LEVELS.map((level) => ({ id: level, label: level }))}
            selected={(id) => id === setup.maxLevel}
            onPress={(id) => onChange({ ...setup, maxLevel: id as Level })}
          />
        </Field>
        {catalog.facets.map((facet) => (
          <Field key={facet.id} label={facet.label}>
            <FacetChoice
              facet={facet}
              picked={selected(setup, facet.id)}
              onPress={(option) => onChange(choose(setup, facet, option))}
            />
          </Field>
        ))}
        <Field label="Session length">
          <Segmented
            options={LENGTHS.map((length) => ({ id: String(length), label: String(length) }))}
            selected={(id) => id === String(setup.length)}
            onPress={(id) => onChange({ ...setup, length: Number(id) })}
          />
        </Field>
      </CardContent>
    </Card>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <View className="gap-2">
      <Text className="text-sm font-medium">{label}</Text>
      {children}
    </View>
  );
}

/**
 * A facet's options: toggle chips after an "All" chip for a `multiple` facet (none selected means
 * all), else one choice of "All" and the options.
 */
function FacetChoice({
  facet,
  picked,
  onPress,
}: {
  facet: Facet;
  picked: readonly string[];
  onPress: (option: string | null) => void;
}) {
  if (!facet.multiple) {
    return (
      <Segmented
        options={[{ id: '', label: 'All' }, ...facet.options]}
        selected={(id) => (id === '' ? picked.length === 0 : picked.includes(id))}
        onPress={(id) => onPress(id === '' ? null : id)}
      />
    );
  }
  return (
    <View className="flex-row flex-wrap gap-2">
      <Chip label="All" selected={picked.length === 0} onPress={() => onPress(null)} />
      {facet.options.map((option) => (
        <Chip
          key={option.id}
          label={option.label}
          selected={picked.includes(option.id)}
          onPress={() => onPress(option.id)}
        />
      ))}
    </View>
  );
}

function Chip({
  label,
  selected,
  onPress,
}: {
  label: string;
  selected: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      role="checkbox"
      aria-checked={selected}
      aria-label={label}
      onPress={onPress}
      className={cn(
        'min-h-9 justify-center rounded-full border px-3.5',
        selected ? 'border-primary bg-primary/15' : 'border-border active:bg-accent',
      )}
    >
      <Text className={cn('text-sm', selected && 'font-medium text-primary')}>{label}</Text>
    </Pressable>
  );
}

/** One of a few options, as a row of joined buttons, like the desktop's button group. */
function Segmented({
  options,
  selected,
  onPress,
}: {
  options: readonly { id: string; label: string }[];
  selected: (id: string) => boolean;
  onPress: (id: string) => void;
}) {
  return (
    <View
      role="radiogroup"
      className="flex-row self-start overflow-hidden rounded-md border border-border"
    >
      {options.map((option, ix) => {
        const on = selected(option.id);
        return (
          <Pressable
            key={option.id}
            role="radio"
            aria-checked={on}
            aria-label={option.label}
            onPress={() => onPress(option.id)}
            className={cn(
              'min-h-10 min-w-12 items-center justify-center px-3',
              ix > 0 && 'border-l border-border',
              on ? 'bg-primary/15' : 'active:bg-accent',
            )}
          >
            <Text className={cn('text-sm', on && 'font-medium text-primary')}>{option.label}</Text>
          </Pressable>
        );
      })}
    </View>
  );
}
