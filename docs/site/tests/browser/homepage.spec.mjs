import { test, expect } from '@playwright/test';
import { normalizeBase } from '../../scripts/site-base.mjs';
import { LOCALES } from '../../locales.mjs';
import { UI } from '../../.vitepress/theme/i18n/index.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const EN_HOME = BASE;
const ZH_HOME = BASE + 'zh/';
const PREVIEW = BASE + 'preview-web/';
const TUI_PREVIEW = BASE + 'preview-tui/';
const EN_GUIDE = BASE + 'guide/';
const ZH_GUIDE = BASE + 'zh/guide/';

const DESKTOP = { width: 1440, height: 980 };
const TABLET = { width: 1024, height: 800 };
const MOBILE = { width: 390, height: 844 };

const EN_SPECS = [
  ['01', 'Core without UI', 'Pure computation core with no renderer dependency'],
  ['02', 'GPUI + TUI renderers', 'The same scene on desktop and in the terminal'],
  ['03', 'Market primitives', 'Indicators, overlays, tick replay and market depth'],
  ['04', 'Compile-time indicators', 'Bring custom indicator logic in Rust']
];

const ZH_SPECS = [
  ['01', '无 UI 的纯计算核心', '纯计算核心，不依赖渲染端'],
  ['02', 'GPUI 与终端 TUI 渲染', '同一场景，桌面与终端双端呈现'],
  ['03', '行情基础原语', '指标、覆盖层、Tick 回放与盘口'],
  ['04', '编译期自定义指标', '用 Rust 提供自己的指标逻辑']
];

// 首页文档入口从 locale UI 派生，避免手写标签与导航数据不一致。
function railTopics(code, prefix) {
  const { home } = UI[code];
  return [
    ...home.topics.map((topic) => ({
      text: topic.label,
      href: BASE + prefix + 'guide/' + topic.slug + '.html'
    })),
    { text: home.allDocs, href: BASE + prefix + 'guide/getting-started.html' }
  ];
}

const EN_TOPICS = railTopics('en', '');
const ZH_TOPICS = railTopics('zh', 'zh/');

const ZH_LEFTOVERS = [
  'Read the docs',
  'OPEN THE QUICKSTART',
  'DOCUMENTATION',
  'Getting started',
  'Embedding',
  'Capabilities',
  'Performance',
  'All docs',
  'Copy install command',
  'SYNTHETIC DATA',
  'STANDBY',
  'PREVIEW NOT LOADED',
  'Open the full KLineGP Web demo',
  'FULL DEMO'
];

const EN_LEFTOVERS = [
  '阅读文档',
  '复制安装命令',
  '打开快速开始',
  '无 UI 的纯计算核心',
  '行情基础原语',
  '打开完整的 KLineGP Web Demo',
  '待机 · 尚未加载预览',
  '合成数据 · 非真实市场行情'
];

async function withHome(browser, options, run) {
  const { viewport = DESKTOP, path = EN_HOME, ...contextOptions } = options;
  const context = await browser.newContext({ locale: 'en-US', viewport, ...contextOptions });
  const page = await context.newPage();
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  try {
    await page.goto(path, { waitUntil: 'networkidle' });
    await run({ page, context, requests });
  } finally {
    await context.close();
  }
}

async function expectNoHorizontalOverflow(page) {
  const metrics = await page.evaluate(() => ({
    documentScrollWidth: document.documentElement.scrollWidth,
    bodyScrollWidth: document.body.scrollWidth,
    innerWidth: window.innerWidth
  }));
  expect(
    Math.max(metrics.documentScrollWidth, metrics.bodyScrollWidth),
    'document must not scroll sideways'
  ).toBeLessThanOrEqual(metrics.innerWidth);
}

async function expectNoPreviewRequests(requests) {
  const preview = requests.filter((url) => {
    try {
      const pathname = new URL(url).pathname;
      return pathname.includes('/preview-web/') || pathname.includes('/preview-tui/');
    } catch {
      return url.includes('/preview-web/') || url.includes('/preview-tui/');
    }
  });
  expect(preview, 'preview requests before any launch click').toEqual([]);
  expect(
    requests.filter((url) => /\.wasm(\?|$)/i.test(url)),
    'WASM requests before any launch click'
  ).toEqual([]);
}

async function expectNoLiveUi(page) {
  await expect(page.locator('iframe')).toHaveCount(0);
  await expect(
    page.locator('#terminal-keys, #terminal-telemetry, #terminal-status, #terminal-meta')
  ).toHaveCount(0);
  await expect(page.locator('#market-terminal button')).toHaveCount(0);
}

