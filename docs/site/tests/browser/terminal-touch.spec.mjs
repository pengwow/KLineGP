import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { normalizeBase } from '../../scripts/site-base.mjs';
import { UI } from '../../.vitepress/theme/i18n/index.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const HOME = BASE;
const ZH_HOME = BASE + 'zh/';
const PREVIEW = BASE + 'preview-web/';
const STUB_HTML = readFileSync(
  fileURLToPath(new URL('../fixtures/bridge-stub.html', import.meta.url)),
  'utf8'
);
const MOBILE = { width: 390, height: 844 };
const TOUCH = { viewport: MOBILE, isMobile: true, hasTouch: true, deviceScaleFactor: 2 };

// SwiftShader real-WASM boot slows down under trace screencast; keep tracing
// off for this spec, which includes the real touch smoke.
test.use({ viewport: MOBILE, trace: 'off' });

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

async function withTouch(browser, options, run) {
  const context = await browser.newContext({ locale: 'en-US', ...TOUCH, ...options });
  const page = await context.newPage();
  try {
    await run({ page, context });
  } finally {
    await context.close();
  }
}

async function lastReceived(page) {
  return page.evaluate(() => {
    const frame = document.querySelector('#preview-frame');
    const stub = frame?.contentWindow?.__stub;
    if (!stub) return null;
    const received = stub.getReceived();
    return received[received.length - 1] ?? null;
  });
}

async function expectLastCommand(page, type, payload) {
  await expect.poll(async () => (await lastReceived(page))?.type ?? null).toBe(type);
  const last = await lastReceived(page);
  expect(last.payload, type + ' payload').toEqual(payload);
}

async function boxHeight(locator, label) {
  const box = await locator.boundingBox();
  expect(box, label + ' box').not.toBeNull();
  return box.height;
}

async function terminalTextAndAccessibleText(page) {
  return page.locator('#market-terminal').evaluate((element) => {
    const values = [element.textContent || ''];
    for (const node of element.querySelectorAll('[aria-label], [title], [alt]')) {
      for (const attribute of ['aria-label', 'title', 'alt']) {
        const value = node.getAttribute(attribute);
        if (value) values.push(value);
      }
    }
    return values.join('\n');
  });
}

