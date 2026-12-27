// 面向大语言模型与 AI 编码助手的产物生成：
// llms.txt 系列、单页 Markdown 副本与 skill references 均从现有页面派生，避免维护第二套文档。
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { normalizeBase } from './site-base.mjs';
import { LOCALES } from '../locales.mjs';
import { SECTIONS, allSlugs } from '../docs-map.mjs';
import { UI } from '../.vitepress/theme/i18n/index.mjs';

export const DEFAULT_ORIGIN = 'https://pengwow.github.io';
export const DEFAULT_BASE = '/KLineGP/';
// 站点产物中的 skill 位置与其在 docs/site 下的源目录
export const SKILL_ROOT = 'ai/skills/klinegp';
export const SKILL_SOURCE_DIR = 'skills/klinegp';
// AI 栏目页本身面向人类读者，不作为 skill 的离线参考资料
const SKILL_EXCLUDED_SLUGS = new Set(['ai-assistants']);
const REPOSITORY_BLOB = 'https://github.com/pengwow/KLineGP/blob/main/';
const URL_SCHEME = /^[a-zA-Z][a-zA-Z0-9+.-]*:/;
const KNOWN_SLUGS = new Set(allSlugs());

export function skillReferenceSlugs() {
  return allSlugs().filter((slug) => !SKILL_EXCLUDED_SLUGS.has(slug));
}

function readRequiredFile(filePath, description) {
  if (!existsSync(filePath)) {
    throw new Error('Missing ' + description + ': ' + filePath);
  }
  return readFileSync(filePath, 'utf8');
}

function matchRequired(source, pattern, description, filePath) {
  const value = pattern.exec(source)?.[1];
  if (!value) throw new Error('Missing ' + description + ' in ' + filePath);
  return value;
}

// 版本与工具链事实从清单文件派生，避免文档与 Cargo 清单漂移。
export function readProjectFacts(siteDir) {
  const repoRoot = resolve(siteDir, '../..');
  const workspaceManifest = join(repoRoot, 'Cargo.toml');
  const workspaceToml = readRequiredFile(workspaceManifest, 'workspace manifest');
  const version = matchRequired(
    workspaceToml,
    /^\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m,
    'workspace version',
    workspaceManifest
  );
  const edition = matchRequired(
    workspaceToml,
    /^\[workspace\.package\][\s\S]*?^edition\s*=\s*"([^"]+)"/m,
    'workspace edition',
    workspaceManifest
  );

  const gpuiManifest = join(repoRoot, 'crates/klinegp-gpui/Cargo.toml');
  const gpuiToml = readRequiredFile(gpuiManifest, 'klinegp-gpui manifest');
  const gpuiPin = matchRequired(gpuiToml, /^gpui\s*=\s*"([^"]+)"/m, 'gpui dependency pin', gpuiManifest);

  const toolchainFile = join(repoRoot, 'rust-toolchain.toml');
  const toolchainToml = readRequiredFile(toolchainFile, 'rust toolchain file');
  const rustChannel = matchRequired(toolchainToml, /^channel\s*=\s*"([^"]+)"/m, 'Rust channel', toolchainFile);

  return { version, edition, gpuiPin, rustChannel };
}

function guideSourceFile(siteDir, locale, slug) {
  const directory = locale.dir ? join(siteDir, locale.dir, 'guide') : join(siteDir, 'guide');
  return join(directory, slug + '.md');
}

function parseFrontmatter(block) {
  const meta = {};
  for (const line of block.split(/\r?\n/)) {
    const colon = line.indexOf(':');
    if (colon === -1) continue;
    const key = line.slice(0, colon).trim();
    let value = line.slice(colon + 1).trim();
    if ((value.startsWith('"') && value.endsWith('"')) || (value.startsWith("'") && value.endsWith("'"))) {
      value = value.slice(1, -1);
    }
    meta[key] = value;
  }
  return meta;
}

