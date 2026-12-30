import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { normalizeBase } from '../../scripts/site-base.mjs';
import { readProjectFacts } from '../../scripts/ai-assets.mjs';
import { LOCALES as SUPPORTED_LOCALES } from '../../locales.mjs';
import { SECTIONS, allSlugs } from '../../docs-map.mjs';
import { UI } from '../../.vitepress/theme/i18n/index.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const REPO_BLOB = 'https://github.com/pengwow/KLineGP/blob/main/';
const SLUGS = allSlugs();
const SITE_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const KLINEGP_VERSION = readProjectFacts(SITE_DIR).version;
const SKILL_REFERENCE_SLUGS = SLUGS.filter((slug) => slug !== 'ai-assistants');
const FORBIDDEN_KEYWORD = new RegExp(['kline', 'charts'].join(''), 'i');

function guideDescription(prefix, slug) {
  const file = resolve(SITE_DIR, prefix, 'guide', slug + '.md');
  const source = readFileSync(file, 'utf8');
  const frontmatter = /^---\r?\n([\s\S]*?)\r?\n---/.exec(source)?.[1] ?? '';
  const line = frontmatter
    .split(/\r?\n/)
    .find((candidate) => candidate.startsWith('description:'));
  if (!line) throw new Error(prefix + 'guide/' + slug + '.md has no description');
  // 描述里含冒号时 frontmatter 会加 YAML 引号，浏览器读到的 meta 内容不带引号。
  return line.slice('description:'.length).trim().replace(/^"|"$/g, '');
}

const LOCALES = SUPPORTED_LOCALES.map((locale) => {
  const ui = UI[locale.code];
  return {
    code: locale.code,
    prefix: locale.routePrefix,
    lang: locale.lang,
    project: ui.site.projectLabel,
    projectFiles: ui.site.projectLinks.map(({ file }) => file),
    sectionLabels: ui.site.sectionLabels,
    topics: ui.site.guideTopics.map((topic) => topic.label),
    descriptions: SLUGS.map((slug) => guideDescription(locale.routePrefix, slug)),
    h1s: ui.site.guideTopics.map((topic) => topic.label)
  };
});

// All guides in all eight locales.
const PAGES = LOCALES.flatMap((locale) =>
  SLUGS.map((slug, index) => ({
    path: locale.prefix + 'guide/' + slug + '.html',
    locale,
    slug,
    h1: locale.h1s[index],
    description: locale.descriptions[index]
  }))
);

async function visitGuide(page, entry) {
  const response = await page.goto(BASE + entry.path, { waitUntil: 'domcontentloaded' });
  expect(response, entry.path + ' response').not.toBeNull();
  expect(response.status(), entry.path + ' status').toBe(200);
  const doc = page.locator('.vp-doc');
  await expect(doc.locator('h1')).toHaveText(entry.h1);
  return doc;
}

async function docLinks(doc, page) {
  const raw = await doc.locator('a[href]').evaluateAll((nodes) =>
    nodes.map((node) => ({
      href: node.getAttribute('href'),
      target: node.getAttribute('target'),
      rel: node.getAttribute('rel')
    }))
  );
  return raw
    .filter((link) => Boolean(link.href))
    .map((link) => ({ ...link, url: new URL(link.href, page.url()) }));
}

async function docCodeBlocks(doc) {
  return doc.locator('pre').evaluateAll((nodes) => nodes.map((node) => node.innerText));
}

test('every localized guide route serves its H1, title and description', async ({ page }) => {
  test.setTimeout(180_000);
  for (const entry of PAGES) {
    const response = await page.goto(BASE + entry.path, { waitUntil: 'domcontentloaded' });
    expect(response, entry.path + ' response').not.toBeNull();
    expect(response.status(), entry.path + ' status').toBe(200);
    await expect(page.locator('.vp-doc h1')).toHaveCount(1);
    await expect(page.locator('.vp-doc h1')).toHaveText(entry.h1);
    await expect(page).toHaveTitle(entry.h1 + ' | KLineGP');
    await expect(page.locator('meta[name="description"]')).toHaveAttribute(
      'content',
      entry.description
    );
    await expect(page.locator('html')).toHaveAttribute('lang', entry.locale.lang);
  }
});

test('the sidebar keeps every localized topic grouped and the localized repository links', async ({ page }) => {
  for (const locale of LOCALES) {
    const localeBase = BASE + locale.prefix;
    await page.goto(localeBase + 'guide/getting-started.html', { waitUntil: 'domcontentloaded' });
    const sidebar = page.locator('.VPSidebar');
    await expect(sidebar).toBeVisible();

    const topics = sidebar.locator('a[href^="' + localeBase + 'guide/"]');
    await expect(topics).toHaveCount(SLUGS.length);
    expect((await topics.allTextContents()).map((text) => text.trim())).toEqual(locale.topics);
    expect(
      await topics.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('href')))
    ).toEqual(SLUGS.map((slug) => localeBase + 'guide/' + slug + '.html'));

    // 分组标题来自 locale UI 的 sectionLabels，最后追加本地化的 Project 外链组。
    const groupHeadings = await sidebar
      .locator('section.VPSidebarItem.level-0 > .item > h2.text')
      .allTextContents();
    expect(groupHeadings.map((text) => text.trim())).toEqual([
      ...SECTIONS.map((section) => locale.sectionLabels[section.id]),
      locale.project
    ]);

    await expect(sidebar.getByText(locale.project, { exact: true })).toBeVisible();
    const external = sidebar.locator('a[href^="' + REPO_BLOB + '"]');
    await expect(external).toHaveCount(locale.projectFiles.length);
    expect(
      await external.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('href')))
    ).toEqual(locale.projectFiles.map((file) => REPO_BLOB + file));
    const attributes = await external.evaluateAll((nodes) =>
      nodes.map((node) => ({ target: node.getAttribute('target'), rel: node.getAttribute('rel') }))
    );
    for (const attribute of attributes) {
      expect(attribute.target).toBe('_blank');
      expect(attribute.rel ?? '').toContain('noopener');
    }
  }
});

