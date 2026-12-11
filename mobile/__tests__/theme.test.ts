import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import {
  convert,
  hexToHsl,
  resolveColor,
  type Palette,
  type ThemeFile,
} from '../scripts/theme/convert.ts';
import { THEME_FILE } from '../scripts/paths.ts';

const palette = JSON.parse(
  readFileSync(join(__dirname, '../scripts/theme/palette.json'), 'utf8'),
) as Palette;

describe('resolveColor', () => {
  it('reads hex and Tailwind names as GPUI Kit does', () => {
    expect(resolveColor('#F54900', palette)).toBe('#f54900');
    expect(resolveColor('green-500', palette)).toBe('#22c55e');
    // A bare name is its 500 shade.
    expect(resolveColor('green', palette)).toBe('#22c55e');
    expect(resolveColor('white', palette)).toBe('#ffffff');
  });

  it('refuses what the variables can’t carry', () => {
    expect(() => resolveColor('#3b82f640', palette)).toThrow('opaque');
    expect(() => resolveColor('neutral-200/60', palette)).toThrow('opacity');
    expect(() => resolveColor('beige-500', palette)).toThrow('GPUI Kit');
  });
});

describe('hexToHsl', () => {
  it('converts to the channels shadcn uses', () => {
    expect(hexToHsl('#ffffff')).toEqual({ h: 0, s: 0, l: 100 });
    expect(hexToHsl('#0a0a0a')).toEqual({ h: 0, s: 0, l: 3.9 });
    expect(hexToHsl('#f54900')).toEqual({ h: 17.9, s: 100, l: 48 });
  });
});

describe('convert', () => {
  it('maps every variable from the desktop theme, for both modes', () => {
    const theme = JSON.parse(
      readFileSync(join(__dirname, '../..', THEME_FILE), 'utf8'),
    ) as ThemeFile;
    const { light, dark } = convert(theme, palette);
    expect(light.colors['primary']).toEqual(hexToHsl('#f54900'));
    expect(dark.colors['primary']).toEqual(hexToHsl('#ff8904'));
    expect(Object.keys(dark.colors)).toEqual(Object.keys(light.colors));
  });

  it('names the colour a theme is missing', () => {
    const theme: ThemeFile = {
      themes: [
        { name: 'Light', mode: 'light', colors: {} },
        { name: 'Dark', mode: 'dark', colors: {} },
      ],
    };
    expect(() => convert(theme, palette)).toThrow('Light has no "background" colour');
  });
});
