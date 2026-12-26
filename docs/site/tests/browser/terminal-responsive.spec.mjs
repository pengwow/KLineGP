import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { normalizeBase } from '../../scripts/site-base.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const HOME = BASE;
const PREVIEW = BASE + 'preview-web/';
const STUB_HTML = readFileSync(
  fileURLToPath(new URL('../fixtures/bridge-stub.html', import.meta.url)),
  'utf8'
);
const DESKTOP = { width: 1440, height: 980 };

test.use({ viewport: DESKTOP });

function isPreviewDocument(url) {
  return url.pathname === PREVIEW;
}

function isPreviewRequest(rawUrl) {
  try {
    return new URL(rawUrl).pathname.includes('/preview-web/');
  } catch {
    return rawUrl.includes('/preview-web/');
  }
}

function stubBody(config = {}) {
  if (!config || Object.keys(config).length === 0) return STUB_HTML;
  return STUB_HTML.replace(
    '<script id="bridge-stub">',
    '<script>window.__stubConfig = ' +
      JSON.stringify(config).replace(/</g, '\\u003c') +
      ';</script>\n    <script id="bridge-stub">'
  );
}

async function installStub(page, config = {}) {
  const predicate = isPreviewDocument;
  const handler = async (route) => {
    if (route.request().resourceType() !== 'document') {
      await route.continue();
      return;
    }
    await route.fulfill({
      status: 200,
      contentType: 'text/html; charset=utf-8',
      body: stubBody(config)
    });
  };
  await page.route(predicate, handler);
  return {
    async unroute() {
      await page.unroute(predicate, handler);
    }
  };
}

async function waitForStub(page) {
  await page.waitForFunction(
    () => Boolean(document.querySelector('#preview-frame')?.contentWindow?.__stub),
    undefined,
    { timeout: 5_000 }
  );
}

async function withPage(browser, options, run) {
  const context = await browser.newContext({ locale: 'en-US', ...options });
  const page = await context.newPage();
  try {
    await run({ page, context });
  } finally {
    await context.close();
  }
}

async function openHome(page) {
  await page.goto(HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
}

async function readGeometry(page) {
  return page.evaluate(() => {
    const box = (selector) => {
      const element = document.querySelector(selector);
      if (!element) return null;
      const rect = element.getBoundingClientRect();
      return {
        x: rect.x,
        y: rect.y,
        right: rect.right,
        bottom: rect.bottom,
        width: rect.width,
        height: rect.height
      };
    };
    return {
      copy: box('.dt-hero__copy'),
      terminal: box('#market-terminal'),
      screen: box('.mt-screen'),
      scrollWidth: document.documentElement.scrollWidth,
      innerWidth: window.innerWidth
    };
  });
}

async function expectNoHorizontalOverflow(page, label) {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth
  }));
  expect(
    metrics.scrollWidth,
    label + ': document scrollWidth must not exceed the viewport'
  ).toBeLessThanOrEqual(metrics.innerWidth);
}

async function expectAnchorFallback(page) {
  const terminal = page.locator('#market-terminal');
  await expect(terminal).toHaveAttribute('data-can-embed', 'false');
  await expect(terminal).toHaveAttribute('data-phase', 'off');
  await expect(page.locator('#terminal-keys')).toHaveCount(0);
  await expect(page.locator('#terminal-telemetry')).toHaveCount(0);
  await expect(page.locator('#terminal-status')).toHaveCount(0);
  await expect(page.locator('#terminal-meta')).toHaveCount(0);
  await expect(page.locator('iframe')).toHaveCount(0);
  await expect(page.locator('#market-terminal img.mt-poster')).toBeVisible();

  const launch = page.locator('#terminal-launch');
  await expect(launch).toBeVisible();
  expect(await launch.evaluate((element) => element.tagName)).toBe('A');
  await expect(launch).toHaveAttribute('href', PREVIEW);
  await expect(launch).toHaveAttribute('target', '_blank');
  await expect(launch).toHaveAttribute('rel', /noopener/);
  await expect(launch).toHaveAccessibleName('Open the full KLineGP Web demo');
  const demo = page.locator('#terminal-full-demo');
  await expect(demo).toHaveAttribute('href', PREVIEW);
  await expect(demo).toHaveAttribute('target', '_blank');
  await expect(demo).toHaveAttribute('rel', /noopener/);
  await expect(terminal).toHaveAttribute('data-phase', 'off');
}

