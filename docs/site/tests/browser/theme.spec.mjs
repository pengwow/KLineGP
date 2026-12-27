import { test, expect } from '@playwright/test';
import { normalizeBase } from '../../scripts/site-base.mjs';
import { LOCALES } from '../../locales.mjs';
import { allSlugs } from '../../docs-map.mjs';
import { UI } from '../../.vitepress/theme/i18n/index.mjs';
import { openLanguageMenu } from './languageSwitch.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const GUIDE = 'guide/getting-started.html';
const EN_GUIDE_PATH = BASE + GUIDE;
const ZH_GUIDE_PATH = BASE + 'zh/' + GUIDE;
const DESKTOP = { width: 1280, height: 800 };
const TABLET = { width: 1024, height: 768 };
const MOBILE = { width: 390, height: 844 };
const ENGLISH_TOPICS = UI.en.site.guideTopics.map((topic) => topic.label);
const CHINESE_TOPICS = UI.zh.site.guideTopics.map((topic) => topic.label);

// Each test gets its own pristine context: VitePress stores the appearance choice in
// localStorage and the theme switch must never leak between assertions or tests.
async function withFreshPage(browser, viewport, run) {
  const context = await browser.newContext({ viewport, locale: 'en-US' });
  const page = await context.newPage();
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  try {
    await run(page, requests);
  } finally {
    await context.close();
  }
}

function parseRgb(color) {
  const match = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)/i.exec(color);
  if (!match) throw new Error('Cannot parse color: ' + color);
  return match.slice(1, 4).map(Number);
}

function channelLuminance(value) {
  const channel = value / 255;
  return channel <= 0.03928 ? channel / 12.92 : Math.pow((channel + 0.055) / 1.055, 2.4);
}

function luminance(rgb) {
  return (
    0.2126 * channelLuminance(rgb[0]) +
    0.7152 * channelLuminance(rgb[1]) +
    0.0722 * channelLuminance(rgb[2])
  );
}

function contrastRatio(foreground, background) {
  const lighter = Math.max(luminance(foreground), luminance(background));
  const darker = Math.min(luminance(foreground), luminance(background));
  return (lighter + 0.05) / (darker + 0.05);
}

// Resolve custom properties through a temporary element so var() chains and
// whatever color syntax the tokens use come out as concrete rgb() values.
async function tokenContrast(page, foregroundVariable, backgroundVariable) {
  const colors = await page.evaluate(
    ({ foregroundVariable, backgroundVariable }) => {
      const probe = document.createElement('div');
      probe.setAttribute('aria-hidden', 'true');
      probe.style.cssText =
        'position:fixed;left:-10px;top:-10px;width:1px;height:1px;pointer-events:none;';
      probe.style.color = 'var(' + foregroundVariable + ')';
      probe.style.backgroundColor = 'var(' + backgroundVariable + ')';
      document.body.appendChild(probe);
      const styles = getComputedStyle(probe);
      const result = { foreground: styles.color, background: styles.backgroundColor };
      probe.remove();
      return result;
    },
    { foregroundVariable, backgroundVariable }
  );
  return contrastRatio(parseRgb(colors.foreground), parseRgb(colors.background));
}

async function expectTokenContrast(page) {
  for (const variable of ['--vp-c-text-1', '--vp-c-brand-1']) {
    const ratio = await tokenContrast(page, variable, '--vp-c-bg');
    expect(ratio, variable + ' on --vp-c-bg must reach WCAG AA').toBeGreaterThanOrEqual(4.5);
  }
}

async function readThemeSnapshot(page) {
  return page.evaluate(() => {
    const style = (selector) => {
      const element = document.querySelector(selector);
      return element ? getComputedStyle(element) : null;
    };
    const body = getComputedStyle(document.body);
    const sidebar = style('.VPSidebar');
    const sidebarLink = style('.VPSidebar a');
    const navLink = style('.VPNavBarMenu a');
    const heading = style('.vp-doc h1');
    return {
      bodyBg: body.backgroundColor,
      bodyColor: body.color,
      sidebarBg: sidebar ? sidebar.backgroundColor : null,
      sidebarLinkColor: sidebarLink ? sidebarLink.color : null,
      navLinkColor: navLink ? navLink.color : null,
      headingFontFamily: heading ? heading.fontFamily : null,
    };
  });
}

