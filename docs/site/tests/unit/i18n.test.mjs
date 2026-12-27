import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';
import { LOCALES, guideSlugs } from '../../locales.mjs';
import { SECTIONS, allSlugs } from '../../docs-map.mjs';
import { UI } from '../../.vitepress/theme/i18n/index.mjs';
import {
  buildLocaleRedirectScript,
  resolveRootRedirect
} from '../../.vitepress/theme/lib/localeDetection.mjs';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const SITE_DIR = resolve(TEST_DIR, '../..');
const BASE = '/KLineGP/';

function flatten(value, path = '', out = new Map()) {
  if (Array.isArray(value)) {
    out.set(path + '.length', 'length:' + value.length);
    value.forEach((item, index) => flatten(item, path + '[' + index + ']', out));
  } else if (value && typeof value === 'object') {
    for (const key of Object.keys(value).sort()) {
      flatten(value[key], path ? path + '.' + key : key, out);
    }
  } else if (typeof value === 'function') {
    out.set(path, 'function:' + value.length);
  } else if (typeof value === 'string') {
    out.set(path, value.trim() ? 'string' : 'string:empty');
  } else {
    out.set(path, typeof value);
  }
  return out;
}

function frontmatter(file) {
  const source = readFileSync(file, 'utf8');
  const block = /^---\r?\n([\s\S]*?)\r?\n---/.exec(source)?.[1];
  assert.ok(block, file + ' has frontmatter');
  return Object.fromEntries(
    block
      .split(/\r?\n/)
      .filter((line) => /^[A-Za-z0-9_-]+:/.test(line))
      .map((line) => {
        const index = line.indexOf(':');
        return [line.slice(0, index), line.slice(index + 1).trim()];
      })
  );
}

