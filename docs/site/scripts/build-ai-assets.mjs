import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import {
  DEFAULT_BASE,
  DEFAULT_ORIGIN,
  buildAiAssets,
  syncSkillReferences
} from './ai-assets.mjs';

const siteDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const USAGE = 'Usage: node scripts/build-ai-assets.mjs [--sync-skill] [--out <dir>] [--help]';

function parseArgs(argv) {
  const options = { syncSkill: false, out: null, help: false };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--help' || arg === '-h') {
      options.help = true;
      continue;
    }
    if (arg === '--sync-skill') {
      options.syncSkill = true;
      continue;
    }
    if (arg === '--out') {
      const value = argv[index + 1];
      index += 1;
      if (value === undefined || value === '') throw new Error('Missing value for --out');
      options.out = value;
      continue;
    }
    if (arg.startsWith('--out=')) {
      const value = arg.slice('--out='.length);
      if (value === '') throw new Error('Missing value for --out');
      options.out = value;
      continue;
    }
    throw new Error('Unknown argument: ' + arg);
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
    } else if (options.syncSkill) {
      // 提交进仓库的 references 必须与部署环境无关，固定使用默认 origin/base。
      const slugs = syncSkillReferences({ siteDir });
      process.stdout.write(`Synced ${slugs.length} skill references for KLineGP.\n`);
    } else {
      const outDir = options.out ? resolve(options.out) : join(siteDir, '.vitepress/dist');
      if (!existsSync(join(outDir, 'index.html'))) {
        throw new Error(
          'Missing ' + join(outDir, 'index.html') + ': run "vitepress build" before generating AI assets.'
        );
      }
      const result = buildAiAssets({
        siteDir,
        outDir,
        origin: process.env.SITE_ORIGIN ?? DEFAULT_ORIGIN,
        base: process.env.SITE_BASE_PATH ?? DEFAULT_BASE
      });
      process.stdout.write(
        `Generated llms.txt artifacts for ${result.locales} locales and ${result.pages} pages in ${outDir}\n`
      );
    }
  } catch (error) {
    process.stderr.write(error.message + '\n');
    process.exitCode = 1;
  }
}