test('layout breakpoints: two columns at 1440/1181 and single column with copy above terminal at 1180/1024/960', async ({
  browser
}) => {
  test.setTimeout(150_000);
  for (const width of [1440, 1181, 1180, 1024, 960]) {
    await withPage(browser, { viewport: { width, height: 1000 } }, async ({ page }) => {
      await openHome(page);
      const terminal = page.locator('#market-terminal');
      await expect(terminal).toHaveAttribute('data-can-embed', 'true');
      await expect(terminal).toHaveAttribute('data-phase', 'off');
      await expect(page.locator('#terminal-keys')).toBeVisible();
      await expect(page.locator('#terminal-keys #terminal-full-demo')).toHaveCount(1);
      const geometry = await readGeometry(page);
      expect(geometry.copy, 'copy box at ' + width).not.toBeNull();
      expect(geometry.terminal, 'terminal box at ' + width).not.toBeNull();
      expect(geometry.terminal.width, width + 'px terminal width cap').toBeLessThanOrEqual(
        850.5
      );
      expect(geometry.terminal.x, width + 'px terminal must start inside the viewport').toBeGreaterThanOrEqual(
        -0.5
      );
      expect(
        geometry.terminal.right,
        width + 'px terminal must end inside the viewport'
      ).toBeLessThanOrEqual(width + 0.5);
      expect(geometry.scrollWidth, width + 'px overflow').toBeLessThanOrEqual(
        geometry.innerWidth
      );
      if (width >= 1181) {
        expect(
          geometry.copy.right,
          width + 'px is two-column: copy must end before the terminal begins'
        ).toBeLessThanOrEqual(geometry.terminal.x + 1);
        expect(geometry.copy.x, width + 'px copy must sit left').toBeLessThan(
          geometry.terminal.x
        );
      } else {
        expect(
          geometry.copy.bottom,
          width + 'px is single-column: copy must sit above the terminal'
        ).toBeLessThanOrEqual(geometry.terminal.y + 1);
      }
    });
  }
});

test('each interactive range can reach live with the stub and the terminal stays at or under about 850px', async ({
  browser
}) => {
  test.setTimeout(90_000);
  for (const width of [1181, 960]) {
    await withPage(browser, { viewport: { width, height: 1000 } }, async ({ page }) => {
      const stub = await installStub(page);
      try {
        await openHome(page);
        const terminal = page.locator('#market-terminal');
        const before = await readGeometry(page);
        expect(
          before.terminal.width,
          width + 'px terminal width before live'
        ).toBeLessThanOrEqual(850.5);
        await page.locator('#terminal-launch').click();
        await expect(terminal).toHaveAttribute('data-phase', 'live', {
          timeout: 5_000
        });
        await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
        await expect(page.locator('#terminal-meta')).toHaveText(
          'KLINE-DEMO · 1m · 1× · DARK'
        );
        const frame = page.locator('#preview-frame');
        await expect(frame).toBeVisible();
        const after = await readGeometry(page);
        expect(
          after.terminal.width,
          width + 'px terminal width while live'
        ).toBeLessThanOrEqual(850.5);
        const frameBox = await frame.boundingBox();
        expect(frameBox, 'live frame box at ' + width).not.toBeNull();
        expect(frameBox.x, 'frame starts inside screen').toBeGreaterThanOrEqual(
          after.screen.x - 0.5
        );
        expect(frameBox.y, 'frame starts inside screen').toBeGreaterThanOrEqual(
          after.screen.y - 0.5
        );
        expect(
          frameBox.x + frameBox.width,
          'frame ends inside screen'
        ).toBeLessThanOrEqual(after.screen.right + 0.5);
        expect(
          frameBox.y + frameBox.height,
          'frame ends inside screen'
        ).toBeLessThanOrEqual(after.screen.bottom + 0.5);
        expect(frameBox.width).toBeLessThan(1280);
        expect(frameBox.width / frameBox.height).toBeCloseTo(1280 / 596, 1);
      } finally {
        await stub.unroute();
      }
    });
  }
});