function fontFamilies(stack) {
  return stack
    .split(',')
    .map((family) => family.trim().replace(/^["']|["']$/g, '').toLowerCase())
    .filter(Boolean);
}

async function expectNoHorizontalOverflow(page) {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
  }));
  expect(metrics.scrollWidth, 'document must not scroll sideways').toBeLessThanOrEqual(
    metrics.innerWidth
  );
}

// Visible top-level nav cells must stay inside the viewport and never overlap.
async function expectCleanNavGeometry(page, viewportWidth) {
  const cells = await page.evaluate(() => {
    const nodes = [
      document.querySelector('.VPNavBarTitle'),
      ...document.querySelectorAll('.VPNavBar .content-body > *'),
    ].filter(Boolean);
    return nodes.map((element) => {
      const styles = getComputedStyle(element);
      const rect = element.getBoundingClientRect();
      return {
        name: String(element.className || element.tagName),
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        visible:
          styles.display !== 'none' &&
          styles.visibility !== 'hidden' &&
          rect.width > 0 &&
          rect.height > 0,
      };
    });
  });
  const visible = cells.filter((cell) => cell.visible);
  for (const cell of visible) {
    expect(cell.x, cell.name + ' must start inside the viewport').toBeGreaterThanOrEqual(-0.5);
    expect(
      cell.x + cell.width,
      cell.name + ' must end inside the viewport'
    ).toBeLessThanOrEqual(viewportWidth + 0.5);
  }
  for (let first = 0; first < visible.length; first += 1) {
    for (let second = first + 1; second < visible.length; second += 1) {
      const a = visible[first];
      const b = visible[second];
      const overlapX = Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x);
      const overlapY = Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y);
      expect(
        overlapX > 1 && overlapY > 1,
        a.name + ' overlaps ' + b.name
      ).toBe(false);
    }
  }
}

