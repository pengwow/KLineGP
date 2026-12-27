import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { normalizeBase } from './site-base.mjs';
import { LOCALES } from '../locales.mjs';
import { allSlugs } from '../docs-map.mjs';
import { SKILL_ROOT, skillReferenceSlugs } from './ai-assets.mjs';

const GUIDE_SLUGS = allSlugs();
const SKILL_REFERENCE_SLUGS = skillReferenceSlugs();

const REQUIRED_SITE_ENTRIES = [
  ...LOCALES.map((locale) => locale.routePrefix + 'index.html'),
  'preview-web/index.html',
  ...LOCALES.flatMap((locale) =>
    GUIDE_SLUGS.map((slug) => locale.routePrefix + 'guide/' + slug + '.html')
  ),
  ...LOCALES.flatMap((locale) => [
    locale.routePrefix + 'llms.txt',
    locale.routePrefix + 'llms-full.txt',
    ...GUIDE_SLUGS.map((slug) => locale.routePrefix + 'llms/' + slug + '.md')
  ]),
  SKILL_ROOT + '/SKILL.md',
  ...SKILL_REFERENCE_SLUGS.map((slug) => SKILL_ROOT + '/references/' + slug + '.md')
];

const INTERNAL_DIRECTORIES = new Set(['superpowers', 'adr', 'research']);
const OLD_ROOT_DEMO_BUNDLE = /^klinegp-preview-web.*\.(?:js|wasm)$/;
const URL_SCHEME = /^[a-zA-Z][a-zA-Z0-9+.-]*:/;

const USAGE = 'Usage: node scripts/check-site.mjs <root> [--base <path>]';

function statOrNull(filePath) {
  try {
    return statSync(filePath);
  } catch {
    return null;
  }
}

function isFile(filePath) {
  const stat = statOrNull(filePath);
  return Boolean(stat && stat.isFile());
}

function isDirectory(filePath) {
  const stat = statOrNull(filePath);
  return Boolean(stat && stat.isDirectory());
}

function collectFiles(directory) {
  const files = [];
  for (const name of readdirSync(directory)) {
    const full = join(directory, name);
    const stat = statOrNull(full);
    if (!stat) continue;
    if (stat.isDirectory()) files.push(...collectFiles(full));
    else if (stat.isFile()) files.push(full);
  }
  return files;
}

function directoryHasFiles(directory) {
  for (const name of readdirSync(directory)) {
    const full = join(directory, name);
    const stat = statOrNull(full);
    if (!stat) continue;
    if (stat.isFile()) return true;
    if (stat.isDirectory() && directoryHasFiles(full)) return true;
  }
  return false;
}

function checkReference(attribute, value, relativePath, base, errors) {
  if (!value || !value.startsWith('/')) return;
  if (value.startsWith('//') || URL_SCHEME.test(value)) return;
  if (base === '/') return;

  const doubledBase = base + base.slice(1);
  if (value.includes(doubledBase)) {
    errors.push(
      relativePath +
        ': ' +
        attribute +
        '="' +
        value +
        '" repeats the site base prefix ' +
        base
    );
    return;
  }
  if (!value.startsWith(base)) {
    errors.push(
      relativePath +
        ': ' +
        attribute +
        '="' +
        value +
        '" does not start with the site base ' +
        base
    );
  }
}

function checkHtmlReferences(filePath, relativePath, base, errors) {
  const html = readFileSync(filePath, 'utf8').replace(/<!--[\s\S]*?-->/g, '');
  const tagPattern = /<[a-zA-Z][^>]*>/g;
  const attributePattern =
    /(?:^|\s)(href|src)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>]+))/gi;

  for (const tagMatch of html.matchAll(tagPattern)) {
    const tag = tagMatch[0];
    for (const match of tag.matchAll(attributePattern)) {
      const attribute = match[1].toLowerCase();
      const value = (match[2] ?? match[3] ?? match[4] ?? '').trim();
      checkReference(attribute, value, relativePath, base, errors);
    }
  }
}

export function validateSite(rootDir, base = '/KLineGP/') {
  const root = resolve(rootDir);
  const normalizedBase = normalizeBase(base);
  const errors = [];

  if (!isDirectory(root)) {
    return ['Site root is not a readable directory: ' + rootDir];
  }

  for (const entry of REQUIRED_SITE_ENTRIES) {
    if (!isFile(join(root, entry))) {
      errors.push('Missing required site entry: ' + entry);
    }
  }

  const assetsDir = join(root, 'assets');
  if (!existsSync(assetsDir) || !isDirectory(assetsDir)) {
    errors.push('Missing generated docs assets directory: assets/');
  } else if (!directoryHasFiles(assetsDir)) {
    errors.push('Generated docs assets directory is empty: assets/');
  }

  for (const file of collectFiles(root)) {
    const relativePath = relative(root, file).split(sep).join('/');
    const segments = relativePath.split('/');
    const name = segments[segments.length - 1];
    const directorySegments = segments.slice(0, -1);

    if (directorySegments.some((segment) => INTERNAL_DIRECTORIES.has(segment))) {
      errors.push('Internal material must not be published: ' + relativePath);
    }
    if (
      directorySegments.includes('benchmarks') &&
      name.toLowerCase().endsWith('.json')
    ) {
      errors.push('Benchmark record must not be published: ' + relativePath);
    }
    if (directorySegments.length === 0 && OLD_ROOT_DEMO_BUNDLE.test(name)) {
      errors.push('Old root-level preview bundle must not be published: ' + relativePath);
    }
    if (name.toLowerCase().endsWith('.html')) {
      checkHtmlReferences(file, relativePath, normalizedBase, errors);
    }
  }

  return errors;
}

function parseArgs(argv) {
  const options = { root: null, base: null, help: false };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--help' || arg === '-h') {
      options.help = true;
      continue;
    }
    if (arg === '--base') {
      const value = argv[index + 1];
      index += 1;
      if (value === undefined || value === '') throw new Error('Missing value for --base');
      options.base = value;
      continue;
    }
    if (arg.startsWith('--base=')) {
      const value = arg.slice('--base='.length);
      if (value === '') throw new Error('Missing value for --base');
      options.base = value;
      continue;
    }
    if (arg.startsWith('-')) throw new Error('Unknown option: ' + arg);
    if (options.root === null) options.root = arg;
    else throw new Error('Unexpected argument: ' + arg);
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
    } else if (!options.root) {
      process.stderr.write('Missing site root.\n' + USAGE + '\n');
      process.exitCode = 1;
    } else {
      const base = options.base ?? process.env.SITE_BASE_PATH ?? '/KLineGP/';
      const errors = validateSite(options.root, base);
      if (errors.length > 0) {
        for (const error of errors) process.stderr.write(error + '\n');
        process.exitCode = 1;
      } else {
        process.stdout.write(
          'Site check passed for ' +
            resolve(options.root) +
            ' (base ' +
            normalizeBase(base) +
            ').\n'
        );
      }
    }
  } catch (error) {
    process.stderr.write(error.message + '\n');
    process.exitCode = 1;
  }
}