test('the site publishes one English llms.txt set and the KLineGP skill', async ({ request }) => {
  test.setTimeout(120_000);
  const doubledBase = BASE + BASE.slice(1);
  const en = LOCALES.find((locale) => locale.code === 'en');

  const indexResponse = await request.get(BASE + 'llms.txt');
  expect(indexResponse.status(), 'llms.txt status').toBe(200);
  const indexText = await indexResponse.text();
  expect(indexText.split('\n')[0], 'llms.txt heading').toBe('# KLineGP');
  for (const section of SECTIONS) {
    expect(indexText, 'section ' + section.id).toContain('## ' + en.sectionLabels[section.id]);
  }
  const linkedSlugs = [
    ...indexText.matchAll(/\]\(https?:\/\/[^)\s]+?\/llms\/([a-z0-9-]+)\.md\)/g)
  ].map((match) => match[1]);
  expect(linkedSlugs, 'llms slug order').toEqual(SLUGS);
  const siteLinks = [];
  for (const match of indexText.matchAll(/\]\(([^)\s]+)\)/g)) {
    const url = new URL(match[1]);
    if (url.hostname !== 'pengwow.github.io') continue;
    siteLinks.push(url);
    expect(url.pathname.startsWith(BASE), 'keeps base: ' + url.href).toBe(true);
    expect(url.pathname.includes(doubledBase), 'doubled base: ' + url.href).toBe(false);
  }
  for (const slug of SLUGS) {
    expect(
      siteLinks.some((url) => url.pathname === BASE + 'llms/' + slug + '.md'),
      'llms link for ' + slug
    ).toBe(true);
  }
  expect(indexText, 'doubled base').not.toContain(doubledBase);
  expect(FORBIDDEN_KEYWORD.test(indexText), 'forbidden keyword').toBe(false);

  const fullResponse = await request.get(BASE + 'llms-full.txt');
  expect(fullResponse.status(), 'llms-full.txt status').toBe(200);
  const fullText = await fullResponse.text();
  expect(fullText, 'llms-full contents').toContain('## Contents');
  expect(fullText, 'llms-full first guide').toContain('# ' + en.h1s[0]);
  expect(fullText, 'llms-full second guide').toContain('# ' + en.h1s[1]);

  const pageResponse = await request.get(BASE + 'llms/getting-started.md');
  expect(pageResponse.status(), 'llms/getting-started.md status').toBe(200);
  const pageText = await pageResponse.text();
  expect(pageText, 'single page heading').toContain('# ' + en.h1s[0]);
  expect(pageText.startsWith('---\n'), 'single page frontmatter').toBe(false);

  for (const locale of LOCALES.filter((locale) => locale.prefix)) {
    for (const path of ['llms.txt', 'llms-full.txt', 'llms/getting-started.md']) {
      const response = await request.get(BASE + locale.prefix + path);
      expect(response.status(), locale.code + ' ' + path + ' must not be published').toBe(404);
    }
  }

  const skillResponse = await request.get(BASE + 'ai/skills/klinegp/SKILL.md');
  expect(skillResponse.status(), 'SKILL.md status').toBe(200);
  const skillText = await skillResponse.text();
  expect(skillText).toContain('name: klinegp');
  expect(skillText).toContain('ChartHost');
  expect(skillText).toContain('KLineGP version: `' + KLINEGP_VERSION + '`');
  expect(skillText).toContain('gpui = "=0.3.0"');
  for (const slug of SKILL_REFERENCE_SLUGS) {
    const referenceResponse = await request.get(
      BASE + 'ai/skills/klinegp/references/' + slug + '.md'
    );
    expect(referenceResponse.status(), 'skill reference ' + slug).toBe(200);
  }
});