test('at 959 and 390 the touch terminal loads an on-demand embed, exposes host controls and closes cleanly', async ({
  browser
}) => {
  test.setTimeout(90_000);
  for (const width of [959, 390]) {
    await withPage(browser, { viewport: { width, height: 900 } }, async ({ page }) => {
      const requests = [];
      page.on('request', (request) => requests.push(request.url()));
      const stub = await installStub(page);
      try {
        await page.goto(HOME, { waitUntil: 'networkidle' });
        const terminal = page.locator('#market-terminal');
        await expect(terminal).toHaveAttribute('data-can-embed', 'true');
        await expect(terminal).toHaveAttribute('data-layout', 'touch');
        await expect(terminal).toHaveAttribute('data-phase', 'off');
        await expect(page.locator('iframe')).toHaveCount(0);
        expect(
          requests.filter((url) => isPreviewRequest(url)),
          width + 'px: no preview request at rest'
        ).toEqual([]);
        await expect(page.locator('#market-terminal img.mt-poster')).toBeVisible();

        const launch = page.locator('#terminal-launch');
        await expect(launch).toBeVisible();
        expect(await launch.evaluate((element) => element.tagName)).toBe('BUTTON');
        await expect(launch).toHaveAccessibleName('Launch live preview');
        const demo = page.locator('#terminal-full-demo');
        await expect(demo).toBeVisible();
        await expect(demo).toHaveAttribute('href', PREVIEW);
        await expect(demo).toHaveAttribute('target', '_blank');
        await expect(demo).toHaveAttribute('rel', /noopener/);
        await expect(page.locator('#terminal-keys')).toHaveCount(0);

        await launch.click();
        await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
        await expect(page.locator('#preview-frame')).toHaveCount(1);
        await expect(page.locator('#preview-frame')).toHaveAttribute(
          'src',
          /\/preview-web\/\?embed=1&lang=en$/
        );
        await expect(page.locator('#terminal-keys')).toBeVisible();
        await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
        await expect(page.locator('#terminal-meta')).toHaveText(
          'KLINE-DEMO · 1m · 1× · DARK'
        );
        const frameState = await page.locator('#preview-frame').evaluate((frame) => {
          const screen = frame.closest('.mt-screen');
          const rect = screen.getBoundingClientRect();
          const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
          return {
            pointerEvents: getComputedStyle(frame).pointerEvents,
            tabindex: frame.getAttribute('tabindex'),
            ariaHidden: frame.getAttribute('aria-hidden'),
            inert: frame.inert,
            hitIsFrame: hit === frame
          };
        });
        expect(frameState.pointerEvents, 'touch iframe must not take pointer input').toBe('none');
        expect(frameState.tabindex, 'touch iframe must stay out of the tab order').toBe('-1');
        expect(frameState.ariaHidden, 'touch iframe must be hidden from assistive tech').toBe('true');
        expect(frameState.inert, 'touch iframe must be inert').toBe(true);
        expect(frameState.hitIsFrame, 'screen centre must not hit the iframe').toBe(false);

        await page.locator('#terminal-play').click();
        await expect(page.locator('#terminal-status')).toHaveText('PAUSED');
        await page.locator('#terminal-play').click();
        await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');

        await page.locator('#terminal-power').click();
        await expect(terminal).toHaveAttribute('data-phase', 'off');
        await expect(page.locator('iframe')).toHaveCount(0);
        await expect(page.locator('#terminal-keys')).toHaveCount(0);
        await expect(launch).toBeVisible();
        await expect(page.locator('#terminal-full-demo')).toHaveCount(1);
        await expect(page.locator('#terminal-full-demo')).toBeVisible();
        await expectNoHorizontalOverflow(page, width + 'px touch');
      } finally {
        await stub.unroute();
      }
    });
  }
});

test('with JavaScript disabled at 1440 the server-rendered fallback has no deck or iframe', async ({
  browser
}) => {
  test.setTimeout(60_000);
  const context = await browser.newContext({ locale: 'en-US', viewport: DESKTOP, javaScriptEnabled: false });
  const page = await context.newPage();
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  try {
    await page.goto(HOME, { waitUntil: 'load' });
    await expect(page.locator('.dt-eyebrow')).toBeVisible();
    await expectAnchorFallback(page);
    await expect(page.locator('#terminal-full-demo')).toHaveCount(1);
    expect(requests.filter(isPreviewRequest), 'no preview request at rest without JS').toEqual(
      []
    );
    expect(await page.evaluate(() => 1)).toBe(1);
  } finally {
    await context.close();
  }
});

