import { Text as RNText } from 'react-native';

import type { Inline } from '@/lib/course';

/** Fails to compile when a `switch` misses a case of the course's types. */
function unreachable(value: never): never {
  throw new Error(`Unknown content node: ${JSON.stringify(value)}`);
}

/**
 * Styled text, to put inside a `Text`. Its spans are React Native's own `Text`, so they keep the
 * size and colour of the text around them.
 */
export function Inlines({ content }: { content: Inline[] }) {
  return content.map((inline, index) => <InlineNode key={index} inline={inline} />);
}

function InlineNode({ inline }: { inline: Inline }) {
  if (typeof inline === 'string') return inline;
  switch (inline.type) {
    case 'emphasis':
      return (
        <RNText className="italic">
          <Inlines content={inline.content} />
        </RNText>
      );
    case 'strong':
      return (
        <RNText className="font-semibold">
          <Inlines content={inline.content} />
        </RNText>
      );
    case 'break':
      return '\n';
    default:
      return unreachable(inline);
  }
}

/** The text of inlines without their styling, e.g. to measure a table column. */
export function plainText(content: Inline[]): string {
  return content
    .map((inline) => {
      if (typeof inline === 'string') return inline;
      switch (inline.type) {
        case 'emphasis':
        case 'strong':
          return plainText(inline.content);
        case 'break':
          return '\n';
        default:
          return unreachable(inline);
      }
    })
    .join('');
}