test('Getting Started documents the install, toolchain, commands and examples', async ({ page }) => {
  for (const entry of PAGES.filter((candidate) => candidate.slug === 'getting-started')) {
    const doc = await visitGuide(page, entry);
    const text = await doc.innerText();
    const blocks = await docCodeBlocks(doc);

    const manifest = blocks.find((block) =>
      block.includes('[dependencies]') && block.includes(`klinegp = "${KLINEGP_VERSION}"`)
    );
    expect(manifest, entry.path + ' install TOML block').toBeTruthy();
    expect(manifest).toContain('gpui = "=0.3.0"');
    expect(blocks.some((block) => block.includes(`klinegp-core = "${KLINEGP_VERSION}"`))).toBe(true);

    for (const command of [
      'cargo check --workspace',
      'cargo test --workspace --all-targets',
      'cargo test -p klinegp-gpui --features gpui-test-support --tests',
      'cargo run --release -p klinegp-gpui --example basic_candles'
    ]) {
      expect(text, entry.path + ' command: ' + command).toContain(command);
    }
    const facts =
      entry.locale.prefix === '' || entry.locale.prefix === 'zh/'
        ? ['1.101.0', 'rust-toolchain.toml', 'edition 2024', '0.3.0', 'crates.io']
        : ['1.101.0', 'rust-toolchain.toml', '0.3.0', 'crates.io'];
    for (const fact of facts) {
      expect(text, entry.path + ' fact: ' + fact).toContain(fact);
    }
    for (const example of [
      'basic_candles',
      'loader_demo',
      'realtime_feed',
      'p6_overlay_demo',
      'custom_indicator',
      'p0_spike',
      'p7_bench',
      'p8_scale_bench',
      'p10_fullview_bench',
      'p17b_workloads'
    ]) {
      expect(text, entry.path + ' example: ' + example).toContain(example);
    }
    await expect(doc.locator('table tbody tr'), entry.path + ' example table rows').toHaveCount(10);

    // 最小窗口示例：同一个代码块里要同时出现平台入口、窗口选项、View 构造与合法序列构造。
    const windowBlock = blocks.find(
      (block) =>
        block.includes('gpui_platform::application()') &&
        block.includes('WindowOptions') &&
        block.includes('KLineChartView::new(')
    );
    expect(windowBlock, entry.path + ' first-window code block').toBeTruthy();
    for (const snippet of ['Series::from_closed', 'WindowBounds']) {
      expect(windowBlock, entry.path + ' first-window snippet: ' + snippet).toContain(snippet);
    }

    const links = await docLinks(doc, page);
    const hrefs = new Set(links.map((link) => link.url.href));
    expect(hrefs).toContain('https://docs.rs/klinegp');
    expect(hrefs).toContain('https://docs.rs/klinegp-core');
    expect(hrefs).toContain(REPO_BLOB + 'CHANGELOG.md');
    expect(hrefs).toContain(REPO_BLOB + 'crates/klinegp-gpui/examples/basic_candles.rs');
    for (const slug of [
      'embedding',
      'data-integration',
      'custom-indicators',
      'capabilities',
      'web-demo'
    ]) {
      const target = BASE + entry.locale.prefix + 'guide/' + slug + '.html';
      expect(links.some((link) => link.url.pathname === target), target).toBe(true);
    }
    const demo = links.find((link) => link.url.pathname === BASE + 'preview-web/');
    expect(demo, entry.path + ' full Web demo link').toBeTruthy();
    expect(demo.url.search).toBe('');
    expect(demo.target).toBe('_blank');
    expect(demo.rel ?? '').toContain('noopener');
  }
});

test('Embedding documents the ChartHost mount, configuration, data, events and persistence', async ({ page }) => {
  const tokens = [
    'struct ChartHost',
    'chart: Entity<KLineChartView>',
    'KLineChartView::new(',
    'impl Render for ChartHost',
    'div().size_full().child(self.chart.clone())',
    'ChartConfig::single_pane()',
    'ChartConfig::default()',
    'gpui_platform::application()',
    'set_data',
    'push_tick',
    'DataLoader',
    'Theme::dark()',
    'Theme::light()',
    'Locale::ZhCn',
    'Locale::EnUs',
    'set_theme',
    'set_locale',
    'ChartEvent',
    'ChartEventListener',
    'overlay_store',
    'serialize_overlays',
    'deserialize_overlays',
    'OVERLAY_FORMAT_VERSION',
    'replace_markers'
  ];
  // 精简后的事件、标记、画线、指标、轴与配置细节都落到专题页。
  const topicSlugs = [
    'data-integration',
    'events',
    'markers',
    'overlays',
    'theming',
    'axes-and-formatting',
    'api-config',
    'custom-indicators',
    'indicators',
    'api-view'
  ];
  for (const entry of PAGES.filter((candidate) => candidate.slug === 'embedding')) {
    const doc = await visitGuide(page, entry);
    const text = await doc.innerText();
    const blocks = await docCodeBlocks(doc);
    for (const token of tokens) {
      expect(text, entry.path + ' token: ' + token).toContain(token);
    }
    const mount = blocks.find((block) =>
      block.includes('struct ChartHost') && block.includes('impl Render for ChartHost')
    );
    expect(mount, entry.path + ' ChartHost snippet').toBeTruthy();
    for (const line of [
      'use gpui::{Context, Entity, Render, Window, div, prelude::*};',
      'use klinegp::{ChartConfig, KLineChartView, Series, Theme};',
      'chart: Entity<KLineChartView>,',
      'let chart = cx.new(|cx| {',
      'KLineChartView::new(',
      'ChartConfig::single_pane(),',
      'Theme::dark(),',
      'div().size_full().child(self.chart.clone())'
    ]) {
      expect(mount, entry.path + ' snippet line: ' + line).toContain(line);
    }
    if (entry.locale.prefix === '') {
      expect(text).toContain('only mounts the entity');
      expect(text).toContain('four-pane analysis layout');
      expect(text).toContain('no market-data feed');
      expect(text).toContain('synchronous broadcast');
    } else if (entry.locale.prefix === 'zh/') {
      expect(text).toContain('只负责挂载');
      expect(text).toContain('四窗格分析布局');
      expect(text).toContain('不内置行情源');
      expect(text).toContain('同步广播');
    }
    await expect(doc.locator('pre'), entry.path + ' single code block').toHaveCount(1);
    const links = await docLinks(doc, page);
    expect(links.some((link) => link.url.href === REPO_BLOB + 'crates/klinegp-gpui/examples/basic_candles.rs')).toBe(true);
    expect(links.some((link) => link.url.pathname === BASE + entry.locale.prefix + 'guide/capabilities.html')).toBe(true);
    expect(links.some((link) => link.url.href === REPO_BLOB + 'demo/preview-web/README.md')).toBe(true);
    expect(links.some((link) => link.url.href === REPO_BLOB + 'demo/preview-desktop/README.md')).toBe(true);
    for (const slug of topicSlugs) {
      const target = BASE + entry.locale.prefix + 'guide/' + slug + '.html';
      expect(links.some((link) => link.url.pathname === target), entry.path + ' topic link: ' + target).toBe(true);
    }
  }
});

