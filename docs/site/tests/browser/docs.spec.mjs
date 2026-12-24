import { test, expect } from '@playwright/test';
import { normalizeBase } from '../../scripts/site-base.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const REPO_BLOB = 'https://github.com/pengwow/KLineGP/blob/main/';
const SLUGS = ['getting-started', 'embedding', 'capabilities', 'performance', 'web-demo'];
const PROJECT_FILES = [
  'CHANGELOG.md',
  'docs/benchmark.md',
  'docs/releasing.md',
  'demo/preview-web/README.md',
  'demo/preview-desktop/README.md',
  'LICENSE'
];

const LOCALES = [
  {
    prefix: '',
    lang: 'en-US',
    project: 'Project',
    topics: ['Getting Started', 'Embedding', 'Capabilities', 'Performance', 'Web Demo'],
    descriptions: [
      'Install KLineGP 0.1.0, match its pinned Rust and GPUI versions, and run the first examples.',
      'Mount KLineChartView in a GPUI host, configure panes and themes, inject data, listen to chart events, and persist overlays.',
      'Data loading, chart styles, indicators, overlays, axes, events, persistence, and the known boundaries of KLineGP 0.1.0.'
    ],
    h1s: ['Getting Started', 'Embedding', 'Capabilities']
  },
  {
    prefix: 'zh/',
    lang: 'zh-CN',
    project: '项目',
    topics: ['快速开始', '嵌入', '能力', '性能', 'Web 演示'],
    descriptions: [
      '安装 KLineGP 0.1.0，匹配固定的 Rust 与 GPUI 版本，并运行首批示例。',
      '在 GPUI 宿主中挂载 KLineChartView，配置窗格与主题，注入数据，监听图表事件并持久化 Overlay。',
      'KLineGP 0.1.0 的数据加载、图表形态、指标、画线、坐标轴、事件、持久化能力与已知边界。'
    ],
    h1s: ['快速开始', '嵌入', '能力']
  }
];

