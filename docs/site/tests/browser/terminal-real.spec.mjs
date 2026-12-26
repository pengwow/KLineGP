import { test, expect } from '@playwright/test';
import { normalizeBase } from '../../scripts/site-base.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const HOME = BASE;
const ZH_HOME = BASE + 'zh/';
const PREVIEW = BASE + 'preview-web/';
const DESKTOP = { width: 1440, height: 980 };
const STARTUP_MS = 25_000;

// Real WebGPU/WASM boot through SwiftShader is measured at ~24.9s with Playwright's
// trace screencast active. The real Task 8 specs therefore keep a file-scoped trace
// override and keep the default screenshot-on-failure setting; stub-only specs keep
// default tracing.
test.use({ viewport: DESKTOP, trace: 'off' });

function isWasmRequest(url) {
  return /\.wasm(\?|$)/i.test(url.href || url);
}

function isPreviewRequest(rawUrl) {
  try {
    return new URL(rawUrl).pathname.includes('/preview-web/');
  } catch {
    return rawUrl.includes('/preview-web/');
  }
}

async function openHome(page) {
  await page.goto(HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
}

async function expectUnavailable(page) {
  const terminal = page.locator('#market-terminal');
  await expect(terminal).toHaveAttribute('data-phase', 'unavailable');
  await expect(page.locator('#preview-frame')).toHaveCount(0);
  await expect(page.locator('iframe')).toHaveCount(0);
  await expect(page.locator('#market-terminal img.mt-poster')).toBeVisible();
  await expect(page.locator('#terminal-status')).toHaveText('UNAVAILABLE');
  const error = page.locator('#terminal-error');
  await expect(error).toBeVisible();
  await expect(error).toHaveAttribute('role', 'status');
  await expect(error).toHaveText('Preview unavailable');
  await expect(page.locator('#terminal-retry')).toBeVisible();
  await expect(page.locator('#terminal-retry')).toBeEnabled();
  await expect(page.locator('#terminal-retry')).toHaveText('Retry');
  await expect(page.locator('#terminal-power')).toBeEnabled();
  for (const id of ['play', 'theme', 'reset', 'time', 'speed']) {
    await expect(page.locator('#terminal-' + id)).toBeDisabled();
  }
  await expect(page.locator('#terminal-launch')).toHaveCount(0);
  for (const demo of [page.locator('#terminal-full-demo'), page.locator('.mt-error__demo')]) {
    await expect(demo).toBeVisible();
    await expect(demo).toHaveAttribute('href', PREVIEW);
    await expect(demo).toHaveAttribute('target', '_blank');
    await expect(demo).toHaveAttribute('rel', /noopener/);
  }
}

const ENGLISH_FUNCTION_LABELS = [
  'Launch live preview',
  'Starting live preview…',
  'Open the full KLineGP Web demo',
  'STANDBY',
  'LOADING',
  'LIVE · PLAYING',
  'PAUSED',
  'UNAVAILABLE',
  'PREVIEW NOT LOADED',
  'DARK',
  'LIGHT',
  'POWER',
  'PAUSE',
  'THEME',
  'RESET',
  'SPEED',
  'FULL DEMO',
  'Preview unavailable',
  'Open full demo',
  'Retry'
];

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

async function expectNoEnglishFunctionLabels(page) {
  const text = await terminalTextAndAccessibleText(page);
  for (const label of ENGLISH_FUNCTION_LABELS) {
    expect(text, 'Chinese terminal must not expose the English function label: ' + label).not.toContain(label);
  }
}

test('aborted WASM never becomes live; the preview error report fails fast and Retry boots the real preview', async ({
  page
}) => {
  test.setTimeout(180_000);

  const pageErrors = [];
  const wasmAttempts = [];
  const successfulWasm = [];
  let afterRetry = false;
  page.on('pageerror', (error) => pageErrors.push(error.message));
  page.on('response', (response) => {
    if (afterRetry && isWasmRequest(response.url()) && response.status() < 400) {
      successfulWasm.push(response.url());
    }
  });

  const wasmHandler = async (route) => {
    wasmAttempts.push(route.request().url());
    await route.abort('failed');
  };
  await page.route(isWasmRequest, wasmHandler);
  let wasmStillAborted = true;

  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');

    const launchAt = Date.now();
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect
      .poll(() => wasmAttempts.length, { message: 'the real preview must request its WASM', timeout: 5_000 })
      .toBeGreaterThan(0);

    await expect(terminal).toHaveAttribute('data-phase', 'unavailable', { timeout: 5_000 });
    const startupElapsed = Date.now() - launchAt;
    expect(startupElapsed, 'must fail from the iframe error report, not the timeout').toBeLessThan(
      5_000
    );
    await expect(terminal).toHaveAttribute('data-error-code', 'network');
    await expect(page.locator('.mt-error__hint')).toHaveText(
      'The preview resources failed to load. Check your connection and retry.'
    );
    await expectUnavailable(page);

    // No automatic retry: the error layer waits for the user.
    await page.waitForTimeout(500);
    await expect(terminal).toHaveAttribute('data-phase', 'unavailable');
    await expect(page.locator('iframe')).toHaveCount(0);

    // Remove the abort and retry the very same real preview document path.
    await page.unroute(isWasmRequest, wasmHandler);
    wasmStillAborted = false;
    afterRetry = true;
    const retryAt = Date.now();
    await page.locator('#terminal-retry').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(page.locator('#preview-frame')).toHaveCount(1);
    await expect(page.locator('#preview-frame')).toHaveAttribute(
      'src',
      PREVIEW + '?embed=1&lang=en'
    );

    await expect(terminal).toHaveAttribute('data-phase', 'live', {
      timeout: 40_000
    });
    const retryElapsed = Date.now() - retryAt;
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING', {
      timeout: 5_000
    });
    await expect(page.locator('#terminal-meta')).toHaveText(
      'KLINE-DEMO · 1m · 1× · DARK'
    );
    await expect(page.locator('#terminal-error')).toHaveCount(0);
    await expect
      .poll(() => successfulWasm.length, {
        message: 'a real WASM response must succeed after Retry',
        timeout: 10_000
      })
      .toBeGreaterThan(0);

    const childFrame = page.frames().find((frame) => frame !== page.mainFrame());
    expect(childFrame, 'the real preview frame must exist after Retry').toBeTruthy();
    await expect(childFrame.locator('canvas').first()).toBeVisible({ timeout: 10_000 });

    // The aborted request itself may log a fetch failure inside the preview;
    // no other uncaught page error is acceptable.
    expect(pageErrors.length, 'uncaught page errors: ' + pageErrors.join(' | ')).toBeLessThanOrEqual(
      wasmAttempts.length
    );
    test.info().annotations.push({
      type: 'timing',
      description:
        'real WASM abort -> unavailable ' +
        startupElapsed +
        'ms; Retry -> live ' +
        retryElapsed +
        'ms; wasm attempts ' +
        wasmAttempts.length
    });
  } finally {
    if (wasmStillAborted) await page.unroute(isWasmRequest, wasmHandler).catch(() => {});
  }
});