async function expectInteractiveOff(page, language) {
  await expect(page.locator('iframe')).toHaveCount(0);
  await expect(page.locator('#terminal-keys')).toBeVisible();
  await expect(page.locator('#terminal-status')).toHaveText(
    language === 'zh' ? '待机' : 'STANDBY'
  );
  await expect(page.locator('#terminal-meta')).toHaveText(
    language === 'zh' ? '尚未加载预览' : 'PREVIEW NOT LOADED'
  );
  for (const control of ['play', 'theme', 'reset', 'time', 'speed']) {
    await expect(page.locator('#terminal-' + control)).toBeDisabled();
  }
  await expect(page.locator('#terminal-power')).toBeEnabled();
  await expect(page.locator('#terminal-time .mt-key__val')).toHaveText('—');
  await expect(page.locator('#terminal-speed .mt-key__val')).toHaveText('—');
  await expect(page.locator('#terminal-launch')).toBeVisible();
  await expect(page.locator('#terminal-launch')).toBeEnabled();
  await expect(page.locator('#terminal-keys #terminal-full-demo')).toHaveCount(1);
}

async function expectPoster(page, language) {
  const poster = page.locator('#market-terminal img');
  await expect(poster).toHaveCount(1);
  await expect(poster).toBeVisible();
  await expect(poster).toHaveAttribute('width', '1280');
  await expect(poster).toHaveAttribute('height', '596');
  await expect(poster).toHaveAttribute('loading', 'eager');
  await expect(poster).toHaveAttribute('src', BASE + 'deep-tape-poster.png');
  const alt = ((await poster.getAttribute('alt')) || '').trim();
  expect(alt.length, 'poster alt text').toBeGreaterThan(10);
  if (language === 'zh') {
    expect(alt, 'Chinese poster alt').toMatch(/[\u4e00-\u9fff]/);
  } else {
    expect(alt, 'English poster alt must not contain Chinese').not.toMatch(/[\u4e00-\u9fff]/);
  }
  await expect
    .poll(
      () =>
        poster.evaluate(
          (image) =>
            image.complete &&
            image.naturalWidth === 1280 &&
            image.naturalHeight === 596,
        ),
      { message: 'poster must decode at 1280x596' }
    )
    .toBe(true);
}

async function readBoxes(page) {
  const copyBox = await page.locator('.dt-hero__copy').boundingBox();
  const terminalBox = await page.locator('#market-terminal').boundingBox();
  expect(copyBox, 'copy block bounding box').not.toBeNull();
  expect(terminalBox, 'terminal bounding box').not.toBeNull();
  return { copyBox, terminalBox };
}

async function readSpecs(page, expected) {
  const specs = page.locator('.dt-spec');
  await expect(specs).toHaveCount(4);
  for (let index = 0; index < expected.length; index += 1) {
    const spec = specs.nth(index);
    await expect(spec.locator('.dt-spec__index')).toHaveText(expected[index][0]);
    await expect(spec.locator('h3')).toHaveText(expected[index][1]);
    await expect(spec.locator('p')).toHaveText(expected[index][2]);
  }
}

async function readRailLinks(page) {
  return page.locator('.dt-rail a').evaluateAll((links) =>
    links.map((link) => ({
      text: (link.textContent || '').replace(/\s+/g, ' ').trim(),
      href: link.getAttribute('href')
    }))
  );
}

