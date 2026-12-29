import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(TEST_DIR, '../../../..');
const SITE_DIR = join(REPO_ROOT, 'docs', 'site');

const DOCS_CENTER = 'https://pengwow.github.io/KLineGP/';
const DOCS_CENTER_ZH = DOCS_CENTER + 'zh/';
const FULL_DEMO = DOCS_CENTER + 'preview-web/';

const ROOT_README = 'README.md';
const ZH_README = 'README.zh-CN.md';
const PREVIEW_README = 'demo/preview-web/README.md';
const PREVIEW_IMAGE = 'demo/preview-web/assets/readme-overview.jpg';

const GITHUB_FILE_LINK =
  /https:\/\/github\.com\/pengwow\/KLineGP\/(?:blob|tree)\/main\/([^\s<>"')\]]+)/g;
const PREVIEW_CLAIM = /web\s*preview|web\s*预览|online\s*preview|web\s*demo|web\s*演示|在线预览|预览站/i;

function read(relativePath) {
  return readFileSync(join(REPO_ROOT, relativePath), 'utf8');
}

function collectSiteMarkdown(directory) {
  const files = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    if (
      entry.name === 'node_modules' ||
      entry.name === '.vitepress' ||
      entry.name === 'test-results' ||
      entry.name === 'playwright-report'
    ) {
      continue;
    }
    const absolute = join(directory, entry.name);
    if (entry.isDirectory()) {
      files.push(...collectSiteMarkdown(absolute));
    } else if (entry.isFile() && entry.name.toLowerCase().endsWith('.md')) {
      files.push(absolute);
    }
  }
  return files;
}

const SITE_MARKDOWN = collectSiteMarkdown(SITE_DIR)
  .map((file) => relative(REPO_ROOT, file).split('\\').join('/'))
  .sort();
const DOCUMENTS = [ROOT_README, ZH_README, PREVIEW_README, ...SITE_MARKDOWN];
const TEXT = Object.fromEntries(DOCUMENTS.map((file) => [file, read(file)]));

function hasLinkTo(text, url) {
  return (
    text.includes('](' + url + ')') ||
    text.includes('](<' + url + '>)') ||
    text.includes('<' + url + '>')
  );
}

function rootReadmes() {
  return [
    [ROOT_README, TEXT[ROOT_README]],
    [ZH_README, TEXT[ZH_README]]
  ];
}

test('GitHub blob and tree links resolve to repository paths', () => {
  let checked = 0;

  for (const file of DOCUMENTS) {
    const text = TEXT[file];
    for (const match of text.matchAll(GITHUB_FILE_LINK)) {
      let raw = match[1].replace(/[.,;:]+$/, '');
      const cut = [raw.indexOf('?'), raw.indexOf('#')].filter((index) => index !== -1);
      if (cut.length > 0) raw = raw.slice(0, Math.min(...cut));

      let decoded;
      try {
        decoded = decodeURIComponent(raw);
      } catch (error) {
        assert.fail(file + ': invalid percent-encoding in GitHub link ' + match[0] + ' (' + error.message + ')');
      }

      assert.ok(decoded.length > 0, file + ': empty repository path in ' + match[0]);
      assert.ok(!decoded.split('/').includes('..'), file + ': repository path escapes the root: ' + match[0]);

      const absolute = resolve(REPO_ROOT, decoded);
      const rel = relative(REPO_ROOT, absolute);
      assert.ok(
        rel !== '' && !rel.startsWith('..') && !isAbsolute(rel),
        file + ': repository path escapes the root: ' + match[0]
      );
      assert.ok(existsSync(absolute), file + ': linked repository path does not exist: ' + decoded);
      checked += 1;
    }
  }

  assert.ok(checked > 0, 'expected at least one GitHub repository link in the documentation');
});

test('root READMEs put docs at the site root and link the full demo under /preview-web/', () => {
  for (const [label, text] of rootReadmes()) {
    assert.ok(hasLinkTo(text, DOCS_CENTER), label + ' must link the English docs center at ' + DOCS_CENTER);
    assert.ok(hasLinkTo(text, DOCS_CENTER_ZH), label + ' must link the Chinese docs center at ' + DOCS_CENTER_ZH);
    assert.ok(hasLinkTo(text, FULL_DEMO), label + ' must link the full Web Demo at ' + FULL_DEMO);
  }

  const english = TEXT[ROOT_README];
  const chinese = TEXT[ZH_README];
  assert.match(english, /documentation center[^\n]*site root/i);
  assert.match(chinese, /文档中心[^\n]*站点根路径/);

  // The primary docs target is the root in English and /zh/ in Chinese.
  assert.ok(english.indexOf('](' + DOCS_CENTER + ')') < english.indexOf('](' + DOCS_CENTER_ZH + ')'));
  assert.ok(chinese.indexOf('](' + DOCS_CENTER_ZH + ')') < chinese.indexOf('](' + DOCS_CENTER + ')'));
});

test('root READMEs never present the project root as the Web demo', () => {
  for (const [label, text] of rootReadmes()) {
    for (const line of text.split(/\r?\n/)) {
      const linksRootDocs = hasLinkTo(line, DOCS_CENTER) || hasLinkTo(line, DOCS_CENTER_ZH);
      if (linksRootDocs && PREVIEW_CLAIM.test(line)) {
        assert.fail(
          label + ' links the documentation root on a line that also presents it as a preview/demo: ' + line.trim()
        );
      }
    }
  }
});

test('documentation removes the retired preview deploy variable and workflow', () => {
  for (const file of DOCUMENTS) {
    assert.ok(
      !TEXT[file].includes('PREVIEW_PUBLIC_URL'),
      file + ' must not mention PREVIEW_PUBLIC_URL'
    );
    assert.ok(
      !TEXT[file].includes('preview-web.yml'),
      file + ' must not mention preview-web.yml; the sole Pages workflow is pages.yml'
    );
  }
});

test('preview README documents embed mode and the klinegp-preview bridge', () => {
  const text = TEXT[PREVIEW_README];

  for (const needle of [
    '.github/workflows/pages.yml',
    'SITE_BASE_PATH',
    'embed=1',
    'klinegp-preview',
    '"version": 1',
    'setPlaying',
    'setTheme',
    'setPeriod',
    'setSpeed',
    'reset',
    'ready',
    'state',
    'error',
    'graphics',
    'wasm',
    'network',
    'boot',
    'requestId',
    'targetOrigin',
    'window.location.origin',
    'window.parent',
    'iframe.contentWindow',
    '1280×596',
    '2 秒',
    '60 秒',
    'dark',
    'light',
    '1m',
    '5m',
    '15m',
    '30m',
    '1h',
    '4h',
    '1d',
    '1w',
    '1M',
    '1x',
    '4x',
    '16x'
  ]) {
    assert.ok(text.includes(needle), 'preview README must document ' + JSON.stringify(needle));
  }

  // Strict same-origin origin/source checks on both sides of the bridge.
  assert.ok(
    text.includes('event.origin === window.location.origin'),
    'preview README must document the same-origin origin check'
  );
  assert.ok(
    text.includes('event.source === window.parent'),
    'preview README must document the iframe source check against the parent window'
  );
  assert.ok(
    text.includes('event.source === iframe.contentWindow'),
    'preview README must document the host source check against the current iframe window'
  );

  // The host must state the no-wildcard targetOrigin rule and never show a wildcard example.
  assert.match(text, /targetOrigin/i);
  assert.doesNotMatch(text, /postMessage\([^)\n]*,\s*['"]\*['"]\s*\)/);
  assert.doesNotMatch(text, /targetOrigin\s*[:=]\s*['"]\*['"]/);
  assert.match(text, /eval/i);
});

test('preview README release build examples target their derived preview bases', () => {
  const text = TEXT[PREVIEW_README];
  const commandLines = text
    .split(/\r?\n/)
    .filter((line) => line.includes('trunk build --release'));

  assert.ok(commandLines.length > 0, 'expected a trunk release build example');
  assert.ok(
    commandLines.some((line) => line.includes('--public-url /KLineGP/preview-web/')),
    'expected a release build example for /KLineGP/preview-web/'
  );
  for (const line of commandLines) {
    assert.ok(
      line.includes('--public-url /KLineGP/preview-web/') ||
        line.includes('--public-url /KLineGP/preview-tui/'),
      'release build example must target a derived preview base: ' + line
    );
    assert.ok(
      !/--public-url\s+\/KLineGP\/\s*$/.test(line),
      'release build example must not target the project root: ' + line
    );
  }

  assert.match(text, /SITE_BASE_PATH/);
  assert.match(text, /自定义域名/);
  assert.match(text, /\/preview-web\//);
  assert.match(text, /SITE_BASE_PATH[^\n]*\/[^\n]*preview-web\//);
});

test('root READMEs keep the real preview screenshot and required project links', () => {
  assert.ok(existsSync(join(REPO_ROOT, PREVIEW_IMAGE)), 'the existing preview screenshot must remain');

  for (const [label, text] of rootReadmes()) {
    for (const target of [
      'CHANGELOG.md',
      'docs/benchmark.md',
      'docs/releasing.md',
      'demo/preview-web/README.md',
      'demo/preview-desktop/README.md',
      'LICENSE',
      PREVIEW_IMAGE
    ]) {
      assert.ok(hasLinkTo(text, target), label + ' must link ' + target);
    }

    const images = [...text.matchAll(/!\[[^\]]*\]\(([^)]+)\)/g)].map((match) => match[1]);
    assert.deepEqual(images, [PREVIEW_IMAGE], label + ' must embed exactly the one real Web preview screenshot');
  }
});

test('root Cargo.toml homepage remains the docs center root', () => {
  const cargo = read('Cargo.toml');
  assert.match(cargo, /^homepage = "https:\/\/pengwow\.github\.io\/KLineGP\/"$/m);
});