test('touch live controls drive the embedded preview through acknowledged host commands', async ({
  browser
}) => {
  test.setTimeout(60_000);
  await withTouch(browser, {}, async ({ page }) => {
    const requests = [];
    page.on('request', (request) => requests.push(request.url()));
    const stub = await installStub(page, { ackDelay: 500 });
    try {
      await page.goto(HOME, { waitUntil: 'networkidle' });
      const terminal = page.locator('#market-terminal');
      await expect(terminal).toHaveAttribute('data-layout', 'touch');
      await expect(terminal).toHaveAttribute('data-phase', 'off');
      await expect(page.locator('iframe')).toHaveCount(0);
      expect(
        requests.filter((url) => isPreviewRequest(url)),
        'no preview request before launch'
      ).toEqual([]);
      await page.locator('#terminal-launch').click();
      await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
      await waitForStub(page);

      const frame = page.locator('#preview-frame');
      await expect(frame).toHaveCount(1);
      await expect(frame).toHaveAttribute('src', /\?embed=1&lang=en$/);
      const frameState = await frame.evaluate((element) => {
        const screen = element.closest('.mt-screen');
        const rect = screen.getBoundingClientRect();
        const hit = document.elementFromPoint(
          rect.left + rect.width / 2,
          rect.top + rect.height / 2
        );
        return {
          pointerEvents: getComputedStyle(element).pointerEvents,
          tabindex: element.getAttribute('tabindex'),
          ariaHidden: element.getAttribute('aria-hidden'),
          inert: element.inert,
          hasInert: element.hasAttribute('inert'),
          hitIsFrame: hit === element
        };
      });
      expect(frameState.pointerEvents, 'touch iframe must not take pointer input').toBe('none');
      expect(frameState.tabindex, 'touch iframe must stay out of the tab order').toBe('-1');
      expect(frameState.ariaHidden, 'touch iframe must be hidden from assistive tech').toBe('true');
      expect(frameState.inert, 'touch iframe must be inert').toBe(true);
      expect(frameState.hasInert, 'touch iframe must carry the inert attribute').toBe(true);
      expect(frameState.hitIsFrame, 'screen centre must not hit the iframe').toBe(false);

      const keys = page.locator('#terminal-keys');
      await expect(keys).toBeVisible();
      await expect(keys).toHaveClass(/\bmt-touch-controls\b/);
      for (const id of ['terminal-play', 'terminal-theme', 'terminal-time', 'terminal-speed', 'terminal-reset']) {
        const height = await boxHeight(page.locator('#' + id), id);
        expect(height, id + ' touch target height').toBeGreaterThanOrEqual(48);
      }
      const close = page.locator('#terminal-power');
      await expect(close).toBeVisible();
      await expect(close).toHaveText('Close');
      expect(await boxHeight(close, 'touch close'), 'close height').toBeGreaterThanOrEqual(44);
      const full = page.locator('#terminal-keys #terminal-full-demo');
      await expect(full).toBeVisible();
      expect(await boxHeight(full, 'live full demo'), 'live full demo height').toBeGreaterThanOrEqual(48);
      await expect(full).toHaveAttribute('href', PREVIEW);
      await expect(full).toHaveAttribute('target', '_blank');
      await expect(full).toHaveAttribute('rel', /noopener/);

      await expect(page.locator('#terminal-play')).toHaveAccessibleName('Pause preview');
      await expect(page.locator('#terminal-theme')).toHaveAccessibleName('Switch preview to light theme');
      await expect(page.locator('#terminal-time')).toHaveAccessibleName('Time period 1m, next 5m');
      await expect(page.locator('#terminal-speed')).toHaveAccessibleName('Playback speed 1×, next 4×');
      await expect(page.locator('#terminal-reset')).toHaveAccessibleName('Reset preview data');
      await expect(close).toHaveAccessibleName('Turn off the preview');

      await page.locator('#terminal-theme').click();
      await expect(page.locator('#terminal-play')).toBeDisabled();
      await expect(page.locator('#terminal-time')).toBeDisabled();
      await expect(page.locator('#terminal-meta')).toContainText('LIGHT');
      await expect(page.locator('#terminal-play')).toBeEnabled();
      await expect(page.locator('#terminal-theme')).toBeEnabled();
      await expect(page.locator('#terminal-theme')).toHaveAttribute('aria-pressed', 'true');
      await expect(page.locator('#terminal-theme')).toHaveAccessibleName('Switch preview to dark theme');
      await expectLastCommand(page, 'setTheme', { theme: 'light' });

      await page.locator('#terminal-play').click();
      await expect(page.locator('#terminal-status')).toHaveText('PAUSED');
      await expect(page.locator('#terminal-play')).toHaveAccessibleName('Play preview');
      await expectLastCommand(page, 'setPlaying', { playing: false });
      await page.locator('#terminal-play').click();
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      await expect(page.locator('#terminal-play')).toHaveAccessibleName('Pause preview');

      await page.locator('#terminal-time').click();
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      await expect(page.locator('#terminal-meta')).toHaveText('KLINE-DEMO · 5m · 1× · LIGHT');
      await expectLastCommand(page, 'setPeriod', { period: '5m' });

      await page.locator('#terminal-speed').click();
      await expect(page.locator('#terminal-meta')).toHaveText('KLINE-DEMO · 5m · 4× · LIGHT');
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      await expectLastCommand(page, 'setSpeed', { speed: '4x' });

      await page.locator('#terminal-reset').click();
      await expect(page.locator('#terminal-reset')).toBeDisabled();
      await expect(page.locator('#terminal-reset')).toBeEnabled();
      await expect(page.locator('#terminal-meta')).toHaveText('KLINE-DEMO · 5m · 4× · LIGHT');
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      await expectLastCommand(page, 'reset', {});

      const play = page.locator('#terminal-play');
      await play.focus();
      await expect(play).toBeFocused();
      await page.keyboard.press('Enter');
      await expect(page.locator('#terminal-status')).toHaveText('PAUSED');
      await expectLastCommand(page, 'setPlaying', { playing: false });
      await play.focus();
      await page.keyboard.press('Enter');
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      await expectLastCommand(page, 'setPlaying', { playing: true });

      await page.locator('#terminal-speed').focus();
      await page.keyboard.press('Tab');
      await expect.poll(() => page.evaluate(() => document.activeElement?.id ?? null)).toBe(
        'terminal-reset'
      );
      await page.keyboard.press('Tab');
      await expect.poll(() => page.evaluate(() => document.activeElement?.id ?? null)).toBe(
        'terminal-full-demo'
      );
      await expect(page.locator('#terminal-full-demo')).toBeFocused();

      await page.locator('#terminal-power').click();
      await expect(terminal).toHaveAttribute('data-phase', 'off');
      await expect(page.locator('iframe')).toHaveCount(0);
      await expect(page.locator('#terminal-keys')).toHaveCount(0);
      await expect(page.locator('#terminal-full-demo')).toHaveCount(1);
      await expect(page.locator('#terminal-full-demo')).toBeVisible();
    } finally {
      await stub.unroute();
    }
  });
});

