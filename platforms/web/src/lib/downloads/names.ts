// The name picker's words (ADR-0034 §1): what each part of a File Names template is called on its
// chip and for screen readers, the buttons that add parts, and the words for a template's issues.
// The parts and issues are the core's (jf-web's `download_template`); the English words here are
// translated where they are shown (t()).

import type { DownloadTags, TemplateField, TemplateIssue, TemplatePart } from '../core/types';

/** The fields, in the order Settings offers them, with their names. */
export const FIELDS: [TemplateField, string][] = [
  ['artist', 'Artist'],
  ['album_artist', 'Album Artist'],
  ['album', 'Album'],
  ['title', 'Title'],
  ['track', 'Track Number'],
  ['disc', 'Disc Number'],
  ['year', 'Year'],
  ['source', 'Source'],
];

/** The folder break and the separators: their parts, the symbols on their chips, and their names. */
export const MARKS: { part: TemplatePart; symbol: string; name: string }[] = [
  { part: { kind: 'folder' }, symbol: '/', name: 'Folder' },
  { part: { kind: 'separator', separator: 'space' }, symbol: '␣', name: 'Space' },
  { part: { kind: 'separator', separator: 'dash' }, symbol: '-', name: 'Dash' },
  { part: { kind: 'separator', separator: 'dot' }, symbol: '.', name: 'Dot' },
];

/** The tags, in the order Settings lists them, with their names. */
export const TAGS: [keyof DownloadTags, string][] = [
  ['title', 'Title'],
  ['artist', 'Artist'],
  ['album', 'Album'],
  ['album_artist', 'Album Artist'],
  ['track', 'Track Number'],
  ['disc', 'Disc Number'],
  ['year', 'Year'],
  ['genre', 'Genre'],
  ['cover', 'Cover'],
  ['lyrics', 'Lyrics'],
];

/**
 * A chip: what it shows and its name for screen readers. `translate` says whether `shown` is a word
 * to translate (a field's name) or shown as it is (a symbol, or typed text in quotes).
 */
export interface Chip {
  kind: 'field' | 'mark' | 'text';
  shown: string;
  translate: boolean;
  /** The English name to translate, for screen readers (typed text has none: it reads as itself). */
  name: string | null;
}

/** How a part shows on its chip. */
export function chip(part: TemplatePart): Chip {
  switch (part.kind) {
    case 'field': {
      const name = FIELDS.find(([field]) => field === part.field)?.[1] ?? part.field;
      return { kind: 'field', shown: name, translate: true, name };
    }
    case 'text':
      return { kind: 'text', shown: `“${part.text}”`, translate: false, name: null };
    default: {
      const mark = MARKS.find((m) => samePart(m.part, part));
      return { kind: 'mark', shown: mark?.symbol ?? '?', translate: false, name: mark?.name ?? null };
    }
  }
}

/** Whether two parts are the same part. */
export function samePart(a: TemplatePart, b: TemplatePart): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** An issue's words (English, to translate with its values), and whether it keeps the template from being saved. */
export function issueWords(issue: TemplateIssue): { text: string; values?: Record<string, string>; error: boolean } {
  switch (issue.kind) {
    case 'empty':
      return { text: 'Add at least one part.', error: true };
    case 'unknown_field':
      return { text: 'Jellyfesh doesn’t know {field}.', values: { field: `{${issue.name}}` }, error: true };
    case 'unclosed':
      return { text: 'A { has no closing }.', error: true };
    case 'empty_folder':
      return { text: 'A folder has no name: remove the extra /.', error: true };
    case 'ends_with_folder':
      return { text: 'The name ends with a folder: add a part after the last /.', error: true };
    case 'no_title':
      return { text: 'Without the title, songs may get the same name.', error: false };
  }
}

/** The moves a chip's menu offers at `index` of `count` parts. */
export function moves(index: number, count: number): { left: boolean; right: boolean } {
  return { left: index > 0, right: index < count - 1 };
}