test('a genuinely coarse pointer at desktop width gets the touch layout and can start and close an embed', async ({
  browser
}) => {
  test.setTimeout(60_000);
  const context = await browser.newContext({ locale: 'en-US', viewport: DESKTOP, hasTouch: true });
  const page = await context.newPage();
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  const stub = await installStub(page);
  try {
    await page.goto(HOME, { waitUntil: 'networkidle' });
    const pointer = await page.evaluate(() => ({
      coarse: matchMedia('(pointer: coarse)').matches,
      fine: matchMedia('(pointer: fine)').matches
    }));
    expect(pointer.coarse, 'the test context must genuinely report a coarse primary pointer').toBe(
      true
    );
    expect(pointer.fine, 'a coarse primary pointer is not also fine').toBe(false);

    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(terminal).toHaveAttribute('data-layout', 'touch');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    const launch = page.locator('#terminal-launch');
    expect(await launch.evaluate((element) => element.tagName)).toBe('BUTTON');
    await expect(page.locator('iframe')).toHaveCount(0);
    expect(
      requests.filter((url) => isPreviewRequest(url)),
      'coarse pointer: no preview request at rest'
    ).toEqual([]);

    await launch.click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(page.locator('#preview-frame')).toHaveCount(1);
    expect(
      await page.locator('#preview-frame').evaluate((frame) => getComputedStyle(frame).pointerEvents),
      'coarse pointer iframe must not take pointer input'
    ).toBe('none');
    await expect(page.locator('#terminal-keys')).toBeVisible();
    await page.locator('#terminal-power').click();
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(launch).toBeVisible();
  } finally {
    await stub.unroute();
    await context.close();
  }
});

test('resizing a live desktop terminal across 960px switches layouts without shutting down or losing state', async ({
  page
}) => {
  test.setTimeout(40_000);
  const stub = await installStub(page);
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
    await page.locator('#terminal-theme').click();
    await expect(page.locator('#terminal-meta')).toContainText('LIGHT');
    await expect(page.locator('#terminal-theme')).toBeEnabled();
    const statusBefore = await page.locator('#terminal-status').textContent();
    const metaBefore = await page.locator('#terminal-meta').textContent();
    expect(
      await page.evaluate(() => {
        window.__resizeFrame = document.querySelector('#preview-frame');
        return Boolean(window.__resizeFrame);
      })
    ).toBe(true);
    await page.locator('#terminal-theme').focus();

    await page.setViewportSize({ width: 959, height: 980 });
    await expect(terminal).toHaveAttribute('data-layout', 'touch');
    await expect(terminal).toHaveAttribute('data-phase', 'live');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(page.locator('#terminal-status')).toHaveText(statusBefore);
    await expect(page.locator('#terminal-meta')).toHaveText(metaBefore);
    expect(
      await page.evaluate(
        () => window.__resizeFrame.isConnected === true && window.__resizeFrame === document.querySelector('#preview-frame')
      ),
      'the live iframe must survive the switch to touch'
    ).toBe(true);
    expect(
      await page.locator('#preview-frame').evaluate((frame) => getComputedStyle(frame).pointerEvents),
      'touch iframe must not take pointer input'
    ).toBe('none');
    await expect(page.locator('#terminal-keys')).toBeVisible();
    await expect.poll(() => page.evaluate(() => document.activeElement?.id ?? null)).toBe(
      'terminal-play'
    );

    await page.setViewportSize(DESKTOP);
    await expect(terminal).toHaveAttribute('data-layout', 'desktop');
    await expect(terminal).toHaveAttribute('data-phase', 'live');
    await expect(page.locator('#terminal-keys')).toBeVisible();
    expect(
      await page.evaluate(
        () => window.__resizeFrame.isConnected === true && window.__resizeFrame === document.querySelector('#preview-frame')
      ),
      'the live iframe must survive the switch back to desktop'
    ).toBe(true);
    await expect(page.locator('#terminal-status')).toHaveText(statusBefore);
    await expect(page.locator('#terminal-meta')).toHaveText(metaBefore);
    expect(
      await page.locator('#preview-frame').evaluate((frame) => getComputedStyle(frame).pointerEvents),
      'desktop live iframe must stay interactive'
    ).toBe('auto');
    await expect.poll(() => page.evaluate(() => document.activeElement?.id ?? null)).toBe(
      'terminal-play'
    );
  } finally {
    await stub.unroute();
  }
});