test('English home renders the Deep Tape copy, poster and docs rail without loading the preview', async ({
  browser
}) => {
  await withHome(browser, {}, async ({ page, requests }) => {
    await expect(page.locator('.dt-eyebrow')).toHaveText('RUST × GPUI / TUI · MARKET CHART ENGINE');

    const heading = page.getByRole('heading', { level: 1 });
    await expect(heading).toHaveText(/The market,\s+rendered in Rust\./);
    await expect(page.locator('.dt-hero__line--accent')).toHaveText('rendered in Rust.');

    await expect(page.locator('.dt-lead')).toHaveText(
      'KLineGP is a high-performance, Rust-native financial charting engine. You own the host and the data; GPUI and TUI share the scene, indicators, drawing and interaction.'
    );
    await expect(page.locator('.dt-lead strong')).toHaveText('You own the host and the data;');

    const docs = page.getByRole('link', { name: /Read the docs/ });
    await expect(docs).toBeVisible();
    await expect(docs).toHaveText(/Read the docs\s*→/);
    await expect(docs).toHaveAttribute('href', EN_GUIDE + 'getting-started.html');
    const quickstart = page.locator('.dt-quickstart');
    await expect(quickstart).toHaveText(/OPEN THE QUICKSTART\s*→/);
    await expect(quickstart).toHaveAttribute('href', EN_GUIDE + 'getting-started.html');

    await expect(page.locator('.dt-install')).toContainText('$');
    await expect(page.locator('.dt-install__command')).toHaveText('cargo add klinegp');
    const copy = page.getByRole('button', { name: 'Copy install command', exact: true });
    await expect(copy).toBeVisible();
    await expect(copy).toHaveText('COPY');

    await readSpecs(page, EN_SPECS);

    const rail = page.locator('.dt-rail');
    await expect(rail.locator('.dt-rail__kicker')).toHaveText('DOCUMENTATION');
    await expect(rail.locator('.dt-rail__summary')).toHaveText(UI.en.home.railSummary);
    await expect(rail.locator('a')).toHaveCount(5);
    expect(await readRailLinks(page)).toEqual(EN_TOPICS);

    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveCount(1);
    expect(await terminal.evaluate((element) => element.tagName)).toBe('SECTION');
    await expect(terminal).toHaveClass(/\bmarket-terminal\b/);
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expectInteractiveOff(page, 'en');

    const launch = page.locator('#terminal-launch');
    await expect(launch).toBeVisible();
    expect(await launch.evaluate((element) => element.tagName)).toBe('BUTTON');
    await expect(launch).toHaveAttribute('type', 'button');
    await expect(launch).toHaveAttribute('aria-label', 'Launch live preview');
    await expect(launch.locator('.mt-launch__label')).toHaveText('Launch live preview');
    await expect(launch.locator('.mt-launch__hint')).toHaveText('WEBGPU / WEBGL2 · LOADS ON DEMAND');
    expect(await launch.getAttribute('href')).toBeNull();

    const fullDemo = page.locator('#terminal-full-demo');
    await expect(fullDemo).toBeVisible();
    await expect(fullDemo).toHaveAttribute('href', PREVIEW);
    await expect(fullDemo).toHaveAttribute('target', '_blank');
    await expect(fullDemo).toHaveAttribute('rel', /noopener/);

    await expectPoster(page, 'en');
    await expectNoPreviewRequests(requests);
    await expectNoHorizontalOverflow(page);

    const bodyText = await page.locator('body').innerText();
    for (const banned of ['Concept', 'simulated', 'ROUND 02', 'Deep Tape', 'mock']) {
      expect(bodyText.toLowerCase()).not.toContain(banned.toLowerCase());
    }
    for (const leftover of EN_LEFTOVERS) {
      expect(bodyText, 'Chinese leftover in English home: ' + leftover).not.toContain(leftover);
    }

    const { copyBox, terminalBox } = await readBoxes(page);
    expect(copyBox.x + copyBox.width, 'copy must sit left of the terminal').toBeLessThanOrEqual(
      terminalBox.x + 1
    );
    for (const [name, box] of [
      ['copy', copyBox],
      ['terminal', terminalBox]
    ]) {
      expect(box.x, name + ' must start inside the viewport').toBeGreaterThanOrEqual(0);
      expect(box.x + box.width, name + ' must end inside the viewport').toBeLessThanOrEqual(
        DESKTOP.width + 0.5
      );
      expect(box.y, name + ' must not be hidden under the nav').toBeGreaterThanOrEqual(0);
      expect(box.y + box.height, name + ' must fit vertically').toBeLessThanOrEqual(
        DESKTOP.height + 0.5
      );
    }

    // The default VPHome bottom margin must be gone and the slot starts right below the nav.
    const chrome = await page.evaluate(() => {
      const home = document.querySelector('.dt-home');
      const nav = document.querySelector('.VPNav');
      const hero = document.querySelector('.VPHome');
      return {
        homeTop: home ? home.getBoundingClientRect().top : null,
        navBottom: nav ? nav.getBoundingClientRect().bottom : null,
        vpHomeMarginBottom: hero ? getComputedStyle(hero).marginBottom : null
      };
    });
    expect(chrome.homeTop).not.toBeNull();
    expect(chrome.navBottom).not.toBeNull();
    expect(chrome.homeTop - chrome.navBottom).toBeLessThanOrEqual(2);
    expect(chrome.homeTop - chrome.navBottom).toBeGreaterThanOrEqual(-2);
    expect(chrome.vpHomeMarginBottom).toBe('0px');

    // At 1440 the nav container and the home content edges line up horizontally.
    const alignment = await page.evaluate(() => {
      const home = document.querySelector('.dt-home');
      const nav = document.querySelector('.VPNavBar .container');
      if (!home || !nav) return null;
      const homeRect = home.getBoundingClientRect();
      const homeStyle = getComputedStyle(home);
      const navRect = nav.getBoundingClientRect();
      return {
        homeLeft: homeRect.left + parseFloat(homeStyle.paddingLeft),
        homeRight: homeRect.right - parseFloat(homeStyle.paddingRight),
        navLeft: navRect.left,
        navRight: navRect.right
      };
    });
    expect(alignment, 'nav and home geometry').not.toBeNull();
    expect(Math.abs(alignment.homeLeft - alignment.navLeft)).toBeLessThanOrEqual(1);
    expect(Math.abs(alignment.homeRight - alignment.navRight)).toBeLessThanOrEqual(1);
  });
});

