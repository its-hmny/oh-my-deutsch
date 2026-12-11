// Lesson Markdown as the app draws it: a tree of blocks and inlines (lib/course/types.ts), from
// the syntax tree micromark parses (mdast). A port of content/src/markdown.rs, the desktop's
// test-only twin built on pulldown-cmark; both run the cases in helpers/parity/lessons/.
//
// micromark, like pulldown-cmark, follows the CommonMark spec to the letter, which is what keeps
// the two trees equal: nested emphasis such as `*Die Kinder spiel**en**.*`, which the lessons use,
// is where other parsers part ways. Both read CommonMark plus tables only, so GFM's bare-URL links,
// `~~` strikethrough and task lists stay text, as on the desktop.
//
// Only what the lessons use is mapped: headings, paragraphs, emphasis, tables, lists, line breaks,
// `> **Tipp:**` callouts and quoted texts (a job ad, a flat listing). Anything else throws an error
// naming what was found, so a lesson can't start using Markdown the app doesn't draw.

import type { Nodes, PhrasingContent, RootContent } from 'mdast';
import { fromMarkdown } from 'mdast-util-from-markdown';
import { gfmTableFromMarkdown } from 'mdast-util-gfm-table';
import { gfmTable } from 'micromark-extension-gfm-table';

import type { Block, Inline } from '@/lib/course/types';

/** The `> **Label:**` callouts lessons may use. */
export const CALLOUTS: readonly string[] = ['Tipp'];

const OPTIONS = { extensions: [gfmTable()], mdastExtensions: [gfmTableFromMarkdown()] };

/** Parses Markdown into blocks. */
export function blocks(source: string): Block[] {
  return toBlocks(fromMarkdown(source, OPTIONS).children);
}

/**
 * Parses an exercise hint, which the desktop shows as Markdown in parentheses. Parsing it in them
 * keeps a hint such as `3.` from reading as a list.
 */
export function hint(hint: string): Inline[] {
  const parsed = blocks(`(${hint})`);
  const [first] = parsed;
  if (parsed.length !== 1 || first?.type !== 'paragraph') {
    throw new Error(`hint \`${hint}\`: expected one line of text`);
  }
  const content = [...first.content];
  if (typeof content[0] === 'string') content[0] = content[0].slice(1);
  const last = content.length - 1;
  if (typeof content[last] === 'string') content[last] = content[last].slice(0, -1);
  return content.filter((inline) => inline !== '');
}

function toBlocks(nodes: RootContent[]): Block[] {
  return nodes.flatMap((node) => {
    const block = toBlock(node);
    return block === null ? [] : [block];
  });
}

function toBlock(node: RootContent): Block | null {
  switch (node.type) {
    // A link reference definition: pulldown-cmark reads it silently too.
    case 'definition':
      return null;
    case 'paragraph':
      return { type: 'paragraph', content: inlines(node.children) };
    case 'heading':
      if (node.depth < 2 || node.depth > 4) {
        throw unsupported(`a level h${node.depth} heading`);
      }
      return { type: 'heading', level: node.depth, content: inlines(node.children) };
    case 'list':
      if (node.ordered && typeof node.start === 'number' && node.start !== 1) {
        throw new Error(`a list starting at ${node.start}`);
      }
      return {
        type: 'list',
        ordered: node.ordered === true,
        items: node.children.map((item) => toBlocks(item.children)),
      };
    case 'table': {
      if (node.align?.some((align) => align !== null)) {
        throw new Error('an aligned table column (`:--`)');
      }
      const [header = [], ...rows] = node.children.map((row) =>
        row.children.map((cell) => inlines(cell.children)),
      );
      // As pulldown-cmark reads a table: every row has the header's cells, empty ones added.
      const fit = (row: Inline[][]) => header.map((_, ix): Inline[] => row[ix] ?? []);
      return { type: 'table', header, rows: rows.map(fit) };
    }
    case 'blockquote':
      return blockquote(toBlocks(node.children));
    case 'code':
      throw unsupported('a code block');
    case 'thematicBreak':
      throw unsupported('a horizontal rule');
    default:
      throw unsupported(describe(node));
  }
}

/**
 * A `> **Tipp:** …` callout, or a quoted text. A blockquote starting with another one-word label,
 * such as `> **Achtung:**`, is an error: it would be a new kind of callout.
 */
function blockquote(content: Block[]): Block {
  const [first] = content;
  if (first?.type !== 'paragraph') return { type: 'quote', content };
  const [strong] = first.content;
  const text =
    typeof strong === 'object' && strong.type === 'strong' && strong.content.length === 1
      ? strong.content[0]
      : undefined;
  const label =
    typeof text === 'string' && text.endsWith(':') && /^\p{Alphabetic}*$/u.test(text.slice(0, -1))
      ? text.slice(0, -1)
      : undefined;
  if (label === undefined) return { type: 'quote', content };
  if (!CALLOUTS.includes(label)) throw new Error(`unknown callout \`${label}\``);
  const rest = first.content.slice(1);
  if (typeof rest[0] === 'string') {
    rest[0] = rest[0].trimStart();
    if (rest[0] === '') rest.shift();
  }
  return { type: 'tip', content: [{ type: 'paragraph', content: rest }, ...content.slice(1)] };
}

/** A block's inlines. Like a renderer, a paragraph doesn't end with spaces. */
function inlines(nodes: PhrasingContent[]): Inline[] {
  const out: Inline[] = [];
  for (const node of nodes) {
    switch (node.type) {
      case 'text': {
        // A soft break reads as a space.
        const text = node.value.replace(/[ \t]*\n[ \t]*/g, ' ');
        const last = out.length - 1;
        if (typeof out[last] === 'string') out[last] += text;
        else out.push(text);
        break;
      }
      case 'break':
        out.push({ type: 'break' });
        break;
      case 'emphasis':
        out.push({ type: 'emphasis', content: inlines(node.children) });
        break;
      case 'strong':
        out.push({ type: 'strong', content: inlines(node.children) });
        break;
      default:
        throw unsupported(describe(node));
    }
  }
  const last = out.length - 1;
  if (typeof out[last] === 'string') out[last] = out[last].trimEnd();
  return out.filter((inline) => inline !== '');
}

/** What an unsupported node is, named as content/src/markdown.rs names it. */
function describe(node: Nodes): string {
  switch (node.type) {
    case 'link':
      return `a link to ${node.url}`;
    case 'linkReference':
      return `a link to [${node.label ?? node.identifier}]`;
    case 'image':
      return `an image, ${node.url}`;
    case 'imageReference':
      return `an image, [${node.label ?? node.identifier}]`;
    case 'inlineCode':
      return `inline code \`${node.value}\``;
    case 'html':
      return `HTML \`${node.value.trim()}\``;
    default:
      return node.type;
  }
}

function unsupported(what: string): Error {
  return new Error(`unsupported Markdown: ${what}`);
}