test('touch loading is cancelable and a late ready cannot revive it', async ({ browser }) => {
  test.setTimeout(60_000);
  await withTouch(browser, { reducedMotion: 'reduce' }, async ({ page }) => {
    const stub = await installStub(page, { readyDelay: 1_200 });
    try {
      await page.goto(HOME, { waitUntil: 'networkidle' });
      const terminal = page.locator('#market-terminal');
      await page.locator('#terminal-launch').click();
      await expect(terminal).toHaveAttribute('data-phase', 'loading');
      const card = page.locator('.mt-touch-gate-card');
      await expect(card).toBeVisible();
      await expect(card).toContainText('Starting live preview…');
      await expect(card).toContainText('The first load starts WASM; please wait.');
      const cancel = page.locator('#terminal-cancel');
      await expect(cancel).toBeVisible();
      expect(await boxHeight(cancel, 'cancel loading'), 'cancel height').toBeGreaterThanOrEqual(44);
      expect(
        await page.locator('.mt-touch-spinner').evaluate((element) => getComputedStyle(element).animationName),
        'spinner must not animate under reduced motion'
      ).toBe('none');
      await expect(page.locator('#terminal-launch')).toHaveCount(0);
      await expect(page.locator('#terminal-keys')).toHaveCount(0);
      const frame = page.locator('#preview-frame');
      await expect(frame).toHaveCount(1);
      expect(
        await frame.evaluate((element) => ({
          inert: element.inert,
          ariaHidden: element.getAttribute('aria-hidden'),
          tabindex: element.getAttribute('tabindex'),
          visibility: getComputedStyle(element).visibility
        })),
        'loading iframe stays hidden and inert'
      ).toEqual({ inert: true, ariaHidden: 'true', tabindex: '-1', visibility: 'hidden' });

      await cancel.click();
      await expect(terminal).toHaveAttribute('data-phase', 'off');
      await expect(page.locator('iframe')).toHaveCount(0);
      await page.waitForTimeout(1_500);
      await expect(terminal).toHaveAttribute('data-phase', 'off');
      await expect(page.locator('#terminal-status')).toHaveCount(0);
      await expect(page.locator('iframe')).toHaveCount(0);

      await page.locator('#terminal-launch').click();
      await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
      await expect(page.locator('#preview-frame')).toHaveCount(1);
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      await page.locator('#terminal-power').click();
      await expect(terminal).toHaveAttribute('data-phase', 'off');
    } finally {
      await stub.unroute();
    }
  });
});

test('touch command timeout shows large fallback actions and Retry starts a fresh iframe', async ({
  browser
}) => {
  test.setTimeout(60_000);
  await withTouch(browser, {}, async ({ page }) => {
    const stub = await installStub(page, {
      readyState: { playing: true },
      ignoreAcks: true
    });
    try {
      await page.goto(HOME, { waitUntil: 'networkidle' });
      const terminal = page.locator('#market-terminal');
      await page.locator('#terminal-launch').click();
      await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      expect(
        await page.evaluate(() => {
          window.__oldTouchFrame = document.querySelector('#preview-frame');
          return Boolean(window.__oldTouchFrame);
        })
      ).toBe(true);

      await page.locator('#terminal-reset').click();
      await expect(page.locator('#terminal-play')).toBeDisabled();
      await expect(page.locator('#terminal-reset')).toBeDisabled();
      await expect(terminal).toHaveAttribute('data-phase', 'unavailable', { timeout: 5_000 });
      await expect(page.locator('#preview-frame')).toHaveCount(0);
      await expect(page.locator('#terminal-error')).toHaveText('Preview unavailable');
      const retry = page.locator('#terminal-retry');
      await expect(retry).toBeVisible();
      expect(await boxHeight(retry, 'retry'), 'retry height').toBeGreaterThanOrEqual(44);
      const demo = page.locator('.mt-error__action--demo');
      await expect(demo).toBeVisible();
      expect(await boxHeight(demo, 'error full demo'), 'error demo height').toBeGreaterThanOrEqual(44);
      await expect(demo).toHaveAttribute('href', PREVIEW);
      await expect(demo).toHaveAttribute('target', '_blank');
      await expect(demo).toHaveAttribute('rel', /noopener/);
      await expect(demo).toHaveCount(1);
      await expect(page.locator('#terminal-keys')).toHaveCount(0);
      await expect(page.locator('#terminal-full-demo')).toHaveCount(0);

      await retry.click();
      await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
      await expect(page.locator('#preview-frame')).toHaveCount(1);
      expect(
        await page.evaluate(() => {
          const frame = document.querySelector('#preview-frame');
          return Boolean(frame) && frame !== window.__oldTouchFrame;
        }),
        'Retry must create a fresh iframe'
      ).toBe(true);
      await page.locator('#terminal-power').click();
      await expect(terminal).toHaveAttribute('data-phase', 'off');
      await expect(page.locator('iframe')).toHaveCount(0);
    } finally {
      await stub.unroute();
    }
  });
});