test('the homepage TV shows the GPUI/TUI switch by default and switches to the TUI preview', async ({
  browser
}) => {
  await withHome(browser, {}, async ({ page, requests }) => {
    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-mode', 'gpui');
    const gpui = page.locator('#terminal-mode-gpui');
    const tui = page.locator('#terminal-mode-tui');
    await expect(gpui).toBeVisible();
    await expect(tui).toBeVisible();
    await expect(gpui).toHaveAttribute('aria-pressed', 'true');
    await expect(tui).toHaveAttribute('aria-pressed', 'false');

    await tui.click();
    await expect(terminal).toHaveAttribute('data-mode', 'tui');
    await expect(terminal).not.toHaveAttribute('data-switching', 'true');
    await expect(tui).toHaveAttribute('aria-pressed', 'true');
    await expect(gpui).toHaveAttribute('aria-pressed', 'false');
    await expect(page.locator('#market-terminal img')).toHaveAttribute(
      'src',
      BASE + 'deep-tape-tui-poster.png'
    );
    await expect(page.locator('#terminal-full-demo')).toHaveAttribute('href', TUI_PREVIEW);
    await expect(page.locator('#terminal-launch .mt-launch__label')).toHaveText('Launch TUI demo');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expectNoPreviewRequests(requests);

    await gpui.click();
    await expect(terminal).toHaveAttribute('data-mode', 'gpui');
    await expect(terminal).not.toHaveAttribute('data-switching', 'true');
    await expect(page.locator('#terminal-full-demo')).toHaveAttribute('href', PREVIEW);
    await expectNoPreviewRequests(requests);
  });
});

test('the GPUI/TUI switch is enlarged with a clear active indicator', async ({ browser }) => {
  await withHome(browser, {}, async ({ page }) => {
    const styles = await page.evaluate(() => {
      const read = (id) => {
        const el = document.getElementById(id);
        const style = getComputedStyle(el);
        const dot = getComputedStyle(el, '::before');
        const rect = el.getBoundingClientRect();
        return {
          fontSize: style.fontSize,
          padding: style.padding,
          minWidth: style.minWidth,
          backgroundImage: style.backgroundImage,
          dotContent: dot.content,
          dotWidth: dot.width,
          height: Math.round(rect.height)
        };
      };
      return { gpui: read('terminal-mode-gpui'), tui: read('terminal-mode-tui') };
    });

    expect(styles.gpui).toMatchObject({ fontSize: '12px', padding: '8px 18px', minWidth: '72px' });
    expect(styles.tui).toMatchObject({ fontSize: '12px', padding: '8px 18px', minWidth: '72px' });
    expect(styles.gpui.backgroundImage).toContain('gradient');
    expect(styles.tui.backgroundImage).toBe('none');
    expect(styles.gpui.dotContent).not.toBe('none');
    expect(styles.tui.dotContent).not.toBe('none');
    expect(styles.gpui.dotWidth).not.toBe('0px');
    expect(styles.gpui.height).toBeGreaterThanOrEqual(32);
  });
});

