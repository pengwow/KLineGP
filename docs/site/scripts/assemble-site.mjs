import { cpSync, mkdirSync, rmSync, statSync } from 'node:fs';
import { isAbsolute, join, relative, resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { normalizeBase } from './site-base.mjs';
import { LOCALES } from '../locales.mjs';

const GUIDE_SLUGS = ['getting-started', 'embedding', 'capabilities', 'performance', 'web-demo'];

const REQUIRED_DOC_ENTRIES = [
  ...LOCALES.map((locale) => locale.routePrefix + 'index.html'),
  ...LOCALES.flatMap((locale) =>
    GUIDE_SLUGS.map((slug) => locale.routePrefix + 'guide/' + slug + '.html')
  )
];

const USAGE =
  'Usage: node scripts/assemble-site.mjs --docs <dir> --preview <dir> --out <dir> [--base <path>]';

function isFile(filePath) {
  try {
    return statSync(filePath).isFile();
  } catch {
    return false;
  }
}

function isSameOrInside(parent, child) {
  const rel = relative(parent, child);
  return rel === '' || (rel !== '..' && !rel.startsWith('..' + sep) && !isAbsolute(rel));
}

function overlaps(outDir, sourceDir) {
  return isSameOrInside(outDir, sourceDir) || isSameOrInside(sourceDir, outDir);
}

export function assembleSite({ docsDir, previewDir, outDir, base } = {}) {
  if (!docsDir || !previewDir || !outDir) {
    throw new TypeError('assembleSite requires docsDir, previewDir and outDir');
  }

  const docsRoot = resolve(docsDir);
  const previewRoot = resolve(previewDir);
  const outRoot = resolve(outDir);
  const normalizedBase = normalizeBase(base);

  if (overlaps(outRoot, docsRoot) || overlaps(outRoot, previewRoot)) {
    throw new Error(
      'Refusing to assemble: outDir (' +
        outRoot +
        ') must not equal, contain or be inside docsDir (' +
        docsRoot +
        ') or previewDir (' +
        previewRoot +
        ')'
    );
  }

  const missing = REQUIRED_DOC_ENTRIES.filter((entry) => !isFile(join(docsRoot, entry)));
  if (!isFile(join(previewRoot, 'index.html'))) missing.push('preview-web/index.html');
  if (missing.length > 0) {
    throw new Error('Missing required source entry: ' + missing.join(', '));
  }

  rmSync(outRoot, { recursive: true, force: true });
  mkdirSync(outRoot, { recursive: true });
  cpSync(docsRoot, outRoot, { recursive: true });
  const previewOut = join(outRoot, 'preview-web');
  mkdirSync(previewOut, { recursive: true });
  cpSync(previewRoot, previewOut, { recursive: true });

  return { outDir: outRoot, base: normalizedBase };
}

function parseArgs(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--help' || arg === '-h') {
      options.help = true;
      continue;
    }
    if (!arg.startsWith('--')) throw new Error('Unknown argument: ' + arg);
    const equals = arg.indexOf('=');
    const name = equals === -1 ? arg.slice(2) : arg.slice(2, equals);
    if (!['docs', 'preview', 'out', 'base'].includes(name)) {
      throw new Error('Unknown option: --' + name);
    }
    const value = equals === -1 ? argv[index + 1] : arg.slice(equals + 1);
    if (equals === -1) index += 1;
    if (value === undefined || value === '') throw new Error('Missing value for --' + name);
    options[name] = value;
  }
  return options;
}

const isEntrypoint =
  Boolean(process.argv[1]) &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href;

if (isEntrypoint) {
  try {
    const options = parseArgs(process.argv.slice(2));
    if (options.help) {
      process.stdout.write(USAGE + '\n');
    } else if (!options.docs || !options.preview || !options.out) {
      process.stderr.write('Missing required options.\n' + USAGE + '\n');
      process.exitCode = 1;
    } else {
      const result = assembleSite({
        docsDir: options.docs,
        previewDir: options.preview,
        outDir: options.out,
        base: options.base ?? process.env.SITE_BASE_PATH ?? '/KLineGP/'
      });
      process.stdout.write(
        'Assembled site at ' + result.outDir + ' with base ' + result.base + '\n'
      );
    }
  } catch (error) {
    process.stderr.write(error.message + '\n');
    process.exitCode = 1;
  }
}
