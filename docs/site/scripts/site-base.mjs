import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export function normalizeBase(value = '/KLineGP/') {
  const trimmed = String(value ?? '').trim();
  if (!trimmed) return '/';
  const path = trimmed.replace(/^\/+/, '').replace(/\/+$/, '');
  return path ? `/${path}/` : '/';
}

export function previewBase(base) {
  return `${normalizeBase(base)}preview-web/`;
}

const isEntrypoint =
  Boolean(process.argv[1]) &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href;

if (isEntrypoint) {
  const base = process.argv[2] ?? process.env.SITE_BASE_PATH ?? '/KLineGP/';
  process.stdout.write(`${normalizeBase(base)}\n`);
}