test('switching modes flips the TV at its midpoint and ignores clicks while flipping', async ({
  browser
}) => {
  await withHome(browser, {}, async ({ page }) => {
    const terminal = page.locator('#market-terminal');
    await page.evaluate(() => {
      const term = document.querySelector('#market-terminal');
      const chassis = term.querySelector('.mt-chassis');
      window.__flipTrace = { switchingSeen: false, switchedAtSide: false, animations: 0 };
      const observer = new MutationObserver(() => {
        const switching = term.getAttribute('data-switching') === 'true';
        if (switching) window.__flipTrace.switchingSeen = true;
        if (switching && term.getAttribute('data-mode') === 'tui') {
          window.__flipTrace.switchedAtSide = true;
        }
        window.__flipTrace.animations = Math.max(
          window.__flipTrace.animations,
          chassis.getAnimations().length
        );
      });
      observer.observe(term, { attributes: true, attributeFilter: ['data-mode', 'data-switching'] });
    });

    await page.locator('#terminal-mode-tui').click();
    await page.waitForFunction(
      () => {
        const term = document.querySelector('#market-terminal');
        const chassis = term.querySelector('.mt-chassis');
        const count = chassis.getAnimations().length;
        window.__flipTrace.animations = Math.max(window.__flipTrace.animations, count);
        return term.getAttribute('data-switching') === 'true' && count > 0;
      },
      null,
      { timeout: 3000 }
    );
    await page.evaluate(() => document.getElementById('terminal-mode-gpui').click());
    await expect(terminal).toHaveAttribute('data-mode', 'tui');
    await expect(terminal).not.toHaveAttribute('data-switching', 'true');
    await expect
      .poll(() => page.evaluate(() => document.querySelector('.mt-chassis').getAnimations().length))
      .toBe(0);

    const trace = await page.evaluate(() => window.__flipTrace);
    expect(trace.switchingSeen).toBe(true);
    expect(trace.switchedAtSide).toBe(true);
    expect(trace.animations).toBeGreaterThan(0);
    const inline = await page.evaluate(() => {
      const chassis = document.querySelector('.mt-chassis');
      return { transform: chassis.style.transform, filter: chassis.style.filter };
    });
    expect(inline).toEqual({ transform: '', filter: '' });
    await expect(page.locator('#terminal-mode-tui')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#terminal-mode-gpui')).toHaveAttribute('aria-pressed', 'false');
  });
});

test('prefers-reduced-motion switches modes without the TV flip', async ({ browser }) => {
  await withHome(browser, { reducedMotion: 'reduce' }, async ({ page }) => {
    const terminal = page.locator('#market-terminal');
    await page.evaluate(() => {
      const term = document.querySelector('#market-terminal');
      window.__reducedSwitching = false;
      const observer = new MutationObserver(() => {
        if (term.getAttribute('data-switching') === 'true') window.__reducedSwitching = true;
      });
      observer.observe(term, { attributes: true, attributeFilter: ['data-switching'] });
    });

    await page.locator('#terminal-mode-tui').click();
    await expect(terminal).toHaveAttribute('data-mode', 'tui');
    await expect(terminal).not.toHaveAttribute('data-switching', 'true');
    expect(await page.evaluate(() => window.__reducedSwitching)).toBe(false);
    expect(
      await page.evaluate(() => document.querySelector('.mt-chassis').getAnimations().length)
    ).toBe(0);
  });
});

test('the homepage TV deep-links to TUI mode without the old tui-demo gate', async ({ browser }) => {
  await withHome(browser, { path: EN_HOME + '?mode=tui' }, async ({ page, requests }) => {
    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-mode', 'tui');
    await expect(page.locator('#terminal-mode-tui')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#terminal-mode-gpui')).toBeVisible();
    await expect(page.locator('#market-terminal img')).toHaveAttribute(
      'src',
      BASE + 'deep-tape-tui-poster.png'
    );
    await expect(page.locator('#terminal-full-demo')).toHaveAttribute('href', TUI_PREVIEW);
    await expect(page.locator('#terminal-launch')).toBeVisible();
    await expectNoPreviewRequests(requests);
  });
});

test('launching the TUI preview from the homepage TV boots the WASM terminal', async ({ browser }) => {
  test.setTimeout(60_000);
  await withHome(browser, {}, async ({ page }) => {
    const terminal = page.locator('#market-terminal');
    await page.locator('#terminal-mode-tui').click();
    await expect(terminal).toHaveAttribute('data-mode', 'tui');
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 40_000 });
    await expect(page.locator('#preview-frame')).toHaveAttribute('src', /preview-tui\//);
    const hook = await page.evaluate(() => {
      const frame = document.querySelector('#preview-frame');
      const tui = frame && frame.contentWindow && frame.contentWindow.__klinegpTui;
      return tui ? { ready: tui.ready, dimensions: tui.dimensions, state: tui.state } : null;
    });
    expect(hook, 'TUI debug hook').not.toBeNull();
    expect(hook.ready).toBe(true);
    expect(hook.dimensions.cols).toBeGreaterThan(0);
    expect(hook.state.playing).toBe(true);
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
  });
});

test('Chinese home localizes every functional label and links to the Chinese guide', async ({
  browser
}) => {
  await withHome(browser, { path: ZH_HOME }, async ({ page, requests }) => {
    await expect(page.locator('.dt-eyebrow')).toHaveText('RUST × GPUI / TUI · 金融图表引擎');
    const heading = page.getByRole('heading', { level: 1 });
    await expect(heading).toHaveText(/行情，\s+用 Rust 渲染。/);
    await expect(page.locator('.dt-lead')).toHaveText(
      'KLineGP 是高性能的 Rust 原生金融图表引擎。宿主掌握窗口与数据；GPUI 与终端 TUI 共享场景、指标、绘制和交互。'
    );
    await expect(page.locator('.dt-lead strong')).toHaveText('宿主掌握窗口与数据；');

    const docs = page.getByRole('link', { name: /阅读文档/ });
    await expect(docs).toHaveText(/阅读文档\s*→/);
    await expect(docs).toHaveAttribute('href', ZH_GUIDE + 'getting-started.html');
    const quickstart = page.locator('.dt-quickstart');
    await expect(quickstart).toHaveText(/打开快速开始\s*→/);
    await expect(quickstart).toHaveAttribute('href', ZH_GUIDE + 'getting-started.html');

    await expect(page.locator('.dt-install__command')).toHaveText('cargo add klinegp');
    const copy = page.getByRole('button', { name: '复制安装命令', exact: true });
    await expect(copy).toHaveText('复制');
    await readSpecs(page, ZH_SPECS);

    const rail = page.locator('.dt-rail');
    await expect(rail.locator('.dt-rail__kicker')).toHaveText('文档');
    await expect(rail.locator('.dt-rail__summary')).toHaveText(UI.zh.home.railSummary);
    await expect(rail.locator('a')).toHaveCount(5);
    expect(await readRailLinks(page)).toEqual(ZH_TOPICS);

    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(page.locator('.mt-topline')).toContainText('行情显示 / WEB');
    await expect(page.locator('.mt-topline')).toContainText('01 — KLINE-DEMO');
    await expect(page.locator('.mt-rail')).toContainText('价格界面 · 合成行情');
    await expectInteractiveOff(page, 'zh');

    const launch = page.locator('#terminal-launch');
    await expect(launch).toBeVisible();
    expect(await launch.evaluate((element) => element.tagName)).toBe('BUTTON');
    await expect(launch).toHaveAttribute('aria-label', '启动实时预览');
    await expect(launch.locator('.mt-launch__label')).toHaveText('启动实时预览');
    expect(await launch.getAttribute('href')).toBeNull();
    await expect(page.locator('.mt-launch__hint')).toHaveText('WEBGPU / WEBGL2 · 按需加载');

    const fullDemo = page.locator('#terminal-full-demo');
    await expect(fullDemo).toContainText('完整 Demo');
    await expect(fullDemo).toHaveAttribute('aria-label', '在新标签页打开完整的 KLineGP Web Demo');
    await expect(fullDemo).toHaveAttribute('href', PREVIEW);

    await expect(page.locator('.mt-notes')).toContainText('启动后播放合成行情');
    await expect(page.locator('.mt-notes')).toContainText('合成数据 · 非真实市场行情');

    await expectPoster(page, 'zh');
    await expectNoPreviewRequests(requests);
    await expectNoHorizontalOverflow(page);

    const bodyText = await page.locator('body').innerText();
    for (const leftover of ZH_LEFTOVERS) {
      expect(bodyText, 'English leftover in Chinese home: ' + leftover).not.toContain(leftover);
    }
  });
});

test('the six new locales render localized home copy and keep the preview off until launch', async ({
  browser
}) => {
  const locales = LOCALES.filter((locale) => !['en', 'zh'].includes(locale.code));
  for (const locale of locales) {
    const { home, terminal: term } = UI[locale.code];
    await withHome(
      browser,
      { path: BASE + locale.routePrefix },
      async ({ page, requests }) => {
        await expect(page.locator('html')).toHaveAttribute('lang', locale.lang);
        await expect(page.locator('.dt-home')).toHaveAttribute('lang', locale.lang);
        await expect(page.locator('.dt-eyebrow')).toHaveText(home.eyebrow);
        await expect(page.getByRole('heading', { level: 1 })).toHaveText(
          new RegExp(home.h1.map((line) => line.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('[\\s\\S]*'))
        );
        await expect(page.locator('.dt-lead')).toHaveText(
          home.leadBefore + home.leadStrong + home.leadAfter
        );

        const docs = page.locator('.dt-cta');
        await expect(docs).toHaveText(home.cta);
        await expect(docs).toHaveAttribute(
          'href',
          BASE + locale.routePrefix + 'guide/getting-started.html'
        );
        await expect(page.locator('.dt-quickstart')).toHaveText(home.quickstart);
        await expect(page.locator('.dt-install__command')).toHaveText('cargo add klinegp');
        await expect(page.locator('.dt-install__copy')).toHaveText(home.copy);
        await expect(page.locator('.dt-install__copy')).toHaveAccessibleName(home.copyAria);
        await readSpecs(
          page,
          home.specs.map((spec) => [spec.index, spec.title, spec.description])
        );

        const rail = page.locator('.dt-rail');
        await expect(rail).toHaveAttribute('aria-label', home.railAria);
        await expect(rail.locator('.dt-rail__kicker')).toHaveText(home.railKicker);
        await expect(rail.locator('.dt-rail__summary')).toHaveText(home.railSummary);
        const railLinks = [
          ...home.topics.map((topic) => ({
            text: topic.label,
            href: BASE + locale.routePrefix + 'guide/' + topic.slug + '.html'
          })),
          {
            text: home.allDocs,
            href: BASE + locale.routePrefix + 'guide/getting-started.html'
          }
        ];
        expect(await readRailLinks(page)).toEqual(railLinks);

        const terminal = page.locator('#market-terminal');
        await expect(terminal).toHaveAttribute('aria-label', term.terminalAria);
        await expect(terminal).toHaveAttribute('data-phase', 'off');
        await expect(terminal).toHaveAttribute('data-can-embed', 'true');
        await expect(page.locator('iframe')).toHaveCount(0);
        await expect(page.locator('#terminal-status')).toHaveText(term.standby);
        await expect(page.locator('#terminal-meta')).toHaveText(term.notLoaded);
        await expect(page.locator('.mt-topline')).toContainText(term.stageLeft);
        await expect(page.locator('.mt-topline')).toContainText(term.stageRight);
        await expect(page.locator('.mt-rail')).toContainText(term.railLeft);
        const launch = page.locator('#terminal-launch');
        await expect(launch).toBeVisible();
        await expect(launch).toHaveAccessibleName(term.launchAria);
        await expect(launch.locator('.mt-launch__label')).toHaveText(term.launch);
        await expect(launch.locator('.mt-launch__hint')).toHaveText(term.launchHint);
        const fullDemo = page.locator('#terminal-full-demo');
        await expect(fullDemo).toHaveAttribute('href', PREVIEW);
        await expect(fullDemo).toHaveAccessibleName(term.fullDemoAria);
        await expect(page.locator('.mt-notes')).toContainText(term.noteOff);
        await expect(page.locator('.mt-notes')).toContainText(term.synthetic);
        const poster = page.locator('.mt-poster');
        if (await poster.count()) {
          await expect(poster).toHaveAttribute('alt', term.posterAlt);
        }

        await expectNoPreviewRequests(requests);
        await expectNoHorizontalOverflow(page);
      }
    );
  }
});

test('at 1024 the copy stacks above the terminal and at 390 the touch terminal does not preload the preview', async ({
  browser
}) => {
  await withHome(browser, { viewport: TABLET }, async ({ page }) => {
    await expectNoHorizontalOverflow(page);
    const { copyBox, terminalBox } = await readBoxes(page);
    expect(copyBox.y + copyBox.height, 'copy must sit above the terminal').toBeLessThanOrEqual(
      terminalBox.y + 1
    );
    expect(terminalBox.width, 'tablet terminal cap').toBeLessThanOrEqual(850.5);
    await expect(page.locator('.dt-hero__copy')).toBeVisible();
    await expect(page.locator('#market-terminal')).toBeVisible();
    await expectPoster(page, 'en');
    await expectInteractiveOff(page, 'en');
  });

  await withHome(browser, { viewport: MOBILE }, async ({ page, requests }) => {
    await expectNoHorizontalOverflow(page);
    const { copyBox, terminalBox } = await readBoxes(page);
    expect(copyBox.y + copyBox.height, 'copy must sit above the terminal at 390px').toBeLessThanOrEqual(
      terminalBox.y + 1
    );
    await expectPoster(page, 'en');
    await expectNoPreviewRequests(requests);

    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(terminal).toHaveAttribute('data-layout', 'touch');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(
      page.locator('#terminal-keys, #terminal-status, #terminal-meta, #terminal-telemetry')
    ).toHaveCount(0);

    const launch = page.locator('#terminal-launch');
    await expect(launch).toBeVisible();
    expect(await launch.evaluate((element) => element.tagName)).toBe('BUTTON');
    await expect(launch).toHaveAccessibleName('Launch live preview');
    const box = await launch.boundingBox();
    expect(box, 'launch box').not.toBeNull();
    expect(box.height, 'touch launch height').toBeGreaterThanOrEqual(48);
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(MOBILE.width + 0.5);

    const demo = page.locator('#terminal-full-demo');
    await expect(demo).toBeVisible();
    await expect(demo).toHaveAttribute('href', PREVIEW);
    await expect(demo).toHaveAttribute('target', '_blank');
    await expect(demo).toHaveAttribute('rel', /noopener/);

    const posterBox = await page.locator('#market-terminal img').boundingBox();
    expect(posterBox, 'poster box').not.toBeNull();
    expect(posterBox.width).toBeGreaterThan(200);
    expect(posterBox.x).toBeGreaterThanOrEqual(0);
    expect(posterBox.x + posterBox.width).toBeLessThanOrEqual(MOBILE.width + 0.5);
    await expectNoHorizontalOverflow(page);
  });
});

test('with JavaScript disabled the server-rendered home still has copy, poster and full-demo anchors only', async ({
  browser
}) => {
  const context = await browser.newContext({ locale: 'en-US', viewport: DESKTOP, javaScriptEnabled: false });
  const page = await context.newPage();
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  try {
    await page.goto(EN_HOME, { waitUntil: 'load' });
    await expect(page.locator('.dt-eyebrow')).toHaveText('RUST × GPUI / TUI · MARKET CHART ENGINE');
    await expect(page.locator('.dt-hero__title')).toHaveText(/The market,\s+rendered in Rust\./);
    await expect(page.locator('.dt-lead strong')).toHaveText('You own the host and the data;');
    await expect(page.getByRole('link', { name: /Read the docs/ })).toHaveAttribute(
      'href',
      EN_GUIDE + 'getting-started.html'
    );
    await expect(page.locator('.dt-install__command')).toHaveText('cargo add klinegp');
    await expect(page.getByRole('button', { name: 'Copy install command', exact: true })).toHaveText(
      'COPY'
    );
    await readSpecs(page, EN_SPECS);
    expect(await readRailLinks(page)).toEqual(EN_TOPICS);
    await expectNoLiveUi(page);

    const launch = page.locator('#terminal-launch');
    await expect(launch).toBeVisible();
    expect(await launch.evaluate((element) => element.tagName)).toBe('A');
    await expect(launch).toHaveAttribute('href', PREVIEW);
    await expect(launch).toHaveAttribute('target', '_blank');
    await expect(launch).toHaveAttribute('rel', /noopener/);
    const fullDemo = page.locator('#terminal-full-demo');
    await expect(fullDemo).toHaveAttribute('href', PREVIEW);
    await expect(fullDemo).toHaveAttribute('target', '_blank');
    await expect(fullDemo).toHaveAttribute('rel', /noopener/);

    const poster = page.locator('#market-terminal img');
    await expect(poster).toBeVisible();
    const image = await poster.evaluate((img) => ({
      complete: img.complete,
      naturalWidth: img.naturalWidth,
      naturalHeight: img.naturalHeight,
      alt: img.alt
    }));
    expect(image.complete).toBe(true);
    expect(image.naturalWidth).toBe(1280);
    expect(image.naturalHeight).toBe(596);
    expect(image.alt.trim().length).toBeGreaterThan(10);

    await expectNoPreviewRequests(requests);
  } finally {
    await context.close();
  }
});

test('COPY writes cargo add klinegp, shows COPIED briefly and reports no error', async ({
  browser
}) => {
  await withHome(
    browser,
    { permissions: ['clipboard-read', 'clipboard-write'] },
    async ({ page }) => {
      const copy = page.getByRole('button', { name: 'Copy install command', exact: true });
      await expect(copy).toHaveText('COPY');
      await expect(copy).toHaveAttribute('data-copy-state', 'idle');

      await copy.click();
      await expect(copy).toHaveText('COPIED');
      await expect(copy).toHaveAttribute('data-copy-state', 'copied');
      expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('cargo add klinegp');
      await expect(page.locator('.dt-copy-status')).toHaveText('Copied cargo add klinegp to the clipboard.');
      expect((await page.locator('.dt-copy-status').innerText()).toLowerCase()).not.toContain(
        'failed'
      );

      await expect(copy).toHaveText('COPY', { timeout: 4000 });
      await expect(copy).toHaveAttribute('data-copy-state', 'idle');
      expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('cargo add klinegp');
    }
  );
});

test('a rejected clipboard write keeps COPY and announces a localized failure', async ({ browser }) => {
  const context = await browser.newContext({ locale: 'en-US', viewport: DESKTOP });
  await context.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: () => Promise.reject(new Error('clipboard denied')),
        readText: () => Promise.resolve('')
      }
    });
  });
  const page = await context.newPage();
  try {
    await page.goto(EN_HOME, { waitUntil: 'networkidle' });
    const copy = page.getByRole('button', { name: 'Copy install command', exact: true });
    await copy.click();
    await expect(copy).toHaveAttribute('data-copy-state', 'failed');
    await expect(copy).toHaveText('COPY');
    await expect(page.locator('.dt-copy-status')).toContainText('Copy failed');
    await expect(page.locator('.dt-copy-status')).toHaveAttribute('role', 'status');
  } finally {
    await context.close();
  }
});

