import test from 'node:test';
import assert from 'node:assert/strict';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { assembleSite } from '../../scripts/assemble-site.mjs';
import { validateSite } from '../../scripts/check-site.mjs';
import { LOCALES } from '../../locales.mjs';
import { allSlugs } from '../../docs-map.mjs';
import { SKILL_ROOT, skillReferenceSlugs } from '../../scripts/ai-assets.mjs';

const GUIDE_SLUGS = allSlugs();
const SKILL_REFERENCE_SLUGS = skillReferenceSlugs();
const DEFAULT_BASE = '/KLineGP/';

function writeTreeFile(root, relativePath, contents) {
  const file = join(root, relativePath);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, contents);
}

function htmlPage(base, extraBody = '') {
  return [
    '<!doctype html>',
    '<html lang="en">',
    '<head>',
    '<link rel="stylesheet" href="' + base + 'assets/app.css">',
    '</head>',
    '<body>',
    extraBody,
    '<a href="' + base + 'guide/getting-started.html">Guide</a>',
    '<a href="https://example.com/external">External</a>',
    '<a href="//example.com/protocol-relative">Protocol relative</a>',
    '<a href="mailto:someone@example.com">Mail</a>',
    '<a href="#main">Skip</a>',
    '<a href="guide/embedding.html">Relative</a>',
    '<div data-href="/not-an-href" data-src="/not-a-src"></div>',
    '</body>',
    '</html>',
    ''
  ].join('\n');
}

function writeDocsFixture(docsDir, base = DEFAULT_BASE) {
  for (const locale of LOCALES) {
    writeTreeFile(docsDir, locale.routePrefix + 'index.html', htmlPage(base));
    for (const slug of GUIDE_SLUGS) {
      writeTreeFile(
        docsDir,
        locale.routePrefix + 'guide/' + slug + '.html',
        htmlPage(base)
      );
    }
  }
  writeTreeFile(docsDir, 'llms.txt', '# KLineGP\n');
  writeTreeFile(docsDir, 'llms-full.txt', '# KLineGP\n');
  for (const slug of GUIDE_SLUGS) {
    writeTreeFile(docsDir, 'llms/' + slug + '.md', '# KLineGP\n');
  }
  writeTreeFile(docsDir, SKILL_ROOT + '/SKILL.md', '---\nname: klinegp\n---\n');
  for (const slug of SKILL_REFERENCE_SLUGS) {
    writeTreeFile(docsDir, SKILL_ROOT + '/references/' + slug + '.md', '# KLineGP\n');
  }
  writeTreeFile(docsDir, 'assets/app.css', 'body { color: #fff; }\n');
  writeTreeFile(docsDir, 'assets/app.js', 'export {};\n');
}

function writePreviewFixture(previewDir, base = DEFAULT_BASE) {
  writeTreeFile(
    previewDir,
    'index.html',
    [
      '<!doctype html>',
      '<html lang="en">',
      '<head>',
      '<script type="module" src="' + base + 'preview-web/klinegp-preview-web-test.js"></script>',
      '<link rel="icon" href="favicon.svg">',
      '</head>',
      '<body><div id="app"></div></body>',
      '</html>',
      ''
    ].join('\n')
  );
  writeTreeFile(previewDir, 'klinegp-preview-web-test.js', 'export const ready = true;\n');
}

function writePreviewTuiFixture(previewTuiDir, base = DEFAULT_BASE) {
  writeTreeFile(
    previewTuiDir,
    'index.html',
    [
      '<!doctype html>',
      '<html lang="en">',
      '<head>',
      '<script type="module" src="' + base + 'preview-tui/klinegp-preview-tui-web-test.js"></script>',
      '<link rel="icon" href="favicon.svg">',
      '</head>',
      '<body><div id="app"></div></body>',
      '</html>',
      ''
    ].join('\n')
  );
  writeTreeFile(previewTuiDir, 'klinegp-preview-tui-web-test.js', 'export const ready = true;\n');
}

function writeValidSite(siteDir, base = DEFAULT_BASE) {
  writeDocsFixture(siteDir, base);
  writePreviewFixture(join(siteDir, 'preview-web'), base);
  writePreviewTuiFixture(join(siteDir, 'preview-tui'), base);
  writeTreeFile(siteDir, 'hashmap.json', '{"index.html":"abc"}\n');
}

