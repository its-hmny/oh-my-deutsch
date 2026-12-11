const { hairlineWidth } = require('nativewind/theme');

/** A colour from global.css's variables, which scripts/theme.ts generates from the desktop theme. */
const variable = (name) => `hsl(var(--${name}))`;
const withForeground = (name) => ({
  DEFAULT: variable(name),
  foreground: variable(`${name}-foreground`),
});

/** @type {import('tailwindcss').Config} */
module.exports = {
  darkMode: 'class',
  content: ['./app/**/*.{ts,tsx}', './components/**/*.{ts,tsx}'],
  presets: [require('nativewind/preset')],
  theme: {
    extend: {
      colors: {
        border: variable('border'),
        input: variable('input'),
        ring: variable('ring'),
        background: variable('background'),
        foreground: variable('foreground'),
        primary: withForeground('primary'),
        secondary: withForeground('secondary'),
        destructive: withForeground('destructive'),
        success: withForeground('success'),
        warning: withForeground('warning'),
        info: withForeground('info'),
        muted: withForeground('muted'),
        accent: withForeground('accent'),
        popover: withForeground('popover'),
        card: withForeground('card'),
        chart: {
          1: variable('chart-1'),
          2: variable('chart-2'),
          3: variable('chart-3'),
          4: variable('chart-4'),
          5: variable('chart-5'),
        },
      },
      borderRadius: {
        lg: 'var(--radius)',
        md: 'calc(var(--radius) - 2px)',
        sm: 'calc(var(--radius) - 4px)',
      },
      borderWidth: {
        hairline: hairlineWidth(),
      },
    },
  },
  future: {
    hoverOnlyWhenSupported: true,
  },
  plugins: [require('tailwindcss-animate')],
};