function relativeLinks(markdown) {
  return [...markdown.matchAll(/\]\(([^)#\s]+\.md)(?:#[^)]+)?\)/g)]
    .map((match) => match[1])
    .filter((target) => !target.includes('://'));
}

function fenceCount(markdown) {
  return (markdown.match(/^```/gm) || []).length;
}

test('locale registry contains the eight agreed locales with unique routes', () => {
  assert.deepEqual(
    LOCALES.map((locale) => locale.code),
    ['en', 'zh', 'ja', 'ko', 'de', 'fr', 'es', 'pt-br']
  );
  for (const field of ['key', 'code', 'dir', 'routePrefix', 'path', 'lang', 'label', 'shortLabel']) {
    const values = LOCALES.map((locale) => locale[field]);
    assert.equal(new Set(values).size, values.length, field + ' must be unique');
  }
  for (const locale of LOCALES) {
    assert.equal(locale.path, '/' + locale.routePrefix, locale.code + ' path');
    assert.equal(locale.path.endsWith('/'), true, locale.code + ' path ends with slash');
    assert.equal(locale.dir, locale.routePrefix.replace(/\/$/, ''), locale.code + ' directory');
  }
  assert.deepEqual(guideSlugs(), allSlugs());
  assert.deepEqual(
    SECTIONS.map((section) => section.id),
    ['start', 'features', 'reference', 'ai', 'project']
  );
  for (const section of SECTIONS) {
    assert.ok(section.slugs.length > 0, section.id + ' must include pages');
  }
});

test('every locale has a home and all translated guides matching its UI titles', () => {
  const slugs = guideSlugs();
  const english = Object.fromEntries(
    slugs.map((slug) => [slug, readFileSync(resolve(SITE_DIR, 'guide', slug + '.md'), 'utf8')])
  );
  for (const locale of LOCALES) {
    const dir = locale.dir ? resolve(SITE_DIR, locale.dir) : SITE_DIR;
    assert.ok(readdirSync(dir).includes('index.md'), locale.code + ' index.md');
    const home = frontmatter(resolve(dir, 'index.md'));
    assert.equal(home.layout, 'home', locale.code + ' home layout');
    assert.equal(home.pageClass, 'home-deep-tape', locale.code + ' home class');
    assert.equal(home.markdownStyles, 'false', locale.code + ' home markdownStyles');

    const topics = new Map(UI[locale.code].site.guideTopics.map((topic) => [topic.slug, topic.label]));
    assert.deepEqual([...topics.keys()], slugs, locale.code + ' guide topic order');
    for (const slug of slugs) {
      const file = resolve(dir, 'guide', slug + '.md');
      const source = readFileSync(file, 'utf8');
      const meta = frontmatter(file);
      assert.ok(meta.description, locale.code + '/' + slug + ' description');
      assert.equal(meta.title, topics.get(slug), locale.code + '/' + slug + ' sidebar title');
      const h1 = /^# (.+)$/m.exec(source)?.[1]?.trim();
      assert.equal(h1, meta.title, locale.code + '/' + slug + ' H1');
      assert.equal(
        fenceCount(source),
        fenceCount(english[slug]),
        locale.code + '/' + slug + ' code fence parity'
      );
      for (const target of relativeLinks(source)) {
        const relativeDir = locale.dir ? resolve(SITE_DIR, locale.dir, 'guide') : resolve(SITE_DIR, 'guide');
        assert.ok(
          readdirSync(relativeDir).includes(target),
          locale.code + '/' + slug + ' link target ' + target + ' exists'
        );
      }
      const routeDir = locale.dir ? '/' + locale.dir + '/guide/' : '/guide/';
      for (const match of source.matchAll(/href="(\.\.\/[^"]*)"/g)) {
        const resolved = posix.resolve(routeDir, match[1]);
        // 页面里的相对 HTML 链接只能指向真实发布的产物（预览页、llms 系列或 skill）。
        // llms 系列按语言前缀发布；skill 只有根路径一份。
        const unprefixed = resolved.replace(/^\/(?:zh|ja|ko|de|fr|es|pt-br)\//, '/');
        const published =
          resolved === '/preview-web' ||
          resolved.startsWith('/preview-web/') ||
          resolved.startsWith('/ai/skills/klinegp/') ||
          unprefixed === '/llms.txt' ||
          unprefixed === '/llms-full.txt' ||
          unprefixed.startsWith('/llms/');
        assert.ok(
          published,
          locale.code + '/' + slug + ' relative link resolves to a published asset: ' + match[1] + ' -> ' + resolved
        );
      }
    }
  }
});

test('all locale UI modules have identical shape, non-empty strings and matching function arity', () => {
  const reference = flatten(UI.en);
  for (const locale of LOCALES) {
    const copy = UI[locale.code];
    assert.ok(copy, locale.code + ' UI module');
    assert.deepEqual(
      [...flatten(copy).entries()],
      [...reference.entries()],
      locale.code + ' UI keys and value types match English'
    );
    assert.equal(copy.home.installCommand, 'cargo add klinegp', locale.code + ' install command');
    // 外链数量由各 locale 形状一致保证，这里只校验非空、唯一与非空字段。
    const projectLinks = copy.site.projectLinks;
    assert.ok(projectLinks.length > 0, locale.code + ' has project links');
    for (const link of projectLinks) {
      assert.ok(link.file?.trim(), locale.code + ' project link file');
      assert.ok(link.label?.trim(), locale.code + ' project link label');
    }
    assert.equal(
      new Set(projectLinks.map((link) => link.file)).size,
      projectLinks.length,
      locale.code + ' project link files are unique'
    );
    assert.equal(
      new Set(projectLinks.map((link) => link.label)).size,
      projectLinks.length,
      locale.code + ' project link labels are unique'
    );
    for (const section of SECTIONS) {
      assert.ok(copy.site.sectionLabels[section.id], locale.code + ' section label ' + section.id);
    }
    assert.match(copy.home.railSummary, /8/, locale.code + ' mentions eight languages');
    assert.equal(copy.terminal.timeAriaLive('1m', '5m').includes('1m'), true);
    assert.equal(copy.terminal.timeAriaLive('1m', '5m').includes('5m'), true);
  }
});

test('browser language resolution honors preferences, supported locales and the root-only policy', () => {
  const redirect = (pathname, languages, storedLocale = null, base = BASE) =>
    resolveRootRedirect({ pathname, base, storedLocale, languages, locales: LOCALES });

  assert.equal(redirect(BASE, ['ja-JP']), BASE + 'ja/');
  assert.equal(redirect(BASE, ['zh-TW', 'en-US']), BASE + 'zh/');
  assert.equal(redirect(BASE, ['pt-PT']), BASE + 'pt-br/');
  assert.equal(redirect(BASE, ['ru-RU', 'fr-CA']), BASE + 'fr/');
  assert.equal(redirect(BASE, ['ru-RU']), '');
  assert.equal(redirect(BASE, ['en-US']), '');
  assert.equal(redirect(BASE + 'index.html', ['ko-KR']), BASE + 'ko/');
  assert.equal(redirect(BASE, ['ja-JP'], 'de'), BASE + 'de/');
  assert.equal(redirect(BASE, ['ja-JP'], 'en'), '');
  assert.equal(redirect(BASE, ['ja-JP'], 'unknown'), BASE + 'ja/');
  assert.equal(redirect(BASE + 'guide/getting-started.html', ['ja-JP']), '');
  assert.equal(redirect(BASE + 'zh/', ['ja-JP']), '');
  assert.equal(redirect('/', ['ja-JP'], null, '/'), '/ja/');
});

function runRedirectScript({ pathname = BASE, storedLocale = null, languages = ['ja-JP'] } = {}) {
  let replaced = null;
  const script = buildLocaleRedirectScript({ base: BASE });
  assert.equal(script.includes('</script>'), false);
  const sandbox = {
    window: {
      location: {
        pathname,
        search: '?from=test',
        hash: '#hero',
        replace: (url) => { replaced = url; }
      },
      localStorage: {
        getItem: (key) => (key === 'klinegp-locale' ? storedLocale : null)
      }
    },
    navigator: { languages, language: languages[0] }
  };
  runInNewContext(script, sandbox);
  return replaced;
}

test('the generated inline redirect script runs with location, localStorage and navigator', () => {
  assert.equal(runRedirectScript(), BASE + 'ja/?from=test#hero');
  assert.equal(runRedirectScript({ languages: ['en-US'] }), null);
  assert.equal(runRedirectScript({ languages: ['ja-JP'], storedLocale: 'en' }), null);
  assert.equal(runRedirectScript({ languages: ['ja-JP'], storedLocale: 'es' }), BASE + 'es/?from=test#hero');
  assert.equal(
    runRedirectScript({ pathname: BASE + 'guide/getting-started.html', languages: ['ja-JP'] }),
    null
  );
});
