// Turns the desktop's GPUI Kit theme into the mobile app's NativeWind theme: CSS variables for
// global.css and the same colours as plain values for lib/theme.generated.ts.

/** Tailwind's colours as GPUI Kit defines them: name → scale → hex, or a single hex. */
export type Palette = Record<string, string | Record<string, string>>;

/** The parts of a GPUI Kit theme file this conversion reads. */
export type ThemeFile = {
  themes: {
    name: string;
    mode: 'light' | 'dark';
    radius?: number;
    colors: Record<string, string>;
  }[];
};

/** The variable names react-native-reusables expects, each with the desktop colour it takes. */
export const VARIABLES: readonly (readonly [variable: string, desktop: string])[] = [
  ['background', 'background'],
  ['foreground', 'foreground'],
  // GPUI Kit has no card colour; a GroupBox is what the desktop draws its cards with.
  ['card', 'group_box.background'],
  ['card-foreground', 'group_box.foreground'],
  ['popover', 'popover.background'],
  ['popover-foreground', 'popover.foreground'],
  ['primary', 'primary.background'],
  ['primary-foreground', 'primary.foreground'],
  ['secondary', 'secondary.background'],
  ['secondary-foreground', 'secondary.foreground'],
  ['muted', 'muted.background'],
  ['muted-foreground', 'muted.foreground'],
  ['accent', 'accent.background'],
  ['accent-foreground', 'accent.foreground'],
  ['destructive', 'danger.background'],
  ['destructive-foreground', 'danger.foreground'],
  ['success', 'success.background'],
  ['success-foreground', 'success.foreground'],
  ['warning', 'warning.background'],
  ['warning-foreground', 'warning.foreground'],
  ['info', 'info.background'],
  ['info-foreground', 'info.foreground'],
  ['border', 'border'],
  ['input', 'input.border'],
  ['ring', 'ring'],
  ['chart-1', 'chart.1'],
  ['chart-2', 'chart.2'],
  ['chart-3', 'chart.3'],
  ['chart-4', 'chart.4'],
  ['chart-5', 'chart.5'],
];

/** An opaque colour as HSL: hue in degrees, saturation and lightness in percent. */
export type Hsl = { h: number; s: number; l: number };

/**
 * Resolves a GPUI Kit colour: `#rrggbb`, or a Tailwind name like `blue-600` (`blue` means
 * `blue-500`, as in GPUI Kit). The variables can't carry an alpha, so translucent colours
 * (`#rrggbbaa`, `neutral-200/60`) are refused.
 */
export function resolveColor(value: string, palette: Palette): string {
  if (value.startsWith('#')) {
    if (!/^#[0-9a-f]{6}$/i.test(value)) {
      throw new Error(`"${value}" isn't an opaque #rrggbb colour`);
    }
    return value.toLowerCase();
  }
  if (value.includes('/')) {
    throw new Error(`"${value}" has an opacity, which the theme variables can't carry`);
  }
  const [name = '', scale = '500'] = value.split('-');
  const entry = palette[name];
  const hex = typeof entry === 'string' ? entry : entry?.[scale];
  if (hex === undefined) {
    throw new Error(`"${value}" isn't a colour GPUI Kit knows`);
  }
  return hex.toLowerCase();
}

export function hexToHsl(hex: string): Hsl {
  const channel = (i: number) => parseInt(hex.slice(i, i + 2), 16) / 255;
  const [r, g, b] = [channel(1), channel(3), channel(5)];
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) {
    return { h: 0, s: 0, l: round(l * 100) };
  }
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { h: round((h * 60 + 360) % 360), s: round(s * 100), l: round(l * 100) };
}

/** One decimal place: within a shade of the original, and short enough to read. */
function round(n: number): number {
  return Math.round(n * 10) / 10;
}

/** `H S% L%`, the form shadcn's `hsl(var(--name) / <alpha>)` expects. */
export function hslChannels({ h, s, l }: Hsl): string {
  return `${h} ${s}% ${l}%`;
}

export type Mode = { colors: Record<string, Hsl>; radius: number };

/** The light and dark halves of the theme, with every variable resolved. */
export function convert(theme: ThemeFile, palette: Palette): { light: Mode; dark: Mode } {
  const mode = (which: 'light' | 'dark'): Mode => {
    const matches = theme.themes.filter((t) => t.mode === which);
    const [config] = matches;
    if (config === undefined || matches.length !== 1) {
      throw new Error(`expected one ${which} theme, found ${matches.length}`);
    }
    const colors: Record<string, Hsl> = {};
    for (const [variable, desktop] of VARIABLES) {
      const value = config.colors[desktop];
      if (value === undefined) {
        throw new Error(`${config.name} has no "${desktop}" colour (for --${variable})`);
      }
      try {
        colors[variable] = hexToHsl(resolveColor(value, palette));
      } catch (error) {
        throw new Error(`${config.name}, "${desktop}": ${(error as Error).message}`);
      }
    }
    // GPUI Kit's default radius is 6px.
    return { colors, radius: config.radius ?? 6 };
  };
  return { light: mode('light'), dark: mode('dark') };
}

const HEADER = (source: string) =>
  `Generated from ${source} by scripts/theme.ts. Don't edit; run \`pnpm theme\`.`;

/** global.css: Tailwind's layers and the variables for both modes. */
export function renderCss(modes: { light: Mode; dark: Mode }, source: string): string {
  const block = (selector: string, mode: Mode, radius: boolean) =>
    [
      `  ${selector} {`,
      ...Object.entries(mode.colors).map(([name, hsl]) => `    --${name}: ${hslChannels(hsl)};`),
      ...(radius ? [`    --radius: ${mode.radius / 16}rem;`] : []),
      '  }',
    ].join('\n');
  return [
    `/* ${HEADER(source)} */`,
    '',
    '@tailwind base;',
    '@tailwind components;',
    '@tailwind utilities;',
    '',
    '@layer base {',
    block(':root', modes.light, true),
    '',
    block('.dark:root', modes.dark, false),
    '}',
    '',
  ].join('\n');
}

/** lib/theme.generated.ts: the same colours for code that can't use a class name. */
export function renderTs(modes: { light: Mode; dark: Mode }, source: string): string {
  const camel = (name: string) => name.replace(/-(\w)/g, (_, c: string) => c.toUpperCase());
  const block = (mode: Mode) =>
    [
      ...Object.entries(mode.colors).map(
        ([name, hsl]) => `    ${camel(name)}: 'hsl(${hslChannels(hsl)})',`,
      ),
      `    radius: ${mode.radius},`,
    ].join('\n');
  return [
    `// ${HEADER(source)}`,
    '',
    'export const THEME = {',
    '  light: {',
    block(modes.light),
    '  },',
    '  dark: {',
    block(modes.dark),
    '  },',
    '} as const;',
    '',
  ].join('\n');
}