test('Chinese touch terminal localizes launch, controls, live readout and failure actions', async ({
  browser
}) => {
  test.setTimeout(60_000);
  await withTouch(browser, {}, async ({ page }) => {
    const stub = await installStub(page, {
      readyState: { playing: true },
      ignoreAcks: true
    });
    try {
      await page.goto(ZH_HOME, { waitUntil: 'networkidle' });
      const terminal = page.locator('#market-terminal');
      await expect(terminal).toHaveAttribute('data-layout', 'touch');
      const launch = page.locator('#terminal-launch');
      await expect(launch).toHaveAccessibleName('启动预览');
      await expect(launch.locator('.mt-launch__label')).toHaveText('启动预览');
      await launch.click();
      await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
      await expect(page.locator('#terminal-status')).toHaveText('实时 · 播放中');
      await expect(page.locator('#terminal-meta')).toHaveText('KLINE-DEMO · 1m · 1× · 深色');
      await expect(page.locator('#terminal-play')).toHaveAccessibleName('暂停预览');
      await expect(page.locator('#terminal-theme')).toHaveAccessibleName('将预览切换到浅色主题');
      await expect(page.locator('#terminal-time')).toHaveAccessibleName('周期 1m，下一档 5m');
      await expect(page.locator('#terminal-speed')).toHaveAccessibleName('播放速度 1×，下一档 4×');
      await expect(page.locator('#terminal-reset')).toHaveAccessibleName('重置预览数据');
      const full = page.locator('#terminal-full-demo');
      await expect(full).toContainText('完整 Demo 中直接操作图表');
      await expect(full).toHaveAccessibleName('在新标签页打开完整 Demo 直接操作图表');
      const power = page.locator('#terminal-power');
      await expect(power).toHaveAccessibleName('关闭实时预览');
      await expect(power).toHaveText('关闭');
      await expect(page.locator('#preview-frame')).toHaveAttribute('src', /\?embed=1&lang=zh$/);

      await page.locator('#terminal-reset').click();
      await expect(terminal).toHaveAttribute('data-phase', 'unavailable', { timeout: 5_000 });
      await expect(page.locator('#terminal-error')).toHaveText('预览不可用');
      const retry = page.locator('#terminal-retry');
      await expect(retry).toHaveText('重试');
      const demo = page.locator('.mt-error__action--demo');
      await expect(demo).toHaveText('打开完整 Demo');
      for (const [name, action] of [['retry', retry], ['demo', demo]]) {
        expect(await boxHeight(action, name), name + ' height').toBeGreaterThanOrEqual(44);
      }
      const text = await terminalTextAndAccessibleText(page);
      for (const leftover of ['Launch live preview', 'Preview unavailable', 'Retry']) {
        expect(text, 'Chinese terminal must not expose: ' + leftover).not.toContain(leftover);
      }
    } finally {
      await stub.unroute();
    }
  });
});

test('Japanese touch terminal translates host controls and falls back to the English embedded preview', async ({
  browser
}) => {
  test.setTimeout(60_000);
  await withTouch(browser, { locale: 'ja-JP' }, async ({ page }) => {
    const copy = UI.ja.terminal;
    const stub = await installStub(page, {
      readyState: { playing: true },
      ignoreAcks: true
    });
    try {
      await page.goto(BASE + 'ja/', { waitUntil: 'networkidle' });
      const terminal = page.locator('#market-terminal');
      await expect(terminal).toHaveAttribute('data-layout', 'touch');
      const launch = page.locator('#terminal-launch');
      await expect(launch).toHaveAccessibleName(copy.launchTouch);
      await expect(launch.locator('.mt-launch__label')).toHaveText(copy.launchTouch);
      await launch.click();
      await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
      await expect(page.locator('#terminal-status')).toHaveText(copy.livePlaying);
      await expect(page.locator('#terminal-play')).toHaveAccessibleName(copy.pauseAria);
      await expect(page.locator('#terminal-theme')).toHaveAccessibleName(copy.themeAriaToLight);
      await expect(page.locator('#terminal-time')).toHaveAccessibleName(
        copy.timeAriaLive('1m', '5m')
      );
      await expect(page.locator('#terminal-speed')).toHaveAccessibleName(
        copy.speedAriaLive('1×', '4×')
      );
      await expect(page.locator('#terminal-reset')).toHaveAccessibleName(copy.resetAria);
      await expect(page.locator('#terminal-full-demo')).toHaveAccessibleName(
        copy.fullDemoTouchAria
      );
      const power = page.locator('#terminal-power');
      await expect(power).toHaveAccessibleName(copy.powerAriaLive);
      await expect(power).toHaveText(copy.touchClose);
      await expect(page.locator('#preview-frame')).toHaveAttribute(
        'src',
        PREVIEW + '?embed=1&lang=en'
      );
    } finally {
      await stub.unroute();
    }
  });
});