test('Capabilities maps every capability area, the host split and the global boundaries', async ({ page }) => {
  test.setTimeout(120_000);
  const headings = {
    '': ['Capability map', 'Host responsibilities', 'Global boundaries', 'Next steps'],
    'zh/': ['能力地图', '宿主职责', '全局边界', '下一步']
  };
  const tokens = [
    'Series', 'Period', 'DataLoader', 'push_tick', 'Tick', 'ChartStyle', 'LOD',
    '64-bar', 'overlay_store', 'AxisLayoutOptions', 'DisplayOptions',
    'AxisTickFormatters', 'TooltipFormatter', 'ChartEvent', 'ChartEventListener',
    'ChartMarker', 'Theme', 'ThemeOverrides', 'Locale', 'export_svg',
    'accessibility_summary', 'P95', 'klinegp-tui', '27', '18', '7', '9', '6'
  ];
  const codeTokens = [
    'DataLoader', 'ChartMarker', 'overlay_store', 'AxisLayoutOptions',
    'AxisTickFormatters', 'ThemeOverrides', 'export_svg', 'LOD',
    'klinegp-tui'
  ];
  const boundaries = {
    '': [
      'fixed UTC offsets',
      'IANA',
      'daylight saving time',
      'no real market-data source',
      'subscription lifecycle',
      'compile-time only',
      'script/DSL/Python',
      'dynamic library',
      'hot reload',
      'custom graphics',
      'Custom Overlay/graphic registration is unavailable',
      'scene-level SVG string',
      'PNG/JPEG/BMP',
      'twelve kinds of state events',
      'read-only',
      'main price pane',
      'per-marker keyboard navigation',
      'dense markers may be skipped',
      'synchronously in registration order',
      'Terminal TUI',
      'read-only analysis renderer',
      'macOS arm64'
    ],
    'zh/': [
      '固定 UTC 偏移',
      'IANA',
      '夏令时',
      '真实行情源',
      '订阅生命周期',
      '编译期',
      'script/DSL/Python',
      '动态库',
      '热加载',
      '自定义图元',
      '自定义 Overlay/图元注册',
      '场景级 SVG',
      'PNG/JPEG/BMP',
      '十二类状态事件',
      '只读',
      '主价格窗格',
      '标记级键盘导航',
      '高密度标记在主图边缘可能被跳过',
      '同步广播',
      '终端 TUI',
      '只读分析渲染端',
      'macOS arm64'
    ]
  };
  // 能力地图每个领域都要落到对应专题页。
  const slugs = [
    'data-integration', 'api-types', 'api-config', 'api-view', 'performance',
    'indicators', 'custom-indicators', 'overlays', 'axes-and-formatting',
    'events', 'markers', 'theming', 'getting-started', 'embedding'
  ];
  for (const entry of PAGES.filter((candidate) => candidate.slug === 'capabilities')) {
    const doc = await visitGuide(page, entry);
    const text = await doc.innerText();
    const actualHeadings = await doc.locator('h2').evaluateAll((nodes) =>
      nodes.map((node) => {
        const clone = node.cloneNode(true);
        clone.querySelectorAll('a.header-anchor').forEach((anchor) => anchor.remove());
        return clone.textContent.trim();
      })
    );
    if (headings[entry.locale.prefix]) {
      expect(actualHeadings, entry.path + ' capability map sections').toEqual(headings[entry.locale.prefix]);
    } else {
      expect(actualHeadings, entry.path + ' capability map section count').toHaveLength(4);
      for (const heading of actualHeadings) expect(heading.length).toBeGreaterThan(0);
    }
    await expect(doc.locator('pre'), entry.path + ' has no code blocks').toHaveCount(0);
    await expect(doc.locator('table tbody tr'), entry.path + ' capability map rows').toHaveCount(10);
    const codes = new Set((await doc.locator('code').allInnerTexts()).map((value) => value.trim()));
    for (const name of codeTokens) {
      expect(codes.has(name), entry.path + ' code: ' + name).toBe(true);
    }
    for (const token of tokens) {
      expect(text, entry.path + ' token: ' + token).toContain(token);
    }
    for (const boundary of boundaries[entry.locale.prefix] ?? []) {
      expect(text, entry.path + ' boundary: ' + boundary).toContain(boundary);
    }
    const links = await docLinks(doc, page);
    for (const slug of slugs) {
      const target = BASE + entry.locale.prefix + 'guide/' + slug + '.html';
      expect(links.some((link) => link.url.pathname === target), entry.path + ' topic link: ' + target).toBe(true);
    }
  }
});

