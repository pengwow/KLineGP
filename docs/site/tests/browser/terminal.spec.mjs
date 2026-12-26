import { test, expect } from '@playwright/test';
import { normalizeBase } from '../../scripts/site-base.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const HOME = BASE;
const PREVIEW = BASE + 'preview-web/';

const DESKTOP = { width: 1440, height: 980 };
const STARTUP_MS = 25_000;
const COMMAND_MS = 10_000;

function isPreviewUrl(url) {
  try {
    return new URL(url).pathname.includes('/preview-web/');
  } catch {
    return url.includes('/preview-web/');
  }
}

function trackPage(page) {
  const pageErrors = [];
  const consoleErrors = [];
  const failedPreview = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') consoleErrors.push(message.text());
  });
  page.on('response', (response) => {
    if (isPreviewUrl(response.url()) && response.status() >= 400) {
      failedPreview.push('HTTP ' + response.status() + ' ' + response.url());
    }
  });
  page.on('requestfailed', (request) => {
    if (isPreviewUrl(request.url())) {
      failedPreview.push('FAILED ' + request.url() + ' ' + (request.failure()?.errorText ?? ''));
    }
  });
  return {
    expectClean() {
      expect(pageErrors, 'uncaught page errors').toEqual([]);
      expect(consoleErrors, 'console errors').toEqual([]);
      expect(failedPreview, 'failed preview requests').toEqual([]);
    }
  };
}

function previewRequests(requests) {
  return requests.filter(isPreviewUrl);
}

// The preview canvas is the only rendered surface (no DOM inside the iframe),
// so verify the right-hand market depth panel by sampling the real frame.
// This catches a regression where the chart follows the theme but the depth
// panel keeps hard-coded dark colors.
async function panelMeanLuma(page, png) {
  return page.evaluate(async (base64) => {
    const image = new Image();
    image.src = 'data:image/png;base64,' + base64;
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    context.drawImage(image, 0, 0);
    const sx = Math.floor(image.width * 0.84);
    const sy = Math.floor(image.height * 0.30);
    const sw = Math.max(1, Math.floor(image.width * 0.12));
    const sh = Math.max(1, Math.floor(image.height * 0.40));
    const pixels = context.getImageData(sx, sy, sw, sh).data;
    let total = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      total += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
    }
    return total / (pixels.length / 4);
  }, png.toString('base64'));
}

async function openEnglishHome(page) {
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  const health = trackPage(page);
  await page.goto(HOME, { waitUntil: 'networkidle' });
  // Hydration applies the media gate and exposes the interactive key row.
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
  return { requests, health };
}

async function readFramePresentation(frame) {
  return frame.evaluate((element) => {
    const style = getComputedStyle(element);
    return {
      inert: element.inert,
      ariaHidden: element.getAttribute('aria-hidden'),
      tabindex: element.getAttribute('tabindex'),
      title: element.getAttribute('title') || element.title,
      visibility: style.visibility,
      pointerEvents: style.pointerEvents
    };
  });
}

async function expectAnchorFullDemo(demo) {
  expect(await demo.evaluate((element) => element.tagName)).toBe('A');
  await expect(demo).toHaveAttribute('target', '_blank');
  await expect(demo).toHaveAttribute('rel', /noopener/);
  await expect(demo).toHaveAttribute('href', PREVIEW);
  const href = await demo.getAttribute('href');
  expect(href.endsWith('/preview-web/')).toBe(true);
  expect(href).not.toContain('?');
  expect(href).not.toContain('embed');
  expect(href).not.toContain('lang');
  expect(href).not.toContain('matrix');
}

// SwiftShader + Playwright's trace screencast slows the real WASM boot; keep
// tracing off for this real-GPU-path spec.
test.use({ viewport: DESKTOP, trace: 'off' });