test('no horizontal overflow at 1440, 1180, 1024, 960, 959 and 390 in both document themes', async ({
  page
}) => {
  test.setTimeout(90_000);
  await page.goto(HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('html')).toHaveClass(/\bdark\b/);
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });

  const widths = [1440, 1180, 1024, 960, 959, 390];
  for (const width of widths) {
    await page.setViewportSize({ width, height: 980 });
    await page.waitForTimeout(80);
    await expectNoHorizontalOverflow(page, 'dark ' + width + 'px');
  }

  await page.setViewportSize(DESKTOP);
  await expect(page.locator('.VPNavBarAppearance button')).toBeVisible();
  await page.locator('.VPNavBarAppearance button').click();
  await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
  await expect
    .poll(() => page.evaluate(() => getComputedStyle(document.body).backgroundColor))
    .toBe('rgb(237, 243, 243)');

  for (const width of widths) {
    await page.setViewportSize({ width, height: 980 });
    await page.waitForTimeout(80);
    await expectNoHorizontalOverflow(page, 'light ' + width + 'px');
  }
});

test('prefers-reduced-motion removes the LED/launch pulses and transitions while loading text and colors remain', async ({
  browser
}) => {
  test.setTimeout(60_000);
  const stubConfig = { readyDelay: 1_200 };

  // Control run: prove the loading pulses exist without the reduced-motion
  // preference, so the assertions below are not vacuous.
  const normalContext = await browser.newContext({ locale: 'en-US', viewport: DESKTOP });
  const normalPage = await normalContext.newPage();
  const normalStub = await installStub(normalPage, stubConfig);
  try {
    await normalPage.goto(HOME, { waitUntil: 'networkidle' });
    await expect(normalPage.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
    await normalPage.locator('#terminal-launch').click();
    await expect(normalPage.locator('#market-terminal')).toHaveAttribute('data-phase', 'loading');
    await waitForStub(normalPage);
    const normal = await normalPage.evaluate(() => {
      const led = document.querySelector('.mt-readout .mt-led');
      const icon = document.querySelector('.mt-launch__icon--loading');
      const key = document.querySelector('.mt-key');
      return {
        reduced: matchMedia('(prefers-reduced-motion: reduce)').matches,
        ledAnimation: getComputedStyle(led).animationName,
        iconAnimation: getComputedStyle(icon).animationName,
        keyTransition: getComputedStyle(key).transitionDuration
      };
    });
    expect(normal.reduced).toBe(false);
    expect(normal.ledAnimation).toBe('mt-breathe');
    expect(normal.iconAnimation).toBe('mt-breathe');
    expect(normal.keyTransition).not.toBe('0s');
  } finally {
    await normalStub.unroute();
    await normalContext.close();
  }

  const context = await browser.newContext({ locale: 'en-US', viewport: DESKTOP, reducedMotion: 'reduce' });
  const page = await context.newPage();
  const stub = await installStub(page, stubConfig);
  try {
    await page.goto(HOME, { waitUntil: 'networkidle' });
    await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
    expect(
      await page.evaluate(() => matchMedia('(prefers-reduced-motion: reduce)').matches),
      'the reduced-motion media query must be active'
    ).toBe(true);
    await page.locator('#terminal-launch').click();
    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await waitForStub(page);
    const reduced = await page.evaluate(() => {
      const led = document.querySelector('.mt-readout .mt-led');
      const icon = document.querySelector('.mt-launch__icon--loading');
      const key = document.querySelector('.mt-key');
      const status = document.querySelector('.mt-status');
      const ledStyle = getComputedStyle(led);
      const iconStyle = getComputedStyle(icon);
      const keyStyle = getComputedStyle(key);
      const statusStyle = getComputedStyle(status);
      return {
        ledAnimation: ledStyle.animationName,
        iconAnimation: iconStyle.animationName,
        keyTransition: keyStyle.transitionDuration,
        statusText: status.textContent.trim(),
        statusColor: statusStyle.color,
        ledColor: ledStyle.backgroundColor
      };
    });
    expect(reduced.ledAnimation, 'loading LED pulse').toBe('none');
    expect(reduced.iconAnimation, 'loading launch icon pulse').toBe('none');
    expect(reduced.keyTransition, 'nonessential keycap transition').toBe('0s');
    expect(reduced.statusText, 'loading state text must remain').toBe('LOADING');
    expect(reduced.statusColor, 'loading state color must remain').toBe(
      'rgb(255, 200, 102)'
    );
    expect(reduced.ledColor, 'loading LED color must remain').toBe('rgb(255, 200, 102)');
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
  } finally {
    await stub.unroute();
    await context.close();
  }
});