test('real embedded preview loads in a 390x844 touch context and responds to host pause', async ({
  browser
}) => {
  test.setTimeout(60_000);
  await withTouch(browser, {}, async ({ page }) => {
    const pageErrors = [];
    const consoleErrors = [];
    const failedPreview = [];
    const requests = [];
    page.on('pageerror', (error) => pageErrors.push(error.message));
    page.on('console', (message) => {
      if (message.type() === 'error') consoleErrors.push(message.text());
    });
    page.on('request', (request) => requests.push(request.url()));
    page.on('requestfailed', (request) => {
      if (isPreviewRequest(request.url())) failedPreview.push(request.url());
    });

    await page.goto(HOME, { waitUntil: 'networkidle', timeout: 30_000 });
    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-layout', 'touch');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    expect(
      requests.filter((url) => isPreviewRequest(url) || /\.wasm(\?|$)/i.test(url)),
      'no preview or WASM request before launch'
    ).toEqual([]);

    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 30_000 });
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
    const frame = page.locator('#preview-frame');
    await expect(frame).toBeVisible();
    await expect(page.locator('#terminal-keys')).toBeVisible();
    expect(
      await frame.evaluate((element) => ({
        pointerEvents: getComputedStyle(element).pointerEvents,
        inert: element.inert
      })),
      'real touch iframe must stay inert and non-interactive'
    ).toEqual({ pointerEvents: 'none', inert: true });
    const childFrame = page.frames().find((candidate) => candidate !== page.mainFrame());
    expect(childFrame, 'the real preview iframe must exist').toBeTruthy();
    const lang = await childFrame.evaluate(() => document.documentElement.lang);
    expect(lang.startsWith('en'), 'preview html lang must start with en, got ' + lang).toBe(true);
    const canvas = childFrame.locator('canvas').first();
    await expect(canvas).toBeVisible({ timeout: 10_000 });
    const canvasBox = await canvas.boundingBox();
    expect(canvasBox, 'the real touch preview must render a canvas').not.toBeNull();
    expect(canvasBox.width).toBeGreaterThan(100);
    expect(canvasBox.height).toBeGreaterThan(100);

    await page.locator('#terminal-play').click();
    await expect(page.locator('#terminal-status')).toHaveText('PAUSED', { timeout: 5_000 });
    await page.locator('#terminal-play').click();
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING', { timeout: 5_000 });
    await page.locator('#terminal-power').click();
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);

    expect(pageErrors, 'uncaught page errors during real touch playback').toEqual([]);
    expect(consoleErrors, 'console errors during real touch playback').toEqual([]);
    expect(failedPreview, 'failed preview requests').toEqual([]);
  });
});

test('a healthy touch preview slower than the old 20s deadline still becomes live', async ({
  browser
}) => {
  test.setTimeout(45_000);
  await withTouch(browser, {}, async ({ page }) => {
    const stub = await installStub(page, { readyDelay: 21_500 });
    try {
      await page.goto(HOME, { waitUntil: 'networkidle' });
      const terminal = page.locator('#market-terminal');
      const launchAt = Date.now();
      await page.locator('#terminal-launch').click();
      await expect(terminal).toHaveAttribute('data-phase', 'loading');
      await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 30_000 });
      const elapsed = Date.now() - launchAt;
      expect(
        elapsed,
        'the old 20s host deadline would have failed this healthy preview'
      ).toBeGreaterThanOrEqual(21_000);
      expect(elapsed).toBeLessThan(30_000);
      expect(await terminal.getAttribute('data-error-code')).toBeNull();
      await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
      test.info().annotations.push({
        type: 'timing',
        description: 'slow ready kept alive -> live ' + elapsed + 'ms'
      });
    } finally {
      await stub.unroute();
    }
  });
});