test('Performance distinguishes P7, P8 and P10 and states the baseline rules and caveats', async ({ page }) => {
  const required = {
    '': [
      'offline pure-core scene construction',
      'real-window frame-work',
      '1M full-view',
      '100k',
      '100,000',
      '1,000,000',
      'scene_build_us',
      'frame_work_us',
      'P95',
      'P7',
      'P8',
      'P10',
      'P9',
      'P11',
      'Column LOD',
      'caching',
      'baseline P95',
      '15%',
      'do not relax',
      'macOS arm64',
      'unlocked GUI session',
      'hosted runners',
      'cross-library comparisons',
      'FPS promises',
      'mobile or multi-platform SLA',
      'synthetic',
      'fixed workload'
    ],
    'zh/': [
      '离线纯 core 场景构建',
      '真实窗口帧工作',
      '1M 全览',
      '100k',
      '100,000',
      '1,000,000',
      'scene_build_us',
      'frame_work_us',
      'P95',
      'P7',
      'P8',
      'P10',
      'P9',
      'P11',
      'Column LOD',
      '缓存',
      '基线 P95',
      '15%',
      '不会自动放宽',
      'macOS arm64',
      '未锁屏',
      '托管 runner',
      '跨库',
      'FPS',
      '移动端或多平台 SLA',
      '合成',
      '固定工作负载'
    ]
  };
  for (const entry of PAGES.filter((candidate) => candidate.slug === 'performance')) {
    const doc = await visitGuide(page, entry);
    const text = await doc.innerText();
    const technical = [
      'P7', 'P8', 'P10', 'P9', 'P11', 'P95', 'scene_build_us', 'frame_work_us',
      'Column LOD', 'macOS arm64', 'FPS'
    ];
    for (const token of required[entry.locale.prefix] ?? technical) {
      expect(text, entry.path + ' token: ' + token).toContain(token);
    }
    for (const script of ['bench_gate.sh', 'frame_gate.sh', 'fullview_gate.sh']) {
      expect(text, entry.path + ' gate: ' + script).toContain('bash scripts/' + script);
      expect(text, entry.path + ' baseline update: ' + script).toContain(
        'bash scripts/' + script + ' --update'
      );
    }
    const blocks = await docCodeBlocks(doc);
    const gateBlock = blocks.find((block) => block.includes('bash scripts/bench_gate.sh'));
    expect(gateBlock, entry.path + ' gate command block').toBeTruthy();
    for (const command of [
      'bash scripts/bench_gate.sh --update',
      'bash scripts/frame_gate.sh --update',
      'bash scripts/fullview_gate.sh --update',
      'bash scripts/bench_gate.sh',
      'bash scripts/frame_gate.sh',
      'bash scripts/fullview_gate.sh'
    ]) {
      expect(gateBlock, entry.path + ' command: ' + command).toContain(command);
    }
    const links = await docLinks(doc, page);
    const hrefs = new Set(links.map((link) => link.url.href));
    for (const path of [
      'docs/benchmark.md',
      'scripts/bench_gate.sh',
      'scripts/frame_gate.sh',
      'scripts/fullview_gate.sh',
      'crates/klinegp-gpui/examples/p7_bench.rs',
      'crates/klinegp-gpui/examples/basic_candles.rs',
      'crates/klinegp-gpui/examples/p10_fullview_bench.rs'
    ]) {
      expect(hrefs.has(REPO_BLOB + path), entry.path + ' link: ' + path).toBe(true);
    }
    expect(text, entry.path + ' must not publish gate logs').not.toContain('gate=PASS');
    expect(text, entry.path + ' must not publish gate logs').not.toContain('gate=FAIL');
  }
});