function withTempDir(run) {
  const dir = mkdtempSync(join(tmpdir(), 'klinegp-site-test-'));
  try {
    return run(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test('assembleSite copies docs to the root, previews to preview-web/preview-tui and clears stale output', () => {
  withTempDir((tmp) => {
    const docsDir = join(tmp, 'docs-dist');
    const previewDir = join(tmp, 'preview-dist');
    const previewTuiDir = join(tmp, 'preview-tui-dist');
    const outDir = join(tmp, 'merged', '_site');
    writeDocsFixture(docsDir);
    writePreviewFixture(previewDir);
    writePreviewTuiFixture(previewTuiDir);
    writeTreeFile(outDir, 'stale.txt', 'old output\n');
    writeTreeFile(outDir, 'assets/stale.js', 'old asset\n');

    const result = assembleSite({ docsDir, previewDir, previewTuiDir, outDir, base: 'KLineGP' });

    assert.deepEqual(result, { outDir: resolve(outDir), base: DEFAULT_BASE });
    assert.equal(
      readFileSync(join(outDir, 'index.html'), 'utf8'),
      readFileSync(join(docsDir, 'index.html'), 'utf8')
    );
    assert.ok(existsSync(join(outDir, 'zh/index.html')));
    for (const slug of GUIDE_SLUGS) {
      assert.ok(existsSync(join(outDir, 'guide/' + slug + '.html')));
      assert.ok(existsSync(join(outDir, 'zh/guide/' + slug + '.html')));
    }
    assert.ok(existsSync(join(outDir, 'assets/app.css')));
    assert.ok(existsSync(join(outDir, 'assets/app.js')));
    assert.equal(
      readFileSync(join(outDir, 'preview-web/index.html'), 'utf8'),
      readFileSync(join(previewDir, 'index.html'), 'utf8')
    );
    assert.ok(existsSync(join(outDir, 'preview-web/klinegp-preview-web-test.js')));
    assert.equal(
      readFileSync(join(outDir, 'preview-tui/index.html'), 'utf8'),
      readFileSync(join(previewTuiDir, 'index.html'), 'utf8')
    );
    assert.ok(existsSync(join(outDir, 'preview-tui/klinegp-preview-tui-web-test.js')));
    assert.equal(existsSync(join(outDir, 'stale.txt')), false);
    assert.equal(existsSync(join(outDir, 'assets/stale.js')), false);
    assert.ok(existsSync(join(docsDir, 'index.html')), 'source docs must remain intact');
  });
});

test('assembleSite returns the resolved outDir and the normalized base', () => {
  withTempDir((tmp) => {
    const docsDir = join(tmp, 'docs');
    const previewDir = join(tmp, 'preview');
    const previewTuiDir = join(tmp, 'preview-tui');
    const outDir = join(tmp, 'out');
    writeDocsFixture(docsDir, '/docs/KLineGP/');
    writePreviewFixture(previewDir, '/docs/KLineGP/');
    writePreviewTuiFixture(previewTuiDir, '/docs/KLineGP/');

    const result = assembleSite({ docsDir, previewDir, previewTuiDir, outDir, base: '/docs/KLineGP' });

    assert.equal(result.outDir, resolve(outDir));
    assert.equal(result.base, '/docs/KLineGP/');
  });
});

const missingEntryCases = [
  {
    name: 'docs index.html',
    remove: (dirs) => rmSync(join(dirs.docsDir, 'index.html')),
    expected: /index\.html/,
    absent: /(?:zh|preview-web)\/index\.html/
  },
  {
    name: 'zh/index.html',
    remove: (dirs) => rmSync(join(dirs.docsDir, 'zh/index.html')),
    expected: /zh\/index\.html/,
    absent: /preview-web\/index\.html/
  },
  {
    name: 'preview-web/index.html',
    remove: (dirs) => rmSync(join(dirs.previewDir, 'index.html')),
    expected: /preview-web\/index\.html/,
    absent: null
  },
  {
    name: 'preview-tui/index.html',
    remove: (dirs) => rmSync(join(dirs.previewTuiDir, 'index.html')),
    expected: /preview-tui\/index\.html/,
    absent: /preview-web\/index\.html/
  }
];

for (const scenario of missingEntryCases) {
  test('assembleSite names the missing relative path: ' + scenario.name, () => {
    withTempDir((tmp) => {
      const dirs = {
        docsDir: join(tmp, 'docs'),
        previewDir: join(tmp, 'preview'),
        previewTuiDir: join(tmp, 'preview-tui'),
        outDir: join(tmp, 'out')
      };
      writeDocsFixture(dirs.docsDir);
      writePreviewFixture(dirs.previewDir);
      writePreviewTuiFixture(dirs.previewTuiDir);
      writeTreeFile(dirs.outDir, 'sentinel.txt', 'keep me\n');
      scenario.remove(dirs);

      assert.throws(
        () => assembleSite({ ...dirs, base: DEFAULT_BASE }),
        (error) => {
          assert.match(error.message, scenario.expected);
          if (scenario.absent) assert.doesNotMatch(error.message, scenario.absent);
          return true;
        }
      );
      assert.ok(
        existsSync(join(dirs.outDir, 'sentinel.txt')),
        'outDir must be untouched when assembly cannot proceed'
      );
    });
  });
}

test('assembleSite refuses an outDir equal to a source directory or one of their parents', () => {
  withTempDir((tmp) => {
    const docsDir = join(tmp, 'docs-dist');
    const previewDir = join(tmp, 'preview-dist');
    const previewTuiDir = join(tmp, 'preview-tui-dist');
    writeDocsFixture(docsDir);
    writePreviewFixture(previewDir);
    writePreviewTuiFixture(previewTuiDir);

    for (const outDir of [docsDir, previewDir, previewTuiDir, tmp]) {
      assert.throws(
        () => assembleSite({ docsDir, previewDir, previewTuiDir, outDir, base: DEFAULT_BASE }),
        /outDir/,
        'expected an overlap rejection for ' + outDir
      );
    }
    assert.ok(existsSync(join(docsDir, 'index.html')), 'docs source must survive a rejected outDir');
    assert.ok(existsSync(join(previewDir, 'index.html')), 'preview source must survive a rejected outDir');
    assert.ok(existsSync(join(previewTuiDir, 'index.html')), 'preview TUI source must survive a rejected outDir');
  });
});

test('assembleSite refuses an outDir nested inside a source directory', () => {
  withTempDir((tmp) => {
    const docsDir = join(tmp, 'docs-dist');
    const previewDir = join(tmp, 'preview-dist');
    const previewTuiDir = join(tmp, 'preview-tui-dist');
    writeDocsFixture(docsDir);
    writePreviewFixture(previewDir);
    writePreviewTuiFixture(previewTuiDir);
    const outDir = join(docsDir, 'nested-out');

    assert.throws(() => assembleSite({ docsDir, previewDir, previewTuiDir, outDir, base: DEFAULT_BASE }), /outDir/);
    assert.equal(existsSync(outDir), false);
  });
});

test('validateSite returns no errors for a minimal valid bilingual site', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir);
    assert.deepEqual(validateSite(siteDir, DEFAULT_BASE), []);
    assert.deepEqual(validateSite(siteDir, 'KLineGP'), []);
  });
});