// The three guide pairs owned by this spec; performance and web-demo are covered by Task 10.
const PAGES = LOCALES.flatMap((locale) =>
  ['getting-started', 'embedding', 'capabilities'].map((slug, index) => ({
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

test('the six guide routes serve their localized H1, title and description', async ({ page }) => {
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

test('the sidebar keeps exactly five localized topics and the six repository links', async ({ page }) => {
  for (const locale of LOCALES) {
    const localeBase = BASE + locale.prefix;
    await page.goto(localeBase + 'guide/getting-started.html', { waitUntil: 'domcontentloaded' });
    const sidebar = page.locator('.VPSidebar');
    await expect(sidebar).toBeVisible();

    const topics = sidebar.locator('a[href^="' + localeBase + 'guide/"]');
    await expect(topics).toHaveCount(5);
    expect((await topics.allTextContents()).map((text) => text.trim())).toEqual(locale.topics);
    expect(
      await topics.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('href')))
    ).toEqual(SLUGS.map((slug) => localeBase + 'guide/' + slug + '.html'));

    await expect(sidebar.getByText(locale.project, { exact: true })).toBeVisible();
    const external = sidebar.locator('a[href^="' + REPO_BLOB + '"]');
    await expect(external).toHaveCount(6);
    expect(
      await external.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('href')))
    ).toEqual(PROJECT_FILES.map((file) => REPO_BLOB + file));
    const attributes = await external.evaluateAll((nodes) =>
      nodes.map((node) => ({ target: node.getAttribute('target'), rel: node.getAttribute('rel') }))
    );
    for (const attribute of attributes) {
      expect(attribute.target).toBe('_blank');
      expect(attribute.rel ?? '').toContain('noopener');
    }
  }
});

test('Getting Started documents the install, toolchain, commands and examples', async ({ page }) => {
  for (const entry of PAGES.filter((candidate) => candidate.slug === 'getting-started')) {
    const doc = await visitGuide(page, entry);
    const text = await doc.innerText();
    const blocks = await docCodeBlocks(doc);

    const manifest = blocks.find((block) =>
      block.includes('[dependencies]') && block.includes('klinegp = "0.1.0"')
    );
    expect(manifest, entry.path + ' install TOML block').toBeTruthy();
    expect(manifest).toContain('gpui = "=0.3.0"');
    expect(blocks.some((block) => block.includes('klinegp-core = "0.1.0"'))).toBe(true);

    for (const command of [
      'cargo check --workspace',
      'cargo test --workspace --all-targets',
      'cargo test -p klinegp-gpui --features gpui-test-support --tests',
      'cargo run --release -p klinegp-gpui --example basic_candles'
    ]) {
      expect(text, entry.path + ' command: ' + command).toContain(command);
    }
    for (const fact of ['1.100.0', 'rust-toolchain.toml', 'edition 2024', '0.3.0', 'crates.io']) {
      expect(text, entry.path + ' fact: ' + fact).toContain(fact);
    }
    for (const example of ['loader_demo', 'realtime_feed', 'p6_overlay_demo', 'custom_indicator']) {
      expect(text, entry.path + ' example: ' + example).toContain(example);
    }

    const links = await docLinks(doc, page);
    const hrefs = new Set(links.map((link) => link.url.href));
    expect(hrefs).toContain('https://docs.rs/klinegp');
    expect(hrefs).toContain('https://docs.rs/klinegp-core');
    expect(hrefs).toContain(REPO_BLOB + 'CHANGELOG.md');
    expect(hrefs).toContain(REPO_BLOB + 'crates/klinegp-gpui/examples/basic_candles.rs');
    for (const slug of ['embedding', 'capabilities', 'web-demo']) {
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
    'VisibleRangeChanged',
    'CrosshairChanged',
    'OverlaysChanged',
    'SelectionChanged',
    'OverlayToolChanged',
    'overlay_store',
    'serialize_overlays',
    'deserialize_overlays',
    'OVERLAY_FORMAT_VERSION',
    'ThemeOverrides',
    'DisplayOptions'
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
    } else {
      expect(text).toContain('只负责挂载');
      expect(text).toContain('四窗格分析布局');
      expect(text).toContain('不内置行情源');
      expect(text).toContain('同步广播');
    }
    const links = await docLinks(doc, page);
    expect(links.some((link) => link.url.href === REPO_BLOB + 'crates/klinegp-gpui/examples/basic_candles.rs')).toBe(true);
    expect(links.some((link) => link.url.pathname === BASE + entry.locale.prefix + 'guide/capabilities.html')).toBe(true);
    expect(links.some((link) => link.url.href === REPO_BLOB + 'demo/preview-web/README.md')).toBe(true);
    expect(links.some((link) => link.url.href === REPO_BLOB + 'demo/preview-desktop/README.md')).toBe(true);
  }
});

test('Capabilities covers the capability groups, names and compile-time boundary', async ({ page }) => {
  const headings = {
    '': [
      'Data and loading',
      'Charts, indicators, and drawing',
      'Axes, display, and host integration',
      'Large data and performance',
      'Compile-time Rust custom indicators',
      'Known boundaries'
    ],
    'zh/': [
      '数据与加载',
      '图表、指标与画线',
      '坐标轴、显示与宿主集成',
      '大数据与性能',
      '编译期 Rust 自定义指标',
      '已知边界'
    ]
  };
  const indicators = ['Ma', 'Ema', 'Vol', 'Macd', 'Boll', 'Kdj', 'Rsi', 'Sma', 'Bbi', 'Bias', 'Brar', 'Cci', 'Dmi', 'Cr', 'Psy', 'Dma', 'Trix', 'Obv', 'Vr', 'Wr', 'Mtm', 'Sar', 'Ao', 'Roc', 'Pvt', 'Emv', 'Avp'];
  const overlays = ['TrendLine', 'Ray', 'HorizontalLine', 'VerticalLine', 'Rect', 'Fibonacci', 'FibRetracement', 'HorizontalRay', 'HorizontalSegment', 'VerticalRay', 'VerticalSegment', 'StraightLine', 'PriceLine', 'ParallelChannel', 'ParallelStraightLine', 'Brush', 'SimpleAnnotation', 'SimpleTag'];
  const styles = ['CandleSolid', 'CandleStroke', 'CandleUpStroke', 'CandleDownStroke', 'Ohlc', 'Area'];
  const periods = ['1m', '5m', '15m', '30m', '1h', '4h', '1d', '1w', '1M'];
  const events = ['VisibleRangeChanged', 'CrosshairChanged', 'OverlaysChanged', 'SelectionChanged', 'OverlayToolChanged'];
  const tokens = [
    'Series', 'Period', 'DataLoader', 'push_tick', 'ChartConfig::default()',
    'ChartConfig::single_pane()', 'ChartConfig::show_last_price_line',
    'ChartConfig::overlay_style_editor', 'ChartConfig::overlay_toolbar_groups',
    'ChartEvent', 'ChartEventListener', 'ThemeOverrides', 'AxisTickFormatters',
    'TooltipFormatter', 'AxisLayoutOptions', 'HotkeyKey', 'HotkeyAction',
    'HotkeyBinding', 'HotkeyBindings', 'export_svg', 'accessibility_summary',
    'IndicatorDefinition', 'IndicatorRegistry', 'Indicator', 'IndicatorState',
    'register_indicator', 'create_registered_indicator',
    'create_registered_indicator_on_axis', 'IndicatorParamSpec::integer',
    'set_registered_indicator_params', 'overlay_store', 'serialize_overlays',
    'deserialize_overlays', 'OVERLAY_FORMAT_VERSION', '64-bar', 'LOD'
  ];
  const boundaries = {
    '': [
      'fixed UTC offsets',
      'IANA',
      'daylight saving time',
      'no real market-data source',
      'real-time subscription lifecycle',
      'compile-time only',
      'script/DSL/Python',
      'dynamic library',
      'hot reload',
      'custom graphics',
      'Custom Overlay/graphic registration is unavailable',
      'scene-level SVG string',
      'PNG/JPEG/BMP',
      'five kinds of state events',
      'synchronously in registration order'
    ],
    'zh/': [
      '固定 UTC 偏移',
      'IANA',
      '夏令时',
      '真实行情源',
      '实时订阅生命周期',
      '编译期',
      'script/DSL/Python',
      '动态库',
      '热加载',
      '自定义图元',
      '自定义 Overlay/图元注册',
      '场景级 SVG',
      'PNG/JPEG/BMP',
      '五类状态事件',
      '同步广播'
    ]
  };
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
    expect(actualHeadings, entry.path + ' capability groups').toEqual(headings[entry.locale.prefix]);
    const codes = new Set((await doc.locator('code').allInnerTexts()).map((value) => value.trim()));
    for (const name of [...indicators, ...overlays, ...styles, ...periods, ...events]) {
      expect(codes.has(name), entry.path + ' code: ' + name).toBe(true);
    }
    for (const token of tokens) {
      expect(text, entry.path + ' token: ' + token).toContain(token);
    }
    for (const boundary of boundaries[entry.locale.prefix]) {
      expect(text, entry.path + ' boundary: ' + boundary).toContain(boundary);
    }
    const blocks = await docCodeBlocks(doc);
    const snippet = blocks.find((block) =>
      block.includes('view.register_indicator(Arc::new(HighLowChannelDef))')
    );
    expect(snippet, entry.path + ' custom-indicator snippet').toBeTruthy();
    expect(snippet).toContain('CustomIndicatorKey::new("example.high-low-channel", [20.0])');
    expect(snippet).toContain('PaneId(0)');
    expect(text).toContain('set_registered_indicator_params');
  }
});

test('guide pages never link private design records or benchmark JSON', async ({ page }) => {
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
      expect(decoded, entry.path + ' benchmark JSON: ' + href).not.toMatch(
        /benchmarks?\/[^?#]*\.json/i
      );
    }
  }
});

