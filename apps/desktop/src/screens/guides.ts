import { markdownHeadings } from '@acaprino/sigrid/components';
import { fold, type Topic } from '../help.ts';

// Only user guides travel with the app. Vite resolves the files at build time, including on Windows.
const files = import.meta.glob<string>([
  '../../../../docs/{desktop,reading-large-sessions,README}.md',
  '../../../../docs/usage/*.md', '../../../../docs/usage/harnesses/*.md',
], { eager: true, query: '?raw', import: 'default' });

export const topics: Topic[] = [];
export const pages = new Map<string, { name: string; text: string }>();
for (const [file, raw] of Object.entries(files)) {
  const path = file.slice(file.indexOf('docs/') + 5);
  // GitHub picture tags contain online screenshot alternatives. The offline guide needs no HTML.
  const text = raw.replace(/\r\n/g, '\n').replace(/<picture>[\s\S]*?<\/picture>/gi, '');
  const headings = markdownHeadings(text);
  const name = headings[0]?.text ?? path;
  pages.set(path, { name, text });
  // Keep the reader's own heading IDs, including suffixes on repeated headings.
  let fence = '', index = 0;
  let section: Topic = { path, heading: name, anchor: '', body: '' };
  for (const line of text.split('\n')) {
    if (line.trimStart().startsWith('```')) fence = fence ? '' : '```';
    if (!fence && /^#{1,6}\s/.test(line) && headings[index]) {
      const h = headings[index++];
      section = { path, heading: h.text, anchor: h.level === 1 ? '' : '#' + h.id, body: '' };
      topics.push(section);
    } else {
      section.body += fold(line) + ' ';
      // Copy a complete, single-line example straight from the matching search result.
      if (!fence && (path === 'usage/examples.md' || path === 'usage/plugin-cli.md')) {
        const row = /^\| `((?:mukade(?:-plugins|-synthesis)?|vago) [^`]+)` \| (.+) \|$/.exec(line);
        if (row) topics.push({ path, heading: section.heading, anchor: section.anchor, command: row[1], body: fold(row[2]) });
      }
    }
  }
}

export const guides = topics.map(topic => ({
  heading: topic.command ?? topic.heading,
  text: topic.body,
  extra: topic.command ? topic.heading : undefined,
}));