test('validateSite accepts a site built for the root base', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir, '/');
    assert.deepEqual(validateSite(siteDir, '/'), []);
  });
});

const requiredEntries = [
  ...LOCALES.map((locale) => locale.routePrefix + 'index.html'),
  'preview-web/index.html',
  'preview-tui/index.html',
  ...LOCALES.flatMap((locale) =>
    GUIDE_SLUGS.map((slug) => locale.routePrefix + 'guide/' + slug + '.html')
  ),
  'llms.txt',
  'llms-full.txt',
  ...GUIDE_SLUGS.map((slug) => 'llms/' + slug + '.md'),
  SKILL_ROOT + '/SKILL.md',
  ...SKILL_REFERENCE_SLUGS.map((slug) => SKILL_ROOT + '/references/' + slug + '.md')
];

for (const entry of requiredEntries) {
  test('validateSite requires the site entry ' + entry, () => {
    withTempDir((tmp) => {
      const siteDir = join(tmp, 'site');
      writeValidSite(siteDir);
      rmSync(join(siteDir, entry));
      const errors = validateSite(siteDir, DEFAULT_BASE);
      assert.ok(
        errors.some((error) => error.includes('Missing required site entry: ' + entry)),
        JSON.stringify(errors)
      );
    });
  });
}