test('default shell is Deep Tape dark with branded nav, local search and guide sidebar', async ({
  browser,
}) => {
  await withFreshPage(browser, DESKTOP, async (page, requests) => {
    await page.goto(GUIDE, { waitUntil: 'networkidle' });
    await expect(page.locator('.DocSearch-Button')).toBeVisible();

    // Default appearance and document identity.
    await expect(page.locator('html')).toHaveClass(/\bdark\b/);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expect(page).toHaveTitle(/KLineGP/);
    const backgrounds = await page.evaluate(() => ({
      body: getComputedStyle(document.body).backgroundColor,
      html: getComputedStyle(document.documentElement).backgroundColor,
    }));
    expect(backgrounds.body).toBe('rgb(5, 10, 15)');
    expect(backgrounds.html).toBe('rgb(5, 10, 15)');

    // No remote or bundled web fonts: system stacks only.
    const fontRequests = requests.filter((url) =>
      /fonts\.(googleapis|gstatic)\.com/i.test(url)
    );
    expect(fontRequests, 'remote font requests').toEqual([]);
    const remoteStyleSheets = await page.evaluate(() =>
      [...document.querySelectorAll('link[rel~="stylesheet"]')]
        .map((link) => link.getAttribute('href') || '')
        .filter((href) => /fonts\.(googleapis|gstatic)\.com/i.test(href))
    );
    expect(remoteStyleSheets, 'remote font stylesheets').toEqual([]);
    const fontFaceRules = await page.evaluate(() => {
      let count = 0;
      for (const sheet of document.styleSheets) {
        let rules;
        try {
          rules = sheet.cssRules;
        } catch {
          continue;
        }
        for (const rule of rules) {
          if (rule.constructor && rule.constructor.name === 'CSSFontFaceRule') count += 1;
        }
      }
      return count;
    });
    expect(fontFaceRules, '@font-face rules').toBe(0);

    // Brand mark, wordmark and GP emphasis.
    const logo = page.locator('.VPNavBarTitle img');
    await expect(logo).toBeVisible();
    await expect(logo).toHaveAttribute('src', /\/brand-mark\.svg$/);
    await expect(logo).toHaveAttribute('alt', 'KLineGP');
    await expect
      .poll(() => logo.evaluate((image) => image.naturalWidth), {
        message: 'brand mark must decode',
      })
      .toBeGreaterThan(0);
    const logoBox = await logo.boundingBox();
    expect(logoBox).not.toBeNull();
    expect(logoBox.height).toBeGreaterThanOrEqual(28);
    expect(logoBox.height).toBeLessThanOrEqual(32);
    const wordmark = page.locator('.VPNavBarTitle em');
    await expect(wordmark).toHaveText('GP');
    const emphasis = await wordmark.evaluate((element) => {
      const styles = getComputedStyle(element);
      return { fontStyle: styles.fontStyle, color: styles.color };
    });
    expect(emphasis.fontStyle, 'GP must be upright').toBe('normal');
    expect(emphasis.color, 'GP mint accent').toBe('rgb(120, 244, 210)');

    // Localized default navigation with static guide targets.
    const nav = page.locator('.VPNavBarMenu');
    await expect(nav).toBeVisible();
    const documentation = nav.getByRole('link', { name: /documentation/i });
    const demo = nav.getByRole('link', { name: /demo/i });
    const github = nav.getByRole('link', { name: /github/i });
    await expect(documentation).toBeVisible();
    await expect(demo).toBeVisible();
    await expect(github).toBeVisible();
    await expect(documentation).toHaveAttribute('href', EN_GUIDE_PATH);
    await expect(demo).toHaveAttribute('href', BASE + 'preview-web/');
    await expect(demo).toHaveAttribute('target', '_blank');
    await expect(demo).toHaveAttribute('rel', /noopener/);
    await expect(github).toHaveAttribute('target', '_blank');
    await expect(github).toHaveAttribute('rel', /noopener/);
    // VitePress draws the external-link glyph itself; literal arrows duplicate it.
    await expect(demo).toHaveText('Demo');
    await expect(github).toHaveText('GitHub');
    for (const link of [demo, github]) {
      await expect(link).toHaveClass(/vp-external-link-icon/);
      const icon = await link.evaluate((element) => {
        const styles = getComputedStyle(element, '::after');
        return { content: styles.content, width: styles.width, height: styles.height };
      });
      expect(icon.content, 'external glyph is rendered by the link pseudo-element').not.toBe('none');
      expect(parseFloat(icon.width), 'external glyph width').toBeGreaterThan(0);
      expect(parseFloat(icon.height), 'external glyph height').toBeGreaterThan(0);
    }

    // The default search button survives and the menu is moved left of it by CSS.
    const searchButton = page.locator('.VPNavBarSearch .DocSearch-Button');
    await expect(searchButton).toBeVisible();
    await expect(page.locator('.VPNavBarTranslations')).toBeHidden();
    const menuBox = await nav.boundingBox();
    const searchBox = await searchButton.boundingBox();
    expect(menuBox, 'menu box').not.toBeNull();
    expect(searchBox, 'search box').not.toBeNull();
    expect(menuBox.x, 'menu x must be left of the search control').toBeLessThan(searchBox.x);
    expect(menuBox.x + menuBox.width).toBeLessThanOrEqual(searchBox.x + 1);

    // Guide sidebar: every topic link plus the localized external Project group.
    const sidebar = page.locator('.VPSidebar');
    await expect(sidebar).toBeVisible();
    const topicAnchors = sidebar.locator('a[href^="' + BASE + 'guide/"]');
    await expect(topicAnchors).toHaveCount(allSlugs().length);
    expect((await topicAnchors.allTextContents()).map((text) => text.trim())).toEqual(
      ENGLISH_TOPICS
    );
    await expect(sidebar.getByText('Project', { exact: true })).toBeVisible();
    await expect(
      sidebar.getByRole('link', { name: 'Performance benchmark notes' })
    ).toHaveAttribute('href', /github\.com\/pengwow\/KLineGP\/blob\/main\/docs\/benchmark\.md$/);
  });
});

