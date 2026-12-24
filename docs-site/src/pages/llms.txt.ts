/**
 * /llms.txt: the documentation as a list for an AI agent to read, every page with its address and its
 * one line. Made from the pages themselves; on the published copy only, whose address it needs.
 */
import type { APIRoute } from 'astro';
import { getCollection } from 'astro:content';
import { DESCRIPTION } from '../../lib/head.mjs';

const GROUPS: [string, (id: string) => boolean][] = [
  ['Start', (id) => !id.includes('/') && id !== 'index'],
  ['Run the hub', (id) => id.startsWith('hub/')],
  ['Add screens', (id) => id.startsWith('screens/') || id.startsWith('several/')],
  ['Make it yours', (id) => id.startsWith('panel/') || id.startsWith('see/')],
  ['Feeds, widgets and templates', (id) => /^(feeds|widgets|templates)(\/|$)/.test(id)],
  ['API', (id) => id.startsWith('api/')],
  ['Design and project', (id) => /^(design|project)\//.test(id)],
];

export const GET: APIRoute = async ({ site }) => {
  if (!site) return new Response('');
  const root = new URL(import.meta.env.BASE_URL.replace(/\/?$/, '/'), site).href;
  const pages = (await getCollection('docs')).sort((a, b) => a.id.localeCompare(b.id));
  const left = new Set(pages.filter((p) => p.id !== 'index' && p.id !== ''));
  const lines = ['# Vesper', '', `> ${DESCRIPTION}`, '', `Source: https://github.com/ibrahimroshdy/vesper`, ''];
  for (const [name, takes] of GROUPS) {
    const some = [...left].filter((p) => takes(p.id));
    some.forEach((p) => left.delete(p));
    if (some.length) lines.push(`## ${name}`, '', ...some.map((p) => `- [${p.data.title}](${root}${p.id}/): ${p.data.description}`), '');
  }
  if (left.size) throw new Error(`llms.txt has no place for ${[...left].map((p) => p.id).join(', ')}`);
  return new Response(lines.join('\n'), { headers: { 'content-type': 'text/plain; charset=utf-8' } });
};