test('validateSite requires the generated docs assets directory', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir);
    rmSync(join(siteDir, 'assets'), { recursive: true, force: true });
    const errors = validateSite(siteDir, DEFAULT_BASE);
    assert.ok(errors.some((error) => error.includes('assets')), JSON.stringify(errors));
  });
});

test('validateSite reports an empty generated docs assets directory', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir);
    rmSync(join(siteDir, 'assets'), { recursive: true, force: true });
    mkdirSync(join(siteDir, 'assets'));
    const errors = validateSite(siteDir, DEFAULT_BASE);
    assert.ok(errors.some((error) => error.includes('assets')), JSON.stringify(errors));
  });
});

const internalCases = [
  'superpowers/plan.md',
  'adr/0001-decision.md',
  'research/notes.md',
  'benchmarks/latest.json',
  'klinegp-preview-web-abc123.js'
];

for (const leakedPath of internalCases) {
  test('validateSite rejects leaked internal material or old root demo output: ' + leakedPath, () => {
    withTempDir((tmp) => {
      const siteDir = join(tmp, 'site');
      writeValidSite(siteDir);
      writeTreeFile(siteDir, leakedPath, 'leaked internal material\n');
      const errors = validateSite(siteDir, DEFAULT_BASE);
      assert.ok(errors.some((error) => error.includes(leakedPath)), JSON.stringify(errors));
    });
  });
}

test('validateSite rejects a root-relative href that does not start with the base', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir);
    writeTreeFile(
      siteDir,
      'guide/embedding.html',
      htmlPage(DEFAULT_BASE, '<a href="/guide/">Missing base</a>')
    );
    const errors = validateSite(siteDir, DEFAULT_BASE);
    assert.ok(
      errors.some(
        (error) => error.includes('guide/embedding.html') && error.includes('/guide/')
      ),
      JSON.stringify(errors)
    );
  });
});

test('validateSite rejects a root-relative src that does not start with the base', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir);
    writeTreeFile(
      siteDir,
      'zh/guide/capabilities.html',
      htmlPage(DEFAULT_BASE, '<img src="/assets/missing-base.png" alt="">')
    );
    const errors = validateSite(siteDir, DEFAULT_BASE);
    assert.ok(
      errors.some(
        (error) =>
          error.includes('zh/guide/capabilities.html') &&
          error.includes('/assets/missing-base.png')
      ),
      JSON.stringify(errors)
    );
  });
});

test('validateSite rejects a duplicated base prefix in href and src attributes', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir);
    writeTreeFile(
      siteDir,
      'guide/performance.html',
      htmlPage(DEFAULT_BASE, '<a href="/KLineGP/KLineGP/guide/embedding.html">Double base</a>')
    );
    writeTreeFile(
      siteDir,
      'zh/guide/performance.html',
      htmlPage(DEFAULT_BASE, '<script src="/KLineGP/KLineGP/assets/app.js"></script>')
    );

    const errors = validateSite(siteDir, DEFAULT_BASE);
    assert.ok(
      errors.some(
        (error) =>
          error.includes('guide/performance.html') && error.includes('/KLineGP/KLineGP/')
      ),
      JSON.stringify(errors)
    );
    assert.ok(
      errors.some(
        (error) =>
          error.includes('zh/guide/performance.html') && error.includes('/KLineGP/KLineGP/')
      ),
      JSON.stringify(errors)
    );
  });
});

test('validateSite checks single-quoted href and src attributes too', () => {
  withTempDir((tmp) => {
    const siteDir = join(tmp, 'site');
    writeValidSite(siteDir);
    writeTreeFile(
      siteDir,
      'index.html',
      htmlPage(DEFAULT_BASE, "<img src='/assets/single-quoted.png' alt=''>")
    );
    const errors = validateSite(siteDir, DEFAULT_BASE);
    assert.ok(
      errors.some(
        (error) => error.includes('index.html') && error.includes('/assets/single-quoted.png')
      ),
      JSON.stringify(errors)
    );
  });
});