test('Web Demo lists the real experience, browser requirements and localized terminal controls', async ({ page }) => {
  const required = {
    '': [
      'four-pane Rust/GPUI chart',
      'Nine periods',
      'multiple synthetic symbols',
      'compile-time Rust CHANNEL indicator',
      'Tick playback',
      'latest-price line',
      'Synthetic order book and recent trades',
      'chart drawing tools',
      'PNG',
      'fullscreen',
      'language',
      'Matrix view',
      'WebGPU',
      'WebGL2',
      'desktop browsers',
      'not a real market-data feed',
      'not a real matching engine',
      'no backend',
      'API key',
      'POWER',
      'PLAY/PAUSE',
      'THEME',
      'TIME',
      'SPEED',
      'RESET',
      'FULL DEMO',
      '电源',
      '播放/暂停',
      '主题',
      '周期',
      '速度',
      '重置',
      '完整 Demo',
      '1m',
      '5m',
      '15m',
      '30m',
      '1h',
      '4h',
      '1d',
      '1w',
      '1M',
      '1×',
      '4×',
      '16×',
      'Retry',
      'Open full demo',
      '重试',
      '打开完整 Demo',
      'Preview unavailable',
      'below 960 px',
      'touch layout',
      'coarse pointer',
      'without JavaScript',
      'poster',
      'on demand',
      'host controls',
      'does not operate the chart inside the frame',
      'desktop control deck',
      'direct iframe interaction',
      'never creates an iframe',
      '960',
      '1180',
      'one column',
      'two columns',
      '/preview-web/?embed=1&lang=en|zh',
      'does not change the documentation theme',
      'waits for confirmation',
      'come from the real embedded app',
      'preserves the current play state',
      'Changing the period preserves the current play state',
      'retaining the current period, speed, and theme',
      'opens a fresh session',
      'cancels a pending start',
      'complete, unembedded Demo in a new tab'
    ],
    'zh/': [
      '四窗格 Rust/GPUI 图表',
      '九个周期',
      '多个合成标的',
      '编译期 Rust CHANNEL 指标',
      'Tick 播放',
      '最新价虚线',
      '合成盘口与最近成交',
      '画线工具',
      'PNG',
      '全屏',
      '语言',
      'Matrix',
      'WebGPU',
      'WebGL2',
      '桌面浏览器',
      '不是真实行情',
      '真实撮合引擎',
      '不需要后端',
      'API Key',
      '电源',
      '播放/暂停',
      '主题',
      '周期',
      '速度',
      '重置',
      '完整 Demo',
      'POWER',
      'PLAY/PAUSE',
      'THEME',
      'TIME',
      'SPEED',
      'RESET',
      'FULL DEMO',
      '1m',
      '5m',
      '15m',
      '30m',
      '1h',
      '4h',
      '1d',
      '1w',
      '1M',
      '1×',
      '4×',
      '16×',
      '重试',
      '打开完整 Demo',
      'Retry',
      'Open full demo',
      '预览不可用',
      '触控布局',
      '按需加载',
      '粗略指针',
      '未启用 JavaScript',
      '海报',
      '宿主控制键',
      '不会操作画面内部的图表',
      '桌面控制条',
      '可直接操作 iframe',
      '直达链接',
      '不会创建 iframe',
      '960–1180',
      '单列',
      '单列布局',
      '两栏',
      '/preview-web/?embed=1&lang=en|zh',
      '不会改动文档主题',
      '等待确认',
      '真实的内嵌应用',
      '保留当前播放状态',
      '切换周期会保留当前播放状态',
      '保留当前周期、速度与主题',
      '全新会话',
      '取消正在进行的启动',
      '完整的非内嵌 Demo',
      '新标签页'
    ]
  };
  for (const entry of PAGES.filter((candidate) => candidate.slug === 'web-demo')) {
    const doc = await visitGuide(page, entry);
    const text = await doc.innerText();
    const technical = [
      'Rust', 'GPUI', 'CHANNEL', 'WebGPU', 'WebGL2', '1m', '5m', '15m', '30m',
      '1h', '4h', '1d', '1w', '1M', '1×', '4×', '16×', '960', '1180',
      '/preview-web/?embed=1&lang=en|zh'
    ];
    for (const token of required[entry.locale.prefix] ?? technical) {
      expect(text, entry.path + ' token: ' + token).toContain(token);
    }
    await expect(doc.locator('table tbody tr')).toHaveCount(7);
    const links = await docLinks(doc, page);
    const demo = links.find((link) => link.url.pathname === BASE + 'preview-web/');
    expect(demo, entry.path + ' full Demo link').toBeTruthy();
    expect(demo.url.search, entry.path + ' full Demo has no query').toBe('');
    expect(demo.url.hash, entry.path + ' full Demo has no fragment').toBe('');
    expect(demo.target, entry.path + ' full Demo target').toBe('_blank');
    expect(demo.rel ?? '', entry.path + ' full Demo rel').toContain('noopener');
    expect(
      links.some((link) => link.url.href === REPO_BLOB + 'demo/preview-web/README.md'),
      entry.path + ' preview guide link'
    ).toBe(true);
  }
});