test('one second of live ticks never rewrites host DOM or telemetry; the document theme never changes the preview snapshot', async ({
  page
}) => {
  test.setTimeout(150_000);
  const pageErrors = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));
  await page.goto(HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
  const terminal = page.locator('#market-terminal');
  const status = page.locator('#terminal-status');
  const meta = page.locator('#terminal-meta');
  const telemetry = page.locator('#terminal-telemetry');
  const theme = page.locator('#terminal-theme');

  await page.locator('#terminal-launch').click();
  await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: STARTUP_MS });
  await expect(status).toHaveText('LIVE · PLAYING', { timeout: 5_000 });
  await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');

  const telemetryBefore = await telemetry.textContent();
  expect(telemetryBefore).toBe('LIVE · PLAYING — KLINE-DEMO · 1m · 1× · DARK');
  const liveRegions = await page
    .locator('#market-terminal [aria-live]')
    .evaluateAll((nodes) => nodes.map((node) => node.id));
  expect(liveRegions).toEqual(['terminal-telemetry']);

  // Observe the complete host terminal subtree for one real second of ticks.
  await page.evaluate(() => {
    window.__task8TerminalMutations = [];
    window.__task8Observer = new MutationObserver((records) => {
      for (const record of records) {
        const target = record.target;
        window.__task8TerminalMutations.push({
          type: record.type,
          target:
            target instanceof Element
              ? target.id || String(target.className || target.tagName)
              : target.nodeName,
          attributeName: record.attributeName || null
        });
      }
    });
    window.__task8Observer.observe(document.querySelector('#market-terminal'), {
      subtree: true,
      childList: true,
      characterData: true,
      attributes: true
    });
  });
  await page.waitForTimeout(1_100);
  const during = await page.evaluate(() => ({
    mutations: window.__task8TerminalMutations,
    telemetry: document.querySelector('#terminal-telemetry').textContent,
    status: document.querySelector('#terminal-status').textContent,
    meta: document.querySelector('#terminal-meta').textContent
  }));
  expect(during.mutations, 'the host terminal DOM must not be rewritten per tick').toEqual(
    []
  );
  expect(during.telemetry, 'telemetry text must stay stable until state changes').toBe(
    telemetryBefore
  );
  expect(during.status).toBe('LIVE · PLAYING');
  expect(during.meta).toBe('KLINE-DEMO · 1m · 1× · DARK');

  // A real state change must update the telemetry text.
  await page.locator('#terminal-play').click();
  await expect(status).toHaveText('PAUSED', { timeout: 5_000 });
  await expect(telemetry).toContainText('PAUSED');
  await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');

  // Pause settles the preview; the document theme toggle must not reload or
  // change the preview document or its authoritative snapshot.
  await page.waitForTimeout(500);
  await page.evaluate(() => {
    window.__task8FrameBeforeTheme = document.querySelector('#preview-frame');
  });
  const before = await page.evaluate(() => ({
    hasDark: document.documentElement.classList.contains('dark'),
    bodyBg: getComputedStyle(document.body).backgroundColor,
    screenBg: getComputedStyle(document.querySelector('.mt-screen')).backgroundColor,
    chassisBg: getComputedStyle(document.querySelector('.mt-chassis')).backgroundImage
  }));
  expect(before.hasDark).toBe(true);
  expect(before.screenBg, 'terminal screen stays obsidian before the docs theme change').toBe(
    'rgb(5, 9, 13)'
  );

  await page.locator('.VPNavBarAppearance button').click();
  await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
  await expect
    .poll(() => page.evaluate(() => getComputedStyle(document.body).backgroundColor))
    .toBe('rgb(237, 243, 243)');
  await page.waitForTimeout(300);
  const after = await page.evaluate(() => ({
    hasDark: document.documentElement.classList.contains('dark'),
    bodyBg: getComputedStyle(document.body).backgroundColor,
    screenBg: getComputedStyle(document.querySelector('.mt-screen')).backgroundColor,
    chassisBg: getComputedStyle(document.querySelector('.mt-chassis')).backgroundImage
  }));
  expect(after.hasDark).toBe(false);
  expect(after.bodyBg).toBe('rgb(237, 243, 243)');
  expect(after.screenBg, 'terminal screen stays black in the light docs theme').toBe(
    'rgb(5, 9, 13)'
  );
  expect(after.screenBg).toBe(before.screenBg);
  expect(after.chassisBg, 'terminal chassis keeps its local --mt-* palette').toBe(
    before.chassisBg
  );
  await expect(status).toHaveText('PAUSED');
  await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');
  await expect(theme).toHaveAttribute('aria-pressed', 'false');
  await expect(telemetry).toHaveText('PAUSED — KLINE-DEMO · 1m · 1× · DARK');

  const frameAfterTheme = await page.evaluate(() => {
    const frame = document.querySelector('#preview-frame');
    return {
      sameElement: frame === window.__task8FrameBeforeTheme,
      sameWindow: frame.contentWindow === window.__task8FrameBeforeTheme.contentWindow,
      src: frame.getAttribute('src'),
      lang: frame.contentDocument?.documentElement.lang ?? null,
      embed: frame.contentDocument?.documentElement.getAttribute('data-klinegp-embed') ?? null
    };
  });
  expect(frameAfterTheme).toEqual({
    sameElement: true,
    sameWindow: true,
    src: PREVIEW + '?embed=1&lang=en',
    lang: 'en-US',
    embed: 'en'
  });

  expect(pageErrors, 'uncaught page errors during real playback').toEqual([]);
});

