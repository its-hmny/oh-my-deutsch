// Imports the content's `.md` and `.toml` files as their text: `import nouns from
// '…/nouns.toml'` is the file as a string, which lib/content parses. Metro uses it as its Babel
// transformer (metro.config.js), handing every other file to Expo's; Jest uses `process`
// (jest.config.js).

const TEXT = /\.(md|toml)$/;

/**
 * The file as a CommonJS module exporting its text. Hermes stores a string with any non-ASCII
 * character as UTF-16, two bytes a character, so the text is written as its ASCII runs and the
 * runs between them (`ä`, `→`, …, which repeat and are stored once), joined when it's loaded.
 */
const asModule = (src) => {
  const runs = src.split(/([^\0-\x7f]+)/).filter((run) => run !== '');
  return `module.exports = ${JSON.stringify(runs)}.join('');\n`;
};

// Expo's Babel transformer, the one Metro would use otherwise. The app doesn't depend on
// @expo/metro-config itself, so it's found through expo.
const upstream = () =>
  require(
    require.resolve('@expo/metro-config/babel-transformer', {
      paths: [require.resolve('expo/package.json')],
    }),
  );

module.exports = {
  // Metro
  transform(props) {
    const src = TEXT.test(props.filename) ? asModule(props.src) : props.src;
    return upstream().transform({ ...props, src });
  },
  // Expo's key, and this file's: a change here rebuilds the text modules.
  getCacheKey() {
    const self = require('node:crypto')
      .createHash('sha1')
      .update(require('node:fs').readFileSync(module.filename))
      .digest('hex');
    return `${upstream().getCacheKey?.() ?? ''}:${self}`;
  },
  // Jest
  process(src) {
    return { code: asModule(src) };
  },
};