export function readGuideDocument(siteDir, locale, slug) {
  const file = guideSourceFile(siteDir, locale, slug);
  const source = readRequiredFile(file, 'guide page');
  const match = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/.exec(source);
  if (!match) throw new Error('Missing frontmatter in ' + file);
  const meta = parseFrontmatter(match[1]);
  if (!meta.title) throw new Error('Missing title in ' + file);
  if (!meta.description) throw new Error('Missing description in ' + file);
  return {
    title: meta.title,
    description: meta.description,
    body: source.slice(match[0].length).trim()
  };
}

export function siteUrl(origin, base, path = '') {
  return `${String(origin).replace(/\/$/, '')}${normalizeBase(base)}${path}`;
}

export function canonicalPageUrl({ origin, base, prefix, slug }) {
  return siteUrl(origin, base, `${prefix}guide/${slug}.html`);
}

// 把页面正文里的同级 .md 链接与相对 HTML 链接改写为绝对站点地址，
// 让抓取到的 Markdown 脱离站点目录后仍可解析。
export function transformGuideMarkdown(body, { origin, base, prefix, slug }) {
  const canonical = canonicalPageUrl({ origin, base, prefix, slug });
  let result = body.replace(
    /\]\(([A-Za-z0-9._-]+)\.md(#[^)\s]+)?\)/g,
    (_match, target, anchor = '') => {
      if (!KNOWN_SLUGS.has(target)) {
        throw new Error(`Unknown guide link target "${target}.md" in page "${slug}"`);
      }
      return `](${canonicalPageUrl({ origin, base, prefix, slug: target })}${anchor})`;
    }
  );
  result = result.replace(/(<a\b[^>]*?\bhref=")([^"]+)(")/g, (match, head, href, tail) => {
    if (!href || href.startsWith('#') || href.startsWith('//') || URL_SCHEME.test(href)) {
      return match;
    }
    return head + new URL(href, canonical).href + tail;
  });
  return result.trim() + '\n';
}

function topicLabel(ui, slug) {
  const topic = ui.site.guideTopics.find((candidate) => candidate.slug === slug);
  if (!topic) throw new Error('Missing guide topic label for ' + slug);
  return topic.label;
}

function sectionLabel(ui, id) {
  const label = ui.site.sectionLabels[id];
  if (!label) throw new Error('Missing section label for ' + id);
  return label;
}

export function renderLlmsIndex({ siteDir, locale, origin, base, facts }) {
  const ui = UI[locale.code];
  if (!ui) throw new Error('Missing UI copy for locale ' + locale.code);
  const prefix = locale.routePrefix;
  const pageUrl = (path) => siteUrl(origin, base, path);

  const lines = [
    '# KLineGP',
    '',
    `> ${ui.site.description}`,
    '',
    'Key facts:',
    `- Release: ${facts.version}`,
    '- Crates: klinegp, klinegp-core, klinegp-gpui',
    `- Dependencies: Rust ${facts.rustChannel} (edition ${facts.edition}), gpui = "${facts.gpuiPin}"`,
    `- Full text: ${pageUrl(prefix + 'llms-full.txt')}`
  ];

  for (const section of SECTIONS) {
    lines.push('', `## ${sectionLabel(ui, section.id)}`, '');
    for (const slug of section.slugs) {
      const doc = readGuideDocument(siteDir, locale, slug);
      lines.push(
        `- [${topicLabel(ui, slug)}](${pageUrl(`${prefix}llms/${slug}.md`)}): ${doc.description}`
      );
    }
  }

  lines.push('', '## Optional', '');
  lines.push(`- [Full text](${pageUrl(prefix + 'llms-full.txt')}): every guide in one file`);
  lines.push(`- [Web Demo](${pageUrl('preview-web/')}): complete browser preview`);
  for (const link of ui.site.projectLinks) {
    lines.push(`- [${link.label}](${REPOSITORY_BLOB}${link.file})`);
  }
  return lines.join('\n') + '\n';
}