test('appearance toggle switches to the cool light tokens with AA contrast', async ({ browser }) => {
  await withFreshPage(browser, DESKTOP, async (page) => {
    await page.goto(GUIDE, { waitUntil: 'networkidle' });
    await expect(page.locator('html')).toHaveClass(/\bdark\b/);
    await expect(page.locator('.VPNavBarAppearance button')).toBeVisible();
    await expectTokenContrast(page);
    const dark = await readThemeSnapshot(page);
    expect(dark.bodyBg).toBe('rgb(5, 10, 15)');
    expect(dark.bodyColor).toBe('rgb(228, 239, 236)');
    expect(dark.sidebarBg).toBe('rgb(8, 17, 24)');

    const headingFamilies = fontFamilies(dark.headingFontFamily || '');
    expect(headingFamilies, 'H1 system sans stack').toContain('avenir next');
    expect(headingFamilies).toContain('helvetica neue');
    expect(headingFamilies).toContain('system-ui');
    expect(headingFamilies).toContain('sans-serif');
    expect(headingFamilies).not.toContain('serif');
    expect(headingFamilies).not.toContain('georgia');

    await page.locator('.VPNavBarAppearance button').click();
    await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
    await expect
      .poll(() => page.evaluate(() => getComputedStyle(document.body).backgroundColor))
      .toBe('rgb(237, 243, 243)');
    const light = await readThemeSnapshot(page);
    expect(light.bodyBg).toBe('rgb(237, 243, 243)');
    expect(light.bodyColor).toBe('rgb(11, 32, 35)');
    expect(light.sidebarBg).toBe('rgb(247, 251, 251)');
    expect(light.bodyColor).not.toBe(dark.bodyColor);
    expect(light.sidebarBg).not.toBe(dark.sidebarBg);
    expect(light.sidebarLinkColor).not.toBe(dark.sidebarLinkColor);
    expect(light.navLinkColor).not.toBe(dark.navLinkColor);
    await expectTokenContrast(page);
  });
});

test('code blocks keep readable GitHub Dark syntax colors in both appearances', async ({
  browser
}) => {
  await withFreshPage(browser, DESKTOP, async (page) => {
    await page.goto('guide/embedding.html', { waitUntil: 'networkidle' });
    await expect(page.locator('html')).toHaveClass(/\bdark\b/);
    for (const appearance of ['dark', 'light']) {
      if (appearance === 'light') {
        await page.locator('.VPNavBarAppearance button').click();
        await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
      }
      const sample = await page.evaluate(() => {
        const container = document.querySelector('.vp-doc div[class*="language-"]');
        const block = container.querySelector('pre');
        const code = block.querySelector('code');
        const colors = new Map();
        for (const span of block.querySelectorAll('span[style*="--shiki-light"]')) {
          const text = span.textContent.trim();
          if (!text) continue;
          const color = getComputedStyle(span).color;
          if (!colors.has(color)) colors.set(color, text.slice(0, 24));
        }
        return {
          background: getComputedStyle(container).backgroundColor,
          codeColor: getComputedStyle(code).color,
          tokens: [...colors.entries()].map(([color, text]) => ({ color, text }))
        };
      });
      expect(sample.tokens.length, appearance + ' token colors').toBeGreaterThan(2);
      const background = parseRgb(sample.background);
      for (const token of sample.tokens) {
        const ratio = contrastRatio(parseRgb(token.color), background);
        expect(
          ratio,
          appearance + ' token ' + token.color + ' (' + token.text + ') on ' + sample.background
        ).toBeGreaterThanOrEqual(4.5);
      }
      const codeRatio = contrastRatio(parseRgb(sample.codeColor), background);
      expect(codeRatio, appearance + ' default code text contrast').toBeGreaterThanOrEqual(4.5);
    }
  });
});

