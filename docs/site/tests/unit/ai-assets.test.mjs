import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  DEFAULT_BASE,
  DEFAULT_ORIGIN,
  SKILL_SOURCE_DIR,
  buildAiAssets,
  readGuideDocument,
  readProjectFacts,
  renderLlmsIndex,
  renderSkillReferences,
  skillReferenceSlugs
} from '../../scripts/ai-assets.mjs';
import { LOCALES } from '../../locales.mjs';
import { SECTIONS, allSlugs } from '../../docs-map.mjs';
import { UI } from '../../.vitepress/theme/i18n/index.mjs';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const SITE_DIR = resolve(TEST_DIR, '../..');
const FORBIDDEN = new RegExp(['kline', 'charts'].join(''), 'i');
const INTERNAL_PATH = /\/(?:superpowers|adr|research)\//i;
const BENCHMARK_PATH = /\/docs\/benchmarks\//i;
const RELATIVE_MD_LINK = /\]\((?!https?:\/\/)[^)\s]*\.md(?:#[^)]*)?\)/;

function withTempDir(run) {
  const dir = mkdtempSync(join(tmpdir(), 'klinegp-ai-assets-'));
  try {
    return run(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function collectFiles(directory) {
  const files = [];
  for (const name of readdirSync(directory)) {
    const full = join(directory, name);
    if (statSync(full).isDirectory()) files.push(...collectFiles(full));
    else files.push(full);
  }
  return files;
}

function assertClean(text, label) {
  assert.equal(FORBIDDEN.test(text), false, label + ' has forbidden keyword');
  assert.equal(INTERNAL_PATH.test(text), false, label + ' has internal material path');
  assert.equal(BENCHMARK_PATH.test(text), false, label + ' has benchmark record path');
}

function buildToTemp(run) {
  return withTempDir((tmp) => {
    const outDir = join(tmp, 'nested', 'out');
    const origin = 'https://example.test';
    const base = '/docs/KLineGP/';
    const result = buildAiAssets({ siteDir: SITE_DIR, outDir, origin, base });
    return run({ outDir, origin, base, result });
  });
}

test('readProjectFacts matches the repository manifests and the Getting Started guide', () => {
  const facts = readProjectFacts(SITE_DIR);
  assert.deepEqual(facts, {
    version: '0.2.0',
    edition: '2024',
    gpuiPin: '=0.3.0',
    rustChannel: '1.100.0'
  });
  const gettingStarted = readFileSync(join(SITE_DIR, 'guide/getting-started.md'), 'utf8');
  for (const value of [
    facts.version,
    `gpui = "${facts.gpuiPin}"`,
    facts.rustChannel,
    `edition ${facts.edition}`
  ]) {
    assert.ok(gettingStarted.includes(value), 'Getting Started mentions ' + value);
  }
});

test('buildAiAssets writes complete ordered llms.txt indexes for every locale', () => {
  buildToTemp(({ outDir, origin, base, result }) => {
    assert.deepEqual(result, { locales: LOCALES.length, pages: allSlugs().length });
    const facts = readProjectFacts(SITE_DIR);
    const doubledBase = base + base.slice(1);
    const slugs = allSlugs();

    for (const locale of LOCALES) {
      const ui = UI[locale.code];
      const file = join(outDir, locale.routePrefix + 'llms.txt');
      assert.ok(existsSync(file), locale.code + ' llms.txt missing');
      const content = readFileSync(file, 'utf8');
      assert.ok(Buffer.byteLength(content) <= 12 * 1024, locale.code + ' llms.txt size');
      assert.equal(content.split('\n')[0], '# KLineGP');
      assert.ok(content.includes(ui.site.description), locale.code + ' description');
      for (const section of SECTIONS) {
        assert.ok(
          content.includes('## ' + ui.site.sectionLabels[section.id]),
          locale.code + ' section heading ' + section.id
        );
      }
      const linkPattern = new RegExp(
        '\\]\\(' +
          origin.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') +
          base.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') +
          locale.routePrefix +
          'llms/([a-z0-9-]+)\\.md\\)'
      );
      const linkedSlugs = [...content.matchAll(new RegExp(linkPattern.source, 'g'))].map(
        (match) => match[1]
      );
      // Index 与 Optional 各出现一次完整指引，slug 顺序必须与 manifest 一致。
      assert.deepEqual(linkedSlugs.slice(0, slugs.length), slugs, locale.code + ' slug order');
      assert.ok(content.includes('Release: ' + facts.version), locale.code + ' release fact');
      assert.ok(
        content.includes(`Rust ${facts.rustChannel} (edition ${facts.edition}), gpui = "${facts.gpuiPin}"`),
        locale.code + ' toolchain facts'
      );
      assert.equal(content.includes(doubledBase), false, locale.code + ' doubled base');
      for (const match of content.matchAll(/\]\((https:\/\/example\.test[^)]*)\)/g)) {
        assert.ok(match[1].startsWith(origin + base), locale.code + ' absolute link ' + match[1]);
      }
    }
  });
});

test('buildAiAssets writes llms-full.txt with every page H1 and no relative links', () => {
  buildToTemp(({ outDir, base }) => {
    const slugs = allSlugs();
    const doubledBase = base + base.slice(1);
    for (const locale of LOCALES) {
      const file = join(outDir, locale.routePrefix + 'llms-full.txt');
      assert.ok(existsSync(file), locale.code + ' llms-full.txt missing');
      const content = readFileSync(file, 'utf8');
      if (locale.code === 'en') {
        assert.ok(Buffer.byteLength(content) <= 300 * 1024, 'English llms-full.txt size');
      }
      assert.ok(content.includes('## Contents'), locale.code + ' contents');
      for (const slug of slugs) {
        const title = readGuideDocument(SITE_DIR, locale, slug).title;
        assert.ok(content.includes('# ' + title), locale.code + ' missing H1 for ' + slug);
      }
      const separators = content.split('\n\n---\n\n').length - 1;
      assert.equal(separators, slugs.length - 1, locale.code + ' page separators');
      assert.equal(RELATIVE_MD_LINK.test(content), false, locale.code + ' relative md link');
      assert.equal(content.includes('href="../'), false, locale.code + ' relative href');
      assert.equal(content.includes('href="../../'), false, locale.code + ' relative parent href');
      assert.equal(content.includes(doubledBase), false, locale.code + ' doubled base');
      assert.ok(content.endsWith('\n') && !content.endsWith('\n\n'), locale.code + ' trailing newline');
    }
  });
});

test('per-page Markdown rewrites guide links and HTML anchors to absolute site URLs', () => {
  buildToTemp(({ outDir, origin, base }) => {
    const slugs = allSlugs();
    for (const locale of LOCALES) {
      for (const slug of slugs) {
        const file = join(outDir, locale.routePrefix + 'llms/' + slug + '.md');
        assert.ok(existsSync(file), locale.code + '/' + slug + ' md missing');
        const content = readFileSync(file, 'utf8');
        assert.equal(/^---\r?\n/.test(content), false, locale.code + '/' + slug + ' frontmatter');
        assert.equal(RELATIVE_MD_LINK.test(content), false, locale.code + '/' + slug + ' relative md link');
        assert.equal(content.includes('href="../'), false, locale.code + '/' + slug + ' relative href');
        assert.equal(content.includes('href="../../'), false, locale.code + '/' + slug + ' parent href');
      }
      const gettingStarted = readFileSync(
        join(outDir, locale.routePrefix + 'llms/getting-started.md'),
        'utf8'
      );
      assert.ok(
        gettingStarted.includes(
          `${origin}${base}${locale.routePrefix}guide/embedding.html`
        ),
        locale.code + ' absolute guide link'
      );
      const webDemo = readFileSync(join(outDir, locale.routePrefix + 'llms/web-demo.md'), 'utf8');
      assert.ok(
        webDemo.includes(`${origin}${base}preview-web/`),
        locale.code + ' preview link resolves to the shared preview'
      );
      assert.equal(
        webDemo.includes(`${origin}${base}${locale.routePrefix}preview-web/`),
        locale.code === 'en',
        locale.code + ' preview link must not carry a locale prefix'
      );
    }
  });
});

test('generated artifacts and the skill avoid the forbidden keyword and internal paths', () => {
  buildToTemp(({ outDir }) => {
    for (const file of collectFiles(outDir)) {
      assertClean(readFileSync(file, 'utf8'), file);
    }
  });
  const skillFiles = collectFiles(join(SITE_DIR, SKILL_SOURCE_DIR));
  assert.ok(skillFiles.length > 0, 'skill source files exist');
  for (const file of skillFiles) {
    assertClean(readFileSync(file, 'utf8'), file);
  }
});

test('SKILL.md has trigger-only frontmatter, verified facts and complete reference routing', () => {
  const skillFile = join(SITE_DIR, SKILL_SOURCE_DIR, 'SKILL.md');
  assert.ok(existsSync(skillFile), 'SKILL.md exists');
  const source = readFileSync(skillFile, 'utf8');
  assert.ok(source.split(/\r?\n/).length <= 500, 'SKILL.md stays under 500 lines');

  const meta = /^---\r?\n([\s\S]*?)\r?\n---/.exec(source)?.[1] ?? '';
  assert.match(meta, /^name:\s*klinegp$/m);
  const description = (/^description:\s*(.+)$/m.exec(meta)?.[1]?.trim() ?? '').replace(/^"|"$/g, '');
  assert.ok(description.startsWith('Use when'), 'description starts with Use when');
  assert.ok(description.length <= 1024, 'description length');

  const facts = readProjectFacts(SITE_DIR);
  const requiredTokens = [
    'ChartHost',
    'KLineChartView',
    'Series::from_closed',
    'DataLoader',
    'Box::pin',
    'push_tick',
    'set_data',
    'cargo check',
    facts.version,
    `gpui = "${facts.gpuiPin}"`,
    facts.rustChannel,
    `edition ${facts.edition}`,
    'references/embedding.md',
    'references/data-integration.md',
    'references/api-config.md',
    'references/errors.md',
    'references/migration.md'
  ];
  for (const token of requiredTokens) {
    assert.ok(source.includes(token), 'SKILL.md missing token ' + token);
  }

  const referencesDir = join(SITE_DIR, SKILL_SOURCE_DIR, 'references');
  const slugs = skillReferenceSlugs();
  for (const slug of slugs) {
    assert.ok(
      source.includes(`references/${slug}.md`),
      'SKILL.md does not route to references/' + slug + '.md'
    );
  }
  for (const match of source.matchAll(/references\/([a-z0-9-]+)\.md/g)) {
    assert.ok(
      existsSync(join(referencesDir, match[1] + '.md')),
      'SKILL.md points to missing reference ' + match[0]
    );
  }

  const referenceFiles = readdirSync(referencesDir).filter((name) => name.endsWith('.md'));
  assert.deepEqual(
    referenceFiles.map((name) => name.replace(/\.md$/, '')).sort(),
    [...slugs].sort(),
    'references directory matches skillReferenceSlugs'
  );
  assert.ok(!slugs.includes('ai-assistants'), 'AI guide page stays out of the skill references');
});

test('committed skill references match the rendered output byte for byte', () => {
  const referencesDir = join(SITE_DIR, SKILL_SOURCE_DIR, 'references');
  const rendered = renderSkillReferences({ siteDir: SITE_DIR });
  assert.deepEqual([...rendered.keys()], skillReferenceSlugs());
  for (const [slug, content] of rendered) {
    const file = join(referencesDir, slug + '.md');
    assert.ok(existsSync(file), 'missing committed reference ' + slug);
    const disk = readFileSync(file, 'utf8');
    assert.equal(disk, content, 'references/' + slug + '.md drifted; run npm run ai:sync');
    assert.ok(Buffer.byteLength(disk) <= 100 * 1024, 'references/' + slug + '.md size');
    assert.ok(
      disk.includes(`Source: ${DEFAULT_ORIGIN}${DEFAULT_BASE}guide/${slug}.html`),
      'references/' + slug + '.md source line'
    );
  }
});

test('buildAiAssets copies the skill directory into the site output', () => {
  buildToTemp(({ outDir }) => {
    const sourceDir = join(SITE_DIR, SKILL_SOURCE_DIR);
    const outSkillDir = join(outDir, 'ai/skills/klinegp');
    assert.equal(
      readFileSync(join(outSkillDir, 'SKILL.md'), 'utf8'),
      readFileSync(join(sourceDir, 'SKILL.md'), 'utf8')
    );
    const slugs = skillReferenceSlugs();
    for (const slug of slugs) {
      assert.equal(
        readFileSync(join(outSkillDir, 'references', slug + '.md'), 'utf8'),
        readFileSync(join(sourceDir, 'references', slug + '.md'), 'utf8'),
        'copied reference ' + slug
      );
    }
  });
});

test('renderLlmsIndex keeps links valid when the site base is the root', () => {
  const locale = LOCALES[0];
  const facts = readProjectFacts(SITE_DIR);
  const content = renderLlmsIndex({
    siteDir: SITE_DIR,
    locale,
    origin: 'https://example.test',
    base: '/',
    facts
  });
  assert.ok(content.includes('https://example.test/llms/getting-started.md'));
  assert.equal(content.includes('https://example.test//llms'), false);
  assert.ok(content.includes('https://example.test/preview-web/'));
});