export function renderLlmsFull({ siteDir, locale, origin, base, facts }) {
  const ui = UI[locale.code];
  if (!ui) throw new Error('Missing UI copy for locale ' + locale.code);
  const prefix = locale.routePrefix;

  const header = [
    '# KLineGP',
    '',
    `> ${ui.site.description}`,
    '',
    `Release: ${facts.version} · Rust ${facts.rustChannel} (edition ${facts.edition}) · gpui = "${facts.gpuiPin}"`,
    '',
    '## Contents',
    ''
  ];
  for (const slug of allSlugs()) {
    header.push(
      `- [${topicLabel(ui, slug)}](${siteUrl(origin, base, `${prefix}llms/${slug}.md`)})`
    );
  }

  let output = header.join('\n');
  allSlugs().forEach((slug, index) => {
    const doc = readGuideDocument(siteDir, locale, slug);
    const body = transformGuideMarkdown(doc.body, { origin, base, prefix, slug });
    output += (index === 0 ? '\n\n' : '\n\n---\n\n') + body;
  });
  return output.replace(/\n+$/, '') + '\n';
}

export function renderPageMarkdown({ siteDir, locale, slug, origin, base }) {
  const doc = readGuideDocument(siteDir, locale, slug);
  return transformGuideMarkdown(doc.body, {
    origin,
    base,
    prefix: locale.routePrefix,
    slug
  });
}

export function renderSkillReferences({ siteDir, origin = DEFAULT_ORIGIN, base = DEFAULT_BASE }) {
  const locale = LOCALES[0];
  const references = new Map();
  for (const slug of skillReferenceSlugs()) {
    const doc = readGuideDocument(siteDir, locale, slug);
    const body = transformGuideMarkdown(doc.body, {
      origin,
      base,
      prefix: locale.routePrefix,
      slug
    });
    const source = canonicalPageUrl({ origin, base, prefix: locale.routePrefix, slug });
    references.set(slug, `${body}\n---\n\nSource: ${source}\n`);
  }
  return references;
}

export function syncSkillReferences({ siteDir, origin = DEFAULT_ORIGIN, base = DEFAULT_BASE }) {
  const referencesDir = join(siteDir, SKILL_SOURCE_DIR, 'references');
  mkdirSync(referencesDir, { recursive: true });
  const references = renderSkillReferences({ siteDir, origin, base });
  const expected = new Set([...references.keys()].map((slug) => slug + '.md'));
  for (const name of readdirSync(referencesDir)) {
    if (name.endsWith('.md') && !expected.has(name)) rmSync(join(referencesDir, name));
  }
  for (const [slug, content] of references) {
    writeFileSync(join(referencesDir, slug + '.md'), content);
  }
  return [...references.keys()];
}

function writeTreeFile(root, relativePath, contents) {
  const file = join(root, relativePath);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, contents);
}

export function buildAiAssets({ siteDir, outDir, origin = DEFAULT_ORIGIN, base = DEFAULT_BASE }) {
  const outRoot = resolve(outDir);
  mkdirSync(outRoot, { recursive: true });
  const skillDir = join(siteDir, SKILL_SOURCE_DIR);
  if (!existsSync(join(skillDir, 'SKILL.md'))) {
    throw new Error('Missing skill definition: ' + join(skillDir, 'SKILL.md'));
  }
  const facts = readProjectFacts(siteDir);

  for (const locale of LOCALES) {
    const prefix = locale.routePrefix;
    writeTreeFile(
      outRoot,
      prefix + 'llms.txt',
      renderLlmsIndex({ siteDir, locale, origin, base, facts })
    );
    writeTreeFile(
      outRoot,
      prefix + 'llms-full.txt',
      renderLlmsFull({ siteDir, locale, origin, base, facts })
    );
    for (const slug of allSlugs()) {
      writeTreeFile(
        outRoot,
        `${prefix}llms/${slug}.md`,
        renderPageMarkdown({ siteDir, locale, slug, origin, base })
      );
    }
  }

  cpSync(skillDir, join(outRoot, SKILL_ROOT), { recursive: true });
  return { locales: LOCALES.length, pages: allSlugs().length };
}