test.describe('real preview iframe driven by the Deep Tape terminal', () => {

  test('launch, real WASM snapshot, playback, theme, period, speed, reset and power cycle', async ({
    page
  }) => {
    test.setTimeout(240_000);

    const { requests, health } = await openEnglishHome(page);
    const terminal = page.locator('#market-terminal');
    const status = page.locator('#terminal-status');
    const meta = page.locator('#terminal-meta');
    const frame = page.locator('#preview-frame');
    const play = page.locator('#terminal-play');
    const themeButton = page.locator('#terminal-theme');
    const timeButton = page.locator('#terminal-time');
    const speedButton = page.locator('#terminal-speed');
    const resetButton = page.locator('#terminal-reset');
    const power = page.locator('#terminal-power');
    const demo = page.locator('#terminal-full-demo');
    const poster = page.locator('#market-terminal img.mt-poster');
    const posterAlt = (await poster.getAttribute('alt')) || '';
    expect(posterAlt, 'poster alt text').not.toBe('');
    const posterInTree = page.getByRole('img', { name: posterAlt, exact: true });

    // Off: interactive deck, real disabled buttons, poster only and no preview traffic.
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(status).toHaveText('STANDBY');
    await expect(meta).toHaveText('PREVIEW NOT LOADED');
    await expect(timeButton.locator('.mt-key__val')).toHaveText('—');
    await expect(speedButton.locator('.mt-key__val')).toHaveText('—');
    for (const control of [play, themeButton, resetButton, timeButton, speedButton]) {
      await expect(control).toBeDisabled();
    }
    await expect(power).toBeEnabled();
    expect(previewRequests(requests), 'no preview requests before activation').toEqual([]);
    expect(
      requests.filter((url) => /\.wasm(\?|$)/i.test(url)),
      'no WASM requests before activation'
    ).toEqual([]);
    await expectAnchorFullDemo(demo);
    await expect(page.locator('#terminal-keys #terminal-full-demo')).toHaveCount(1);
    // The poster is the meaningful screen content when not live, so it stays exposed.
    await expect(poster).toBeVisible();
    expect(await poster.getAttribute('aria-hidden')).toBeNull();
    await expect(posterInTree).toHaveCount(1);

    const htmlClassBefore = await page.locator('html').getAttribute('class');

    // Hold the WASM response until the loading assertions have run. A warm module
    // cache can otherwise satisfy it mid-assertion and make the loading window flaky.
    // The app, the startup timer and the deferred response are unchanged.
    let releaseWasm;
    const wasmGate = new Promise((resolve) => {
      releaseWasm = resolve;
    });
    await page.route(/\.wasm(\?|$)/, async (route) => {
      await wasmGate;
      await route.continue();
    });

    // Launch: loading is honest, the hidden iframe is present but not interactive.
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(frame).toHaveCount(1);
    await expect(page.locator('#terminal-status')).toHaveText('LOADING');
    await expect(meta).toHaveText('PREVIEW NOT LOADED');
    await expect(page.locator('#terminal-launch')).toBeDisabled();
    await expect(page.locator('#terminal-launch')).toContainText('Starting live preview…');
    await expect(poster).toBeVisible();
    expect(await poster.getAttribute('aria-hidden')).toBeNull();
    await expect(posterInTree).toHaveCount(1);
    expect(await frame.getAttribute('src')).toBe(PREVIEW + '?embed=1&lang=en');
    const loadingPresentation = await readFramePresentation(frame);
    expect(loadingPresentation).toMatchObject({
      inert: true,
      ariaHidden: 'true',
      tabindex: '-1',
      visibility: 'hidden',
      pointerEvents: 'none'
    });
    await expect(frame).not.toBeVisible();
    expect(await page.locator('iframe:visible').count()).toBe(0);
    const loadingBox = await frame.boundingBox();
    expect(loadingBox, 'loading iframe must keep a measurable layout box').not.toBeNull();
    expect(loadingBox.width).toBeGreaterThan(100);
    expect(loadingBox.height).toBeGreaterThan(100);

    releaseWasm();

    // The real WASM app becomes ready and the host completes its paused handshake.
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: STARTUP_MS });
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');
    await expect(frame).toBeVisible();
    // Once live, the poster is decorative and must leave the accessibility tree.
    await expect(poster).toHaveAttribute('aria-hidden', 'true');
    await expect(posterInTree).toHaveCount(0);
    const livePresentation = await readFramePresentation(frame);
    expect(livePresentation.inert).toBe(false);
    expect(livePresentation.ariaHidden).toBeNull();
    expect(livePresentation.tabindex).toBe('0');
    expect(livePresentation.visibility).toBe('visible');
    expect(livePresentation.pointerEvents).toBe('auto');
    expect(livePresentation.title.length).toBeGreaterThan(3);
    expect(livePresentation.title, 'English frame title must not contain Chinese').not.toMatch(
      /[\u4e00-\u9fff]/
    );

    const screenBox = await page.locator('.mt-screen').boundingBox();
    const frameBox = await frame.boundingBox();
    expect(screenBox, 'screen box').not.toBeNull();
    expect(frameBox, 'live frame box').not.toBeNull();
    expect(frameBox.x).toBeGreaterThanOrEqual(screenBox.x - 0.5);
    expect(frameBox.y).toBeGreaterThanOrEqual(screenBox.y - 0.5);
    expect(frameBox.x + frameBox.width).toBeLessThanOrEqual(screenBox.x + screenBox.width + 0.5);
    expect(frameBox.y + frameBox.height).toBeLessThanOrEqual(screenBox.y + screenBox.height + 0.5);
    expect(frameBox.width / frameBox.height).toBeCloseTo(1280 / 596, 1);
    expect(frameBox.width, 'iframe is scaled down at 1440, not rendered at 1280 CSS px').toBeLessThan(
      1280
    );

    // Keyboard focus can enter the live frame.
    await frame.focus();
    expect(await frame.evaluate((element) => document.activeElement === element)).toBe(true);

    // Mouse input inside the scaled frame reaches the chart at the correct logical coordinates.
    const childFrame = page.frames().find((candidate) => candidate !== page.mainFrame());
    expect(childFrame, 'preview iframe frame must exist').toBeTruthy();
    await childFrame.evaluate(() => {
      window.__mtPointerProbe = [];
      const record = (event) => {
        window.__mtPointerProbe.push({
          type: event.type,
          x: event.clientX,
          y: event.clientY,
          target: event.target && event.target.tagName
        });
      };
      window.addEventListener('pointerdown', record, true);
      window.addEventListener('mousedown', record, true);
      document.activeElement?.blur?.();
    });
    const chartX = frameBox.x + frameBox.width * 0.62;
    const chartY = frameBox.y + frameBox.height * 0.42;
    await page.mouse.click(chartX, chartY);
    await page.waitForTimeout(300);
    const pointerProbe = await childFrame.evaluate(() => ({
      events: window.__mtPointerProbe,
      active: document.activeElement?.tagName
    }));
    const inside = pointerProbe.events.find((event) => event.type === 'pointerdown');
    expect(inside, 'the chart must receive a pointerdown inside the scaled iframe').toBeTruthy();
    expect(inside.target).toBe('CANVAS');
    expect(Math.abs(inside.x - 1280 * 0.62)).toBeLessThan(4);
    expect(Math.abs(inside.y - 596 * 0.42)).toBeLessThan(4);
    expect(pointerProbe.active, 'the chart input should hold focus after the click').not.toBe('BODY');

    // Playing frames change.
    const playingA = await frame.screenshot({ type: 'png' });
    await page.waitForTimeout(900);
    const playingB = await frame.screenshot({ type: 'png' });
    expect(Buffer.compare(playingA, playingB), 'playing frames must differ').not.toBe(0);

    // PAUSE: ack drives PAUSED, accessible name and visible caption switch to play.
    await expect(play).toHaveAccessibleName('Pause preview');
    await expect(play.locator('.mt-key__cap')).toHaveText('PAUSE');
    await play.click();
    await expect(status).toHaveText('PAUSED', { timeout: COMMAND_MS });
    await expect(play).toBeEnabled({ timeout: COMMAND_MS });
    await expect(play).toHaveAccessibleName('Play preview');
    await expect(play.locator('.mt-key__cap')).toHaveText('PLAY');

    // Give the last in-flight tick time to land, then paused frames must be stable.
    await page.waitForTimeout(500);
    const pausedA = await frame.screenshot({ type: 'png' });
    await page.waitForTimeout(900);
    const pausedB = await frame.screenshot({ type: 'png' });
    expect(Buffer.compare(pausedA, pausedB), 'paused frames must be identical').toBe(0);

    // Resume.
    await play.click();
    await expect(status).toHaveText('LIVE · PLAYING', { timeout: COMMAND_MS });

    // THEME switches only the preview; the document theme class is untouched.
    const beforeTheme = await frame.screenshot({ type: 'png' });
    const darkPanelLuma = await panelMeanLuma(page, beforeTheme);
    expect(darkPanelLuma, 'market depth panel starts dark').toBeLessThan(80);
    await themeButton.click();
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · LIGHT', { timeout: COMMAND_MS });
    await expect(status).toHaveText('LIVE · PLAYING');
    expect(await page.locator('html').getAttribute('class')).toBe(htmlClassBefore);
    await expect(themeButton).toHaveAttribute('aria-pressed', 'true');
    await expect
      .poll(async () => Buffer.compare(await frame.screenshot({ type: 'png' }), beforeTheme), {
        timeout: 5_000,
        message: 'preview frame must repaint with the light theme'
      })
      .not.toBe(0);
    await expect
      .poll(async () => panelMeanLuma(page, await frame.screenshot({ type: 'png' })), {
        timeout: 5_000,
        message: 'the market depth panel must follow the light preview theme'
      })
      .toBeGreaterThan(150);

    // TIME advances from the authoritative snapshot and keeps playing.
    await timeButton.click();
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · LIGHT', { timeout: COMMAND_MS });
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(timeButton.locator('.mt-key__val')).toHaveText('5m');

    // The restarted tick loop for the new series must keep moving frames.
    await page.waitForTimeout(650);
    const afterPeriodA = await frame.screenshot({ type: 'png' });
    await page.waitForTimeout(900);
    const afterPeriodB = await frame.screenshot({ type: 'png' });
    expect(
      Buffer.compare(afterPeriodA, afterPeriodB),
      'ticks must keep streaming after a period change'
    ).not.toBe(0);

    // SPEED advances without pausing.
    await speedButton.click();
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · LIGHT', { timeout: COMMAND_MS });
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(speedButton.locator('.mt-key__val')).toHaveText('4×');

    // RESET keeps period, speed, theme and the active playback.
    await resetButton.click();
    await expect(status).toHaveText('LIVE · PLAYING', { timeout: COMMAND_MS });
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · LIGHT');

    // Reset also restarts the tick loop for the reloaded data.
    await page.waitForTimeout(300);
    const afterResetA = await frame.screenshot({ type: 'png' });
    await page.waitForTimeout(900);
    const afterResetB = await frame.screenshot({ type: 'png' });
    expect(
      Buffer.compare(afterResetA, afterResetB),
      'ticks must keep streaming after reset'
    ).not.toBe(0);

    // THEME back to dark while playing; document class still unchanged.
    await themeButton.click();
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · DARK', { timeout: COMMAND_MS });
    await expect(status).toHaveText('LIVE · PLAYING');
    expect(await page.locator('html').getAttribute('class')).toBe(htmlClassBefore);
    await expect(themeButton).toHaveAttribute('aria-pressed', 'false');
    await expect
      .poll(async () => panelMeanLuma(page, await frame.screenshot({ type: 'png' })), {
        timeout: 5_000,
        message: 'the market depth panel must return to dark with the preview'
      })
      .toBeLessThan(80);

    // Mark the live iframe so we can prove the next session gets a new element.
    await page.evaluate(() => {
      window.__oldPreviewFrame = document.querySelector('#preview-frame');
    });
    await expectAnchorFullDemo(demo);

    // POWER while live: immediate off, iframe removed, defaults never shown as snapshot.
    await power.click();
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(status).toHaveText('STANDBY');
    await expect(meta).toHaveText('PREVIEW NOT LOADED');
    await expect(timeButton.locator('.mt-key__val')).toHaveText('—');
    await expect(speedButton.locator('.mt-key__val')).toHaveText('—');
    for (const control of [play, themeButton, resetButton, timeButton, speedButton]) {
      await expect(control).toBeDisabled();
    }
    await expect(power).toBeEnabled();
    expect(await page.evaluate(() => window.__oldPreviewFrame.isConnected)).toBe(false);
    await expectAnchorFullDemo(demo);
    await expect(page.locator('#terminal-keys #terminal-full-demo')).toHaveCount(1);
    // POWER off restores the poster as the accessible screen content.
    await expect(poster).toBeVisible();
    expect(await poster.getAttribute('aria-hidden')).toBeNull();
    await expect(posterInTree).toHaveCount(1);

    // POWER from off starts a fresh default session with a brand-new iframe element.
    await power.click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: STARTUP_MS });
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');
    await expect(frame).toHaveCount(1);
    await expect(poster).toHaveAttribute('aria-hidden', 'true');
    await expect(posterInTree).toHaveCount(0);
    expect(
      await page.evaluate(() => {
        const current = document.querySelector('#preview-frame');
        const old = window.__oldPreviewFrame;
        return { oldConnected: old?.isConnected === true, sameElement: old === current, hasCurrent: !!current };
      }),
      'a fresh iframe element must serve the new session'
    ).toEqual({ oldConnected: false, sameElement: false, hasCurrent: true });
    await expectAnchorFullDemo(demo);

    expect(previewRequests(requests).length, 'preview assets were loaded after activation').toBeGreaterThan(
      0
    );
    health.expectClean();
  });

  test('POWER alone starts the preview from standby', async ({ page }) => {
    test.setTimeout(120_000);

    const { requests, health } = await openEnglishHome(page);
    const terminal = page.locator('#market-terminal');

    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    expect(previewRequests(requests)).toEqual([]);
    await expect(page.locator('#terminal-launch')).toBeEnabled();

    await page.locator('#terminal-power').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: STARTUP_MS });
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
    await expect(page.locator('#terminal-meta')).toHaveText('KLINE-DEMO · 1m · 1× · DARK');
    await expect(page.locator('#preview-frame')).toHaveAttribute(
      'src',
      PREVIEW + '?embed=1&lang=en'
    );
    health.expectClean();
  });
});