test('zh home starts the real preview, shows 加载中 -> 实时 · 播放中, and the iframe html lang is zh-CN with a rendered canvas', async ({
  page
}) => {
  test.setTimeout(150_000);
  const pageErrors = [];
  const requests = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));
  page.on('request', (request) => requests.push(request.url()));

  await page.goto(ZH_HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
  const terminal = page.locator('#market-terminal');
  const status = page.locator('#terminal-status');
  const meta = page.locator('#terminal-meta');
  await expect(terminal).toHaveAttribute('data-can-embed', 'true');
  await expect(terminal).toHaveAttribute('data-phase', 'off');
  await expect(status).toHaveText('待机');
  await expect(meta).toHaveText('尚未加载预览');
  expect(
    requests.filter((url) => isPreviewRequest(url)),
    'no preview request at rest on the real Chinese home'
  ).toEqual([]);

  await page.locator('#terminal-launch').click();
  await expect(terminal).toHaveAttribute('data-phase', 'loading');
  await expect(status).toHaveText('加载中');
  await expect(meta).toHaveText('尚未加载预览');
  const frame = page.locator('#preview-frame');
  await expect(frame).toHaveAttribute('src', PREVIEW + '?embed=1&lang=zh');

  await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: STARTUP_MS });
  await expect(status).toHaveText('实时 · 播放中', { timeout: 5_000 });
  await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · 深色');
  await expect(frame).toBeVisible();
  await expectNoEnglishFunctionLabels(page);

  // Real WASM was fetched, not a stub.
  expect(
    requests.filter((url) => /\.wasm(\?|$)/i.test(url)).length,
    'the real preview must fetch its WASM'
  ).toBeGreaterThan(0);
  const childFrame = page.frames().find((candidate) => candidate !== page.mainFrame());
  expect(childFrame, 'the real zh preview iframe must exist').toBeTruthy();
  expect(await childFrame.evaluate(() => document.documentElement.lang)).toBe('zh-CN');
  expect(
    await childFrame.evaluate(() =>
      document.documentElement.getAttribute('data-klinegp-embed')
    )
  ).toBe('zh');
  expect(await childFrame.evaluate(() => document.title)).toContain('KLineGP 预览');
  const canvas = childFrame.locator('canvas').first();
  await expect(canvas).toBeVisible({ timeout: 10_000 });
  const canvasBox = await canvas.boundingBox();
  expect(canvasBox, 'the real zh preview must render a canvas').not.toBeNull();
  expect(canvasBox.width).toBeGreaterThan(100);
  expect(canvasBox.height).toBeGreaterThan(100);

  await page.locator('#terminal-power').click();
  await expect(terminal).toHaveAttribute('data-phase', 'off');
  await expect(page.locator('iframe')).toHaveCount(0);
  await expect(status).toHaveText('待机');
  expect(pageErrors, 'uncaught page errors in the real zh preview').toEqual([]);
});