test('guide pages never link private design records, baseline files or benchmark JSON', async ({ page }) => {
  test.setTimeout(180_000);
  for (const entry of PAGES) {
    await visitGuide(page, entry);
    const hrefs = await page.locator('a[href]').evaluateAll((nodes) =>
      nodes.map((node) => node.getAttribute('href')).filter(Boolean)
    );
    for (const href of hrefs) {
      let decoded;
      try {
        decoded = decodeURIComponent(href);
      } catch {
        decoded = href;
      }
      expect(decoded, entry.path + ' private path: ' + href).not.toMatch(
        /\/(?:superpowers|adr|research)(?:\/|$)/i
      );
      expect(decoded, entry.path + ' baseline path: ' + href).not.toMatch(
        /\/docs\/benchmarks\//i
      );
      expect(decoded, entry.path + ' benchmark JSON: ' + href).not.toMatch(
        /benchmarks?\/[^?#]*\.json/i
      );
    }
  }
});

test('all eight language counterparts map the same topic and pager links stay in the current locale', async ({
  page
}) => {
  test.setTimeout(240_000);
  for (const locale of LOCALES) {
    for (const [index, slug] of SLUGS.entries()) {
      const path = locale.prefix + 'guide/' + slug + '.html';
      const response = await page.goto(BASE + path, { waitUntil: 'domcontentloaded' });
      expect(response.status(), path + ' status').toBe(200);
      for (const targetLocale of LOCALES) {
        const href = await page
          .locator('.dt-lang-switch a[data-locale="' + targetLocale.code + '"]')
          .getAttribute('href');
        expect(new URL(href, page.url()).pathname, path + ' ' + targetLocale.code + ' counterpart').toBe(
          BASE + targetLocale.prefix + 'guide/' + slug + '.html'
        );
      }
      for (const targetLocale of LOCALES) {
        expect(
          await page
            .locator('.dt-lang-switch a[data-locale="' + targetLocale.code + '"]')
            .getAttribute('hreflang'),
          path + ' ' + targetLocale.code + ' hreflang'
        ).toBe(targetLocale.lang);
      }
      const pagers = await page.locator('.VPDocFooter .pager-link').evaluateAll((nodes) =>
        nodes.map((node) => ({
          className: node.className,
          href: node.getAttribute('href')
        }))
      );
      const localeBase = BASE + locale.prefix + 'guide/';
      const origin = new URL(page.url()).origin;
      const internalPagers = pagers.filter((link) => {
        const target = new URL(link.href, page.url());
        return target.origin === origin;
      });
      const prev = internalPagers.find((link) => String(link.className).includes('prev'));
      const next = internalPagers.find((link) => String(link.className).includes('next'));
      for (const link of internalPagers) {
        const target = new URL(link.href, page.url());
        // The sidebar's Project group also feeds VitePress's automatic pager, so the
        // last guide's next link is the repository Changelog. Internal pager links
        // must still stay in the current locale.
        expect(target.pathname.startsWith(localeBase), path + ' pager stays in locale: ' + link.href).toBe(
          true
        );
      }
      if (index === 0) {
        expect(prev, path + ' has no previous guide').toBeUndefined();
      } else {
        expect(prev, path + ' previous guide').toBeTruthy();
        expect(new URL(prev.href, page.url()).pathname).toBe(localeBase + SLUGS[index - 1] + '.html');
      }
      if (index === SLUGS.length - 1) {
        expect(next, path + ' last guide has no next pager').toBeUndefined();
      } else {
        expect(next, path + ' next guide').toBeTruthy();
        expect(new URL(next.href, page.url()).pathname).toBe(localeBase + SLUGS[index + 1] + '.html');
      }
    }
  }
});

test('local search opens from every locale and only returns results from the active locale', async ({
  page
}) => {
  test.setTimeout(120_000);
  const searches = {
    en: { slug: 'data-integration', query: 'DataLoader' },
    zh: { slug: 'data-integration', query: '数据接入' },
    ja: { slug: 'data-integration', query: 'データ連携' },
    ko: { slug: 'data-integration', query: '데이터 연동' },
    de: { slug: 'data-integration', query: 'Datenanbindung' },
    fr: { slug: 'data-integration', query: 'Intégration des données' },
    es: { slug: 'data-integration', query: 'Integración de datos' },
    'pt-br': { slug: 'data-integration', query: 'Integração de dados' }
  };
  for (const locale of LOCALES) {
    const search = searches[locale.code];
    expect(search, 'search fixture for ' + locale.code).toBeTruthy();
    const path = locale.prefix + 'guide/' + search.slug + '.html';
    const response = await page.goto(BASE + path, { waitUntil: 'domcontentloaded' });
    expect(response.status(), path + ' status').toBe(200);
    const searchButton = page.getByRole('button', {
      name: UI[locale.code].site.search.button.buttonText,
      exact: true
    });
    await expect(searchButton).toHaveClass(/DocSearch-Button/);
    await expect(searchButton).toBeVisible();
    await searchButton.click();
    const input = page.locator('#localsearch-input');
    await expect(input).toBeVisible();
    await input.fill(search.query);
    const results = page.locator('.result');
    await expect(results.first()).toBeVisible({ timeout: 30_000 });
    const hrefs = await results.evaluateAll((nodes) =>
      nodes.map((node) => node.getAttribute('href')).filter(Boolean)
    );
    expect(hrefs.length, locale.code + ' ' + search.query + ' results').toBeGreaterThan(0);
    const origin = new URL(page.url()).origin;
    for (const href of hrefs) {
      const url = new URL(href, page.url());
      expect(url.origin, locale.code + ' result origin').toBe(origin);
      if (locale.prefix === '') {
        expect(url.pathname.startsWith(BASE), locale.code + ' result within English root: ' + href).toBe(
          true
        );
        for (const other of LOCALES.filter((candidate) => candidate.prefix !== '')) {
          expect(
            url.pathname.startsWith(BASE + other.prefix),
            locale.code + ' result leaked into ' + other.code + ': ' + href
          ).toBe(false);
        }
      } else {
        expect(
          url.pathname.startsWith(BASE + locale.prefix),
          locale.code + ' result must stay in its locale: ' + href
        ).toBe(true);
        for (const other of LOCALES.filter(
          (candidate) => candidate.prefix !== '' && candidate.code !== locale.code
        )) {
          expect(
            url.pathname.startsWith(BASE + other.prefix),
            locale.code + ' result leaked into ' + other.code + ': ' + href
          ).toBe(false);
        }
      }
    }
    const targetHref = hrefs[0];
    const target = new URL(targetHref, page.url());
    await results.first().click();
    await page.waitForURL((url) => url.pathname === target.pathname && url.hash === target.hash, {
      timeout: 15_000
    });
    await expect(page.locator('.vp-doc h1')).toBeVisible();
    if (target.hash) {
      const id = decodeURIComponent(target.hash.slice(1));
      await expect(async () => {
        const found = await page.evaluate((value) => Boolean(document.getElementById(value)), id);
        expect(found, search.query + ' result target: ' + target.hash).toBe(true);
      }).toPass({ timeout: 15_000 });
    }
  }
});

test('every same-origin anchor from all localized guides resolves to 200, including the preview', async ({
  page,
  request
}) => {
  test.setTimeout(180_000);
  const links = new Map();
  const ASSET_PATH = /\.(?:avif|css|gif|ico|jpe?g|js|json|mjs|png|svg|wasm|webp|woff2?)$/i;
  for (const entry of PAGES) {
    const response = await page.goto(BASE + entry.path, { waitUntil: 'domcontentloaded' });
    expect(response.status(), entry.path + ' status').toBe(200);
    const origin = new URL(page.url()).origin;
    const raw = await page.locator('a[href]').evaluateAll((nodes) =>
      nodes.map((node) => node.getAttribute('href')).filter(Boolean)
    );
    for (const href of raw) {
      if (href.startsWith('#')) continue;
      let url;
      try {
        url = new URL(href, page.url());
      } catch {
        continue;
      }
      if (url.origin !== origin) continue;
      if (ASSET_PATH.test(url.pathname)) continue;
      url.hash = '';
      if (!links.has(url.href)) links.set(url.href, new Set());
      links.get(url.href).add(entry.path);
    }
  }
  expect(links.size, 'unique same-origin anchors').toBeGreaterThanOrEqual(10);
  expect(
    [...links.keys()].some((url) => new URL(url).pathname === BASE + 'preview-web/'),
    'the full Demo anchor is part of the crawl'
  ).toBe(true);
  for (const [url, sources] of [...links.entries()].sort(([left], [right]) => left.localeCompare(right))) {
    const response = await request.get(url);
    expect(response.status(), url + ' linked from ' + [...sources].join(', ')).toBe(200);
  }
});

test('both preview pages and every static asset they reference are served', async ({ page, request }) => {
  test.setTimeout(90_000);
  const probe = await page.goto(BASE + 'guide/web-demo.html', { waitUntil: 'domcontentloaded' });
  expect(probe.status(), 'preview probe page status').toBe(200);
  const origin = new URL(page.url()).origin;
  for (const dir of ['preview-web', 'preview-tui']) {
    const previewUrl = new URL(BASE + dir + '/', page.url());
    const response = await request.get(previewUrl.href);
    expect(response.status(), previewUrl.href).toBe(200);
    const html = await response.text();
    const rawAssetUrls = new Set();
    for (const match of html.matchAll(/\b(?:href|src)\s*=\s*["']([^"']+)["']/gi)) {
      rawAssetUrls.add(match[1].trim());
    }
    for (const match of html.matchAll(/["']([^"'\s)]+\.(?:js|wasm|css|svg|png|jpe?g|webp|ico|woff2?))["']/gi)) {
      rawAssetUrls.add(match[1]);
    }
    const assets = new Set();
    for (const raw of rawAssetUrls) {
      if (!raw || raw.startsWith('#') || /^(?:data|mailto|javascript):/i.test(raw)) continue;
      let url;
      try {
        url = new URL(raw, previewUrl);
      } catch {
        continue;
      }
      if (url.origin !== origin) continue;
      if (!url.pathname.startsWith(BASE + dir + '/')) continue;
      if (url.pathname === BASE + dir + '/' || url.pathname.endsWith('/' + dir + '/index.html')) continue;
      url.hash = '';
      assets.add(url.href);
    }
    const paths = [...assets].map((url) => new URL(url).pathname).sort();
    expect(paths.some((path) => path.endsWith('.js')), dir + ' JavaScript module').toBe(true);
    expect(paths.some((path) => path.endsWith('.wasm')), dir + ' WebAssembly module').toBe(true);
    expect(paths.some((path) => path.endsWith('.svg')), dir + ' favicon').toBe(true);
    const failures = [];
    for (const url of [...assets].sort()) {
      const asset = await request.get(url);
      if (asset.status() !== 200) failures.push(url + ' -> ' + asset.status());
    }
    expect(failures, dir + ' missing preview assets').toEqual([]);
  }
});
