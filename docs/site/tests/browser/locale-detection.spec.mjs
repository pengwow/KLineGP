import { test, expect } from '@playwright/test';
import { normalizeBase } from '../../scripts/site-base.mjs';
import { LOCALES } from '../../locales.mjs';
import { openLanguageMenu } from './languageSwitch.mjs';
import { UI } from '../../.vitepress/theme/i18n/index.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const EN_HOME = BASE;
const EN_GUIDE = BASE + 'guide/getting-started.html';
const DESKTOP = { width: 1024, height: 768 };

async function freshPage(browser, locale, viewport = DESKTOP) {
  const context = await browser.newContext({ viewport, locale });
  const page = await context.newPage();
  return { context, page };
}

function expectedPath(code) {
  const locale = LOCALES.find((candidate) => candidate.code === code);
  if (!locale) throw new Error('Unknown test locale ' + code);
  return BASE + locale.routePrefix;
}

test('the root redirects supported non-English browser locales; English and unknown locales stay put', async ({
  browser
}) => {
  const cases = [
    ['ja-JP', 'ja'],
    ['ko-KR', 'ko'],
    ['de-DE', 'de'],
    ['fr-FR', 'fr'],
    ['es-ES', 'es'],
    ['pt-BR', 'pt-br'],
    ['zh-CN', 'zh']
  ];
  for (const [browserLocale, code] of cases) {
    const { context, page } = await freshPage(browser, browserLocale);
    try {
      await page.goto(EN_HOME, { waitUntil: 'domcontentloaded' });
      await page.waitForURL((url) => url.pathname === expectedPath(code));
      const locale = LOCALES.find((candidate) => candidate.code === code);
      await expect(page.locator('html')).toHaveAttribute('lang', locale.lang);
      await expect(page.locator('.dt-home')).toHaveAttribute('lang', locale.lang);
    } finally {
      await context.close();
    }
  }

  for (const browserLocale of ['en-US', 'ru-RU']) {
    const { context, page } = await freshPage(browser, browserLocale);
    try {
      await page.goto(EN_HOME, { waitUntil: 'networkidle' });
      await expect(page).toHaveURL(EN_HOME);
      await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    } finally {
      await context.close();
    }
  }
});

test('browser detection only applies to the root, never to an explicitly chosen guide or locale', async ({
  browser
}) => {
  const { context, page } = await freshPage(browser, 'ja-JP');
  try {
    await page.goto(EN_GUIDE, { waitUntil: 'networkidle' });
    await expect(page).toHaveURL(EN_GUIDE);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expect(page.locator('.vp-doc h1')).toHaveText('Getting Started');

    const germanHome = BASE + 'de/';
    await page.goto(germanHome, { waitUntil: 'networkidle' });
    await expect(page).toHaveURL(germanHome);
    await expect(page.locator('html')).toHaveAttribute('lang', 'de-DE');
  } finally {
    await context.close();
  }
});

test('the root redirect preserves query and hash', async ({ browser }) => {
  const { context, page } = await freshPage(browser, 'fr-FR');
  try {
    await page.goto(EN_HOME + '?from=test#hero', { waitUntil: 'domcontentloaded' });
    await page.waitForURL((url) => {
      return (
        url.pathname === expectedPath('fr') &&
        url.search === '?from=test' &&
        url.hash === '#hero'
      );
    });
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr-FR');
  } finally {
    await context.close();
  }
});

test('a stored manual choice wins over browser language', async ({ browser }) => {
  const { context, page } = await freshPage(browser, 'ja-JP');
  try {
    await context.addInitScript(() => {
      window.localStorage.setItem('klinegp-locale', 'zh');
    });
    await page.goto(EN_HOME, { waitUntil: 'domcontentloaded' });
    await page.waitForURL((url) => url.pathname === expectedPath('zh'));
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN');
  } finally {
    await context.close();
  }
});

test('choosing English in the menu is remembered, so returning to the root does not bounce back', async ({
  browser
}) => {
  const { context, page } = await freshPage(browser, 'ja-JP');
  try {
    await page.goto(EN_HOME, { waitUntil: 'domcontentloaded' });
    await page.waitForURL((url) => url.pathname === expectedPath('ja'));
    const jaHome = page.url();
    expect(new URL(jaHome).pathname).toBe(expectedPath('ja'));

    const switcher = await openLanguageMenu(page);
    await expect(switcher.locator('summary')).toHaveAccessibleName(
      UI.ja.site.chrome.language + ': 日本語'
    );
    await switcher.locator('a[data-locale="en"]').click();
    await page.waitForURL((url) => url.pathname === EN_HOME);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    expect(await page.evaluate(() => localStorage.getItem('klinegp-locale'))).toBe('en');

    await page.reload({ waitUntil: 'networkidle' });
    await expect(page).toHaveURL(EN_HOME);
    await page.goto(EN_HOME, { waitUntil: 'networkidle' });
    await expect(page).toHaveURL(EN_HOME);

    const again = await openLanguageMenu(page);
    await again.locator('a[data-locale="ja"]').click();
    await page.waitForURL((url) => url.pathname === expectedPath('ja'));
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja-JP');
    expect(await page.evaluate(() => localStorage.getItem('klinegp-locale'))).toBe('ja');
  } finally {
    await context.close();
  }
});