test('language menu maps the same guide across all eight locales', async ({ browser }) => {
  await withFreshPage(browser, DESKTOP, async (page) => {
    await page.goto(GUIDE, { waitUntil: 'networkidle' });
    let switcher = await openLanguageMenu(page);
    await expect(switcher.locator('summary')).toContainText('EN');
    for (const locale of LOCALES) {
      const link = switcher.locator('a[data-locale="' + locale.code + '"]');
      await expect(link).toBeVisible();
      await expect(link).toHaveText(locale.label);
      await expect(link).toHaveAttribute('lang', locale.lang);
      await expect(link).toHaveAttribute('hreflang', locale.lang);
      await expect(link).toHaveAttribute('href', BASE + locale.routePrefix + GUIDE);
      if (locale.code === 'en') {
        await expect(link).toHaveAttribute('aria-current', 'page');
      } else {
        await expect(link).not.toHaveAttribute('aria-current', 'page');
      }
    }

    await switcher.locator('a[data-locale="zh"]').click();
    await page.waitForURL((url) => url.pathname === ZH_GUIDE_PATH);
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN');
    await expect(page.locator('.vp-doc h1')).toHaveText('快速开始');
    // Built-in theme chrome follows the locale too, not only our own labels.
    await expect(page.locator('.VPNavBarSearch .DocSearch-Button')).toHaveAttribute(
      'aria-label',
      '搜索'
    );
    await expect(page.locator('.VPDocFooter')).toContainText('下一页');
    switcher = await openLanguageMenu(page);
    await expect(switcher.locator('a[data-locale="zh"]')).toHaveAttribute(
      'aria-current',
      'page'
    );
    const englishBack = switcher.locator('a[data-locale="en"]');
    await expect(englishBack).toHaveAttribute('href', EN_GUIDE_PATH);
    const chineseSidebar = page.locator('.VPSidebar');
    const chineseTopics = chineseSidebar.locator('a[href^="' + BASE + 'zh/guide/"]');
    await expect(chineseTopics).toHaveCount(allSlugs().length);
    expect((await chineseTopics.allTextContents()).map((text) => text.trim())).toEqual(
      CHINESE_TOPICS
    );
    await expect(chineseSidebar.getByText('项目', { exact: true })).toBeVisible();

    await englishBack.click();
    await page.waitForURL((url) => url.pathname === EN_GUIDE_PATH);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expect(page.locator('.vp-doc h1')).toHaveText('Getting Started');
    switcher = await openLanguageMenu(page);
    await expect(switcher.locator('a[data-locale="en"]')).toHaveAttribute(
      'aria-current',
      'page'
    );
  });
});

test('language menu maps every home route', async ({ browser }) => {
  await withFreshPage(browser, DESKTOP, async (page) => {
    await page.goto(BASE, { waitUntil: 'networkidle' });
    let switcher = await openLanguageMenu(page);
    for (const locale of LOCALES) {
      const link = switcher.locator('a[data-locale="' + locale.code + '"]');
      await expect(link).toHaveAttribute('href', BASE + locale.routePrefix);
      if (locale.code === 'en') {
        await expect(link).toHaveAttribute('aria-current', 'page');
      }
    }

    await switcher.locator('a[data-locale="zh"]').click();
    await page.waitForURL((url) => url.pathname === BASE + 'zh/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN');
    switcher = await openLanguageMenu(page);
    await expect(switcher.locator('a[data-locale="zh"]')).toHaveAttribute(
      'aria-current',
      'page'
    );
    await expect(switcher.locator('a[data-locale="en"]')).toHaveAttribute(
      'href',
      BASE
    );

    await switcher.locator('a[data-locale="ja"]').click();
    await page.waitForURL((url) => url.pathname === BASE + 'ja/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja-JP');
    switcher = await openLanguageMenu(page);
    await expect(switcher.locator('a[data-locale="ja"]')).toHaveAttribute(
      'aria-current',
      'page'
    );
    await expect(switcher.locator('a[data-locale="en"]')).toHaveAttribute(
      'href',
      BASE
    );

    await switcher.locator('a[data-locale="en"]').click();
    await page.waitForURL((url) => url.pathname === BASE);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
  });
});

test('1024px keeps the menu left of search and the language switch visible without overflow', async ({
  browser,
}) => {
  await withFreshPage(browser, TABLET, async (page) => {
    await page.goto(GUIDE, { waitUntil: 'networkidle' });
    await expect(page.locator('.DocSearch-Button')).toBeVisible();
    const menu = page.locator('.VPNavBarMenu');
    await expect(menu).toBeVisible();
    await expect(page.locator('.dt-lang-switch')).toBeVisible();
    const menuBox = await menu.boundingBox();
    const searchBox = await page.locator('.DocSearch-Button').boundingBox();
    const languageBox = await page.locator('.dt-lang-switch').boundingBox();
    expect(menuBox, 'menu box').not.toBeNull();
    expect(searchBox, 'search box').not.toBeNull();
    expect(languageBox, 'language switch box').not.toBeNull();
    expect(menuBox.x, 'menu x').toBeLessThan(searchBox.x);
    expect(menuBox.x + menuBox.width).toBeLessThanOrEqual(searchBox.x + 1);
    expect(searchBox.x + searchBox.width).toBeLessThanOrEqual(languageBox.x + 1);
    await expectCleanNavGeometry(page, TABLET.width);
    await expectNoHorizontalOverflow(page);
  });
});