test('the light document theme keeps the terminal hardware obsidian and recolors the headline gradient', async ({
  browser
}) => {
  await withHome(browser, {}, async ({ page }) => {
    await expect(page.locator('html')).toHaveClass(/\bdark\b/);
    const read = () =>
      page.evaluate(() => {
        const style = (selector) => getComputedStyle(document.querySelector(selector));
        return {
          bodyBackground: getComputedStyle(document.body).backgroundColor,
          chassisBackground: style('.mt-chassis').backgroundImage,
          screenBackground: style('.mt-screen').backgroundColor,
          accentBackground: style('.dt-hero__line--accent').backgroundImage,
          accentColor: style('.dt-hero__line--accent').color,
          titleFont: style('.dt-hero__title').fontFamily,
          ctaBackground: style('.dt-cta').backgroundColor,
          ctaColor: style('.dt-cta').color,
          leadColor: style('.dt-lead').color,
          terminalColor: style('.market-terminal').color,
          toplineRight: style('.mt-topline__right').color,
          toplineLeft: style('.mt-topline__left').color,
          notesColor: style('.mt-notes').color,
          syntheticColor: style('.mt-notes__synthetic').color
        };
      });
    const dark = await read();
    await page.locator('.VPNavBarAppearance button').click();
    await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
    await expect
      .poll(() => page.evaluate(() => getComputedStyle(document.body).backgroundColor))
      .toBe('rgb(237, 243, 243)');
    const light = await read();

    expect(light.bodyBackground).toBe('rgb(237, 243, 243)');
    expect(light.screenBackground).toBe('rgb(5, 9, 13)');
    expect(light.chassisBackground).toBe(dark.chassisBackground);
    expect(light.chassisBackground).toContain('rgb(21, 35, 43)');
    expect(light.chassisBackground).toContain('rgb(9, 18, 24)');
    expect(light.terminalColor).toBe('rgb(228, 239, 236)');
    expect(light.accentBackground).toContain('rgb(8, 122, 107)');
    expect(light.accentBackground).not.toContain('rgb(120, 244, 210)');
    expect(light.accentColor).toBe('rgba(0, 0, 0, 0)');
    expect(light.ctaBackground).toBe('rgb(8, 122, 107)');
    expect(light.ctaColor).toBe('rgb(255, 255, 255)');
    expect(light.leadColor).not.toBe(dark.leadColor);
    // Stage labels and footer notes sit on the page surface and follow the light tokens.
    expect(dark.toplineRight).toBe('rgb(120, 244, 210)');
    expect(light.toplineRight).toBe('rgb(8, 122, 107)');
    expect(light.toplineLeft).toBe('rgb(82, 105, 107)');
    expect(light.notesColor).toBe('rgb(88, 112, 116)');
    expect(light.syntheticColor).toBe('rgb(82, 105, 107)');

    const families = light.titleFont
      .split(',')
      .map((family) => family.trim().replace(/^["']|["']$/g, '').toLowerCase());
    expect(families).toContain('avenir next');
    expect(families).toContain('system-ui');
    expect(families).toContain('sans-serif');
    expect(families).not.toContain('serif');
    expect(families).not.toContain('georgia');

    await expectNoHorizontalOverflow(page);
    await expectPoster(page, 'en');
  });
});