test('every same-origin anchor from the six guides resolves to 200', async ({ page, request }) => {
  test.setTimeout(120_000);
  const links = new Map();
  for (const entry of PAGES) {
    const response = await page.goto(BASE + entry.path, { waitUntil: 'domcontentloaded' });
    expect(response.status(), entry.path + ' status').toBe(200);
    const origin = new URL(page.url()).origin;
    const raw = await page.locator('a[href]').evaluateAll((nodes) =>
      nodes.map((node) => node.getAttribute('href')).filter(Boolean)
    );
    for (const href of raw) {
      if (href.startsWith('#')) continue;
      const url = new URL(href, page.url());
      if (url.origin !== origin) continue;
      // The preview is assembled after the VitePress build and is covered by its own spec.
      if (url.pathname.includes('/preview-web/')) continue;
      url.hash = '';
      if (!links.has(url.href)) links.set(url.href, new Set());
      links.get(url.href).add(entry.path);
    }
  }
  expect(links.size, 'unique same-origin anchors').toBeGreaterThanOrEqual(10);
  for (const [url, sources] of [...links.entries()].sort(([left], [right]) => left.localeCompare(right))) {
    const response = await request.get(url);
    expect(response.status(), url + ' linked from ' + [...sources].join(', ')).toBe(200);
  }
});