test('390px keeps the compact language switch usable with no nav collisions', async ({ browser }) => {
  await withFreshPage(browser, MOBILE, async (page) => {
    await page.goto(GUIDE, { waitUntil: 'networkidle' });
    await expect(page.locator('.DocSearch-Button')).toBeVisible();
    await expect(page.locator('.VPNavBarHamburger')).toBeVisible();
    await expect(page.locator('.VPNavBarMenu')).toBeHidden();
    const switcher = await openLanguageMenu(page);
    const chinese = switcher.locator('a[data-locale="zh"]');
    await expect(chinese).toBeVisible();
    const menuBox = await switcher.locator('.dt-lang-switch__menu').boundingBox();
    expect(menuBox, 'language menu box').not.toBeNull();
    expect(menuBox.x).toBeGreaterThanOrEqual(0);
    expect(menuBox.x + menuBox.width).toBeLessThanOrEqual(MOBILE.width + 0.5);
    await expectCleanNavGeometry(page, MOBILE.width);
    await expectNoHorizontalOverflow(page);

    await chinese.click();
    await page.waitForURL((url) => url.pathname === ZH_GUIDE_PATH);
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN');
    await expect(page.locator('.vp-doc h1')).toHaveText('快速开始');
    const chineseSwitcher = await openLanguageMenu(page);
    await expect(chineseSwitcher).toBeVisible();
    await expectNoHorizontalOverflow(page);
    expect(
      (await chineseSwitcher.locator('a[data-locale="en"]').getAttribute('href')) || ''
    ).toBe(EN_GUIDE_PATH);
  });
});

test('appearance toggle stays visible beside the language switch at every nav width', async ({
  browser
}) => {
  const viewports = [
    DESKTOP,
    TABLET,
    { width: 768, height: 900 },
    { width: 512, height: 900 },
    MOBILE
  ];
  for (const viewport of viewports) {
    await withFreshPage(browser, viewport, async (page) => {
      await page.goto(GUIDE, { waitUntil: 'networkidle' });
      const toggle = page.locator('.VPNavBarAppearance');
      await expect(toggle, 'appearance toggle at ' + viewport.width + 'px').toBeVisible();
      await expect(toggle.locator('button')).toBeVisible();
      // The ellipsis must not keep a second copy of the appearance switch.
      await expect(page.locator('.VPNavBarExtra')).toBeHidden();
      const appearanceBox = await toggle.boundingBox();
      const languageBox = await page.locator('.dt-lang-switch').boundingBox();
      expect(appearanceBox, 'appearance box at ' + viewport.width + 'px').not.toBeNull();
      expect(languageBox, 'language box at ' + viewport.width + 'px').not.toBeNull();
      const gap = languageBox.x - (appearanceBox.x + appearanceBox.width);
      expect(gap, 'appearance/language gap at ' + viewport.width + 'px').toBeGreaterThanOrEqual(0);
      expect(gap, 'appearance/language gap at ' + viewport.width + 'px').toBeLessThanOrEqual(16);
      await expectCleanNavGeometry(page, viewport.width);
      await expectNoHorizontalOverflow(page);

      if (viewport.width === MOBILE.width) {
        await page.locator('.VPNavBarHamburger').click();
        await expect(page.locator('.VPNavScreen')).toBeVisible();
        // The drawer must not offer a second, duplicate appearance switch.
        await expect(page.locator('.VPNavScreen .appearance')).toBeHidden();
        await expect(toggle).toBeVisible();
        await page.locator('.VPNavBarHamburger').click();
        await expect(page.locator('.VPNavScreen')).toBeHidden();
      }

      await expect(page.locator('html')).toHaveClass(/\bdark\b/);
      await toggle.locator('button').click();
      await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
      await expect(toggle).toBeVisible();
      await expectCleanNavGeometry(page, viewport.width);
      await expectNoHorizontalOverflow(page);
    });
  }
});
