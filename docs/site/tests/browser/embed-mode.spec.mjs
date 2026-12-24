import { test, expect } from '@playwright/test';

const PREVIEW_URL = 'preview-web/';
const EMBED_VIEWPORT = { width: 1280, height: 596 };
const FULL_VIEWPORT = { width: 1280, height: 720 };
const STARTUP_TIMEOUT = 90_000;

function recordPreviewFailures(page) {
  const pageErrors = [];
  const failedAssets = [];

  page.on('pageerror', (error) => {
    pageErrors.push(error.message);
  });
  page.on('response', (response) => {
    let pathname;
    try {
      pathname = new URL(response.url()).pathname;
    } catch {
      return;
    }
    if (!pathname.includes('/preview-web/')) return;
    if (response.status() >= 400) {
      failedAssets.push('HTTP ' + response.status() + ' ' + pathname);
    }
  });
  page.on('requestfailed', (request) => {
    let pathname;
    try {
      pathname = new URL(request.url()).pathname;
    } catch {
      return;
    }
    if (!pathname.includes('/preview-web/')) return;
    const reason = request.failure()?.errorText ?? 'unknown';
    failedAssets.push('FAILED ' + pathname + ' (' + reason + ')');
  });

  return { pageErrors, failedAssets };
}

async function openPreview(page, search, viewport) {
  await page.setViewportSize(viewport);
  const failures = recordPreviewFailures(page);
  const response = await page.goto(PREVIEW_URL + search, { waitUntil: 'domcontentloaded' });
  expect(response, 'navigation must return a response for ' + search).not.toBeNull();
  expect(response.ok(), 'navigation must succeed for ' + search).toBe(true);
  return failures;
}

async function waitForBootedApp(page) {
  await expect(page.locator('#boot')).toHaveCount(0, { timeout: STARTUP_TIMEOUT });
  const canvas = page.locator('canvas').first();
  await expect(canvas).toBeVisible({ timeout: STARTUP_TIMEOUT });
  return canvas;
}

async function expectCanvasBox(canvas, viewport) {
  const box = await canvas.boundingBox();
  expect(box, 'canvas must have a layout box').not.toBeNull();
  expect(box.width).toBeCloseTo(viewport.width, 0);
  expect(box.height).toBeCloseTo(viewport.height, 0);
}

function expectClean(failures) {
  expect(failures.pageErrors, 'uncaught page errors').toEqual([]);
  expect(failures.failedAssets, 'failed preview assets').toEqual([]);
}

test.describe('preview-web embed mode', () => {
  test('embed=1&lang=en boots the chart layout at exactly 1280x596', async ({ page }) => {
    test.setTimeout(STARTUP_TIMEOUT + 30_000);
    const failures = await openPreview(page, '?embed=1&lang=en&backend=webgl', EMBED_VIEWPORT);

    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed', 'en');
    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed-view', 'chart');

    const canvas = await waitForBootedApp(page);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expect(page).toHaveTitle('KLineGP Preview — GPUI Web');
    await expectCanvasBox(canvas, EMBED_VIEWPORT);
    expectClean(failures);
  });

  test('embed=1&lang=zh selects Chinese and the zh-CN locale', async ({ page }) => {
    test.setTimeout(STARTUP_TIMEOUT + 30_000);
    const failures = await openPreview(page, '?embed=1&lang=zh&backend=webgl', EMBED_VIEWPORT);

    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed', 'zh');
    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed-view', 'chart');

    const canvas = await waitForBootedApp(page);
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN');
    await expect(page).toHaveTitle('KLineGP 预览 — GPUI Web');
    await expectCanvasBox(canvas, EMBED_VIEWPORT);
    expectClean(failures);
  });

  test('embed=1 with an unknown or missing lang falls back to en', async ({ page }) => {
    test.setTimeout(2 * STARTUP_TIMEOUT + 30_000);

    const unknown = await openPreview(
      page,
      '?embed=1&lang=fr&backend=webgl',
      EMBED_VIEWPORT
    );
    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed', 'en');
    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed-view', 'chart');
    const unknownCanvas = await waitForBootedApp(page);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expectCanvasBox(unknownCanvas, EMBED_VIEWPORT);
    expectClean(unknown);

    const missing = await openPreview(page, '?embed=1&backend=webgl', EMBED_VIEWPORT);
    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed', 'en');
    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed-view', 'chart');
    const missingCanvas = await waitForBootedApp(page);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expectCanvasBox(missingCanvas, EMBED_VIEWPORT);
    expectClean(missing);
  });

  test('embed=1 ignores matrix=1 and keeps the chart layout', async ({ page }) => {
    test.setTimeout(STARTUP_TIMEOUT + 30_000);
    const failures = await openPreview(
      page,
      '?embed=1&matrix=1&lang=en&backend=webgl',
      EMBED_VIEWPORT
    );

    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed', 'en');
    await expect(page.locator('html')).toHaveAttribute('data-klinegp-embed-view', 'chart');

    const canvas = await waitForBootedApp(page);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expectCanvasBox(canvas, EMBED_VIEWPORT);
    expectClean(failures);
  });

  test('the normal preview route still boots without embed attributes', async ({ page }) => {
    test.setTimeout(2 * STARTUP_TIMEOUT + 30_000);
    const failures = await openPreview(page, '?backend=webgl', FULL_VIEWPORT);

    await waitForBootedApp(page);
    expect(await page.locator('html').getAttribute('data-klinegp-embed')).toBeNull();
    expect(await page.locator('html').getAttribute('data-klinegp-embed-view')).toBeNull();
    await expectCanvasBox(page.locator('canvas').first(), FULL_VIEWPORT);
    await expect(page.locator('html')).toHaveAttribute('lang', /^en(-US)?$/);

    await page.goto(PREVIEW_URL + '?embed=0&backend=webgl', { waitUntil: 'domcontentloaded' });
    await waitForBootedApp(page);
    expect(await page.locator('html').getAttribute('data-klinegp-embed')).toBeNull();
    expect(await page.locator('html').getAttribute('data-klinegp-embed-view')).toBeNull();
    await expectCanvasBox(page.locator('canvas').first(), FULL_VIEWPORT);
    expectClean(failures);
  });
});
