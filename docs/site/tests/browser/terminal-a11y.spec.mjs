import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { normalizeBase } from '../../scripts/site-base.mjs';
import { openLanguageMenu } from './languageSwitch.mjs';

const BASE = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const HOME = BASE;
const ZH_HOME = BASE + 'zh/';
const PREVIEW = BASE + 'preview-web/';
const STUB_HTML = readFileSync(
  fileURLToPath(new URL('../fixtures/bridge-stub.html', import.meta.url)),
  'utf8'
);
const DESKTOP = { width: 1440, height: 980 };
const STARTUP_MS = 25_000;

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

async function installStub(page, initialConfig = {}) {
  const state = { config: initialConfig };
  const predicate = isPreviewDocument;
  const handler = async (route) => {
    if (route.request().resourceType() !== 'document') {
      await route.continue();
      return;
    }
    await route.fulfill({
      status: 200,
      contentType: 'text/html; charset=utf-8',
      body: stubBody(state.config)
    });
  };
  await page.route(predicate, handler);
  return {
    state,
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

async function getReceived(page) {
  return page.evaluate(
    () => document.querySelector('#preview-frame').contentWindow.__stub.getReceived()
  );
}

async function stubCall(page, method, argument) {
  return page.evaluate(
    ({ method, argument }) => {
      const stub = document.querySelector('#preview-frame').contentWindow.__stub;
      return stub[method](argument);
    },
    { method, argument }
  );
}

async function openHome(page) {
  await page.goto(HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
}

async function openZhHome(page) {
  await page.goto(ZH_HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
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

async function expectNoChineseInEnglishTerminal(page) {
  const text = await terminalTextAndAccessibleText(page);
  expect(text, 'English terminal must not expose Chinese function labels').not.toMatch(
    /[\u4e00-\u9fff]/
  );
}

async function expectNoEnglishFunctionLabels(page) {
  const text = await terminalTextAndAccessibleText(page);
  for (const label of ENGLISH_FUNCTION_LABELS) {
    expect(
      text,
      'Chinese terminal must not expose the English function label: ' + label
    ).not.toContain(label);
  }
}

async function readFocusRing(page, selector) {
  return page.locator(selector).evaluate((element) => {
    element.focus();
    const style = getComputedStyle(element);
    const rect = element.getBoundingClientRect();
    const width = Number.parseFloat(style.outlineWidth) || 0;
    const offset = Number.parseFloat(style.outlineOffset) || 0;
    const pad = width + offset;
    const box = {
      left: rect.left - pad,
      top: rect.top - pad,
      right: rect.right + pad,
      bottom: rect.bottom + pad
    };
    const clippedBy = [];
    for (
      let ancestor = element.parentElement;
      ancestor && ancestor !== document.documentElement;
      ancestor = ancestor.parentElement
    ) {
      const ancestorStyle = getComputedStyle(ancestor);
      const clipsX = ancestorStyle.overflowX !== 'visible';
      const clipsY = ancestorStyle.overflowY !== 'visible';
      if (!clipsX && !clipsY) continue;
      const ancestorRect = ancestor.getBoundingClientRect();
      const outsideX =
        clipsX &&
        (box.left < ancestorRect.left - 0.5 || box.right > ancestorRect.right + 0.5);
      const outsideY =
        clipsY && (box.top < ancestorRect.top - 0.5 || box.bottom > ancestorRect.bottom + 0.5);
      if (outsideX || outsideY) {
        clippedBy.push(String(ancestor.className || ancestor.tagName));
      }
    }
    return {
      active: document.activeElement === element,
      focusVisible: element.matches(':focus-visible'),
      outlineStyle: style.outlineStyle,
      outlineWidth: style.outlineWidth,
      outlineColor: style.outlineColor,
      outlineOffset: style.outlineOffset,
      clippedBy,
      fullyInViewport:
        box.left >= -0.5 &&
        box.top >= -0.5 &&
        box.right <= window.innerWidth + 0.5 &&
        box.bottom <= window.innerHeight + 0.5
    };
  });
}

async function expectFocusRing(page, selector) {
  // Establish keyboard modality first: a native button focused while the last
  // user interaction is a pointer click is not required to match :focus-visible.
  await page.keyboard.press('Tab');
  const ring = await readFocusRing(page, selector);
  expect(ring.active, selector + ' must receive focus').toBe(true);
  expect(ring.focusVisible, selector + ' must match :focus-visible').toBe(true);
  expect(ring.outlineStyle, selector + ' outline style').toBe('solid');
  expect(ring.outlineWidth, selector + ' outline width').toBe('2px');
  expect(ring.outlineColor, selector + ' outline must be terminal mint').toBe(
    'rgb(120, 244, 210)'
  );
  expect(ring.outlineOffset, selector + ' outline offset').toBe('3px');
  expect(ring.clippedBy, selector + ' outline must not be clipped').toEqual([]);
  expect(ring.fullyInViewport, selector + ' outline must stay in the viewport').toBe(true);
}

async function expectNativeDisabled(locator, label) {
  const state = await locator.evaluate((element) => ({
    disabled: element.disabled,
    hasDisabledAttribute: element.hasAttribute('disabled'),
    ariaDisabled: element.getAttribute('aria-disabled')
  }));
  expect(state.disabled, label + ' must be natively disabled').toBe(true);
  expect(state.hasDisabledAttribute, label + ' must carry the disabled attribute').toBe(true);
  expect(state.ariaDisabled, label + ' disabled state must not be aria-only').toBeNull();
}

async function expectNativeEnabled(locator, label) {
  const state = await locator.evaluate((element) => ({
    disabled: element.disabled,
    hasDisabledAttribute: element.hasAttribute('disabled'),
    ariaDisabled: element.getAttribute('aria-disabled')
  }));
  expect(state.disabled, label + ' must be enabled').toBe(false);
  expect(state.hasDisabledAttribute, label + ' must not carry disabled').toBe(false);
  expect(state.ariaDisabled, label + ' must not advertise aria-disabled').toBeNull();
}

test('keyboard-only flow: Enter/Space starts and cancels, then drives play, theme, period, speed, reset, power and the full Demo link', async ({
  page,
  context
}) => {
  test.setTimeout(70_000);
  const stub = await installStub(page, { readyDelay: 650, ackDelay: 25 });
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    const launch = page.locator('#terminal-launch');
    const power = page.locator('#terminal-power');
    const play = page.locator('#terminal-play');
    const theme = page.locator('#terminal-theme');
    const reset = page.locator('#terminal-reset');
    const time = page.locator('#terminal-time');
    const speed = page.locator('#terminal-speed');
    const fullDemo = page.locator('#terminal-full-demo');
    const status = page.locator('#terminal-status');
    const meta = page.locator('#terminal-meta');
    const liveIds = ['play', 'theme', 'reset', 'time', 'speed'];

    // OFF: native buttons, genuine disabled attributes, English labels only.
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    for (const id of liveIds) {
      await expectNativeDisabled(page.locator('#terminal-' + id), 'off ' + id);
    }
    await expect(power).toHaveAccessibleName('Start the live preview');
    await expect(launch).toHaveAccessibleName('Launch live preview');
    await expect(fullDemo).toHaveAccessibleName('Open the full KLineGP Web demo in a new tab');
    await expectNoChineseInEnglishTerminal(page);

    // Start via Enter on the native launch button.
    await launch.focus();
    await page.keyboard.press('Enter');
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(status).toHaveText('LOADING');
    await expect(launch).toBeDisabled();
    expect(
      await launch.evaluate((element) => element.disabled && element.hasAttribute('disabled')),
      'loading launch button must use the native disabled attribute'
    ).toBe(true);
    await expect(launch).toHaveAccessibleName('Starting live preview…');
    await expect(power).toHaveAccessibleName('Cancel preview startup');
    for (const id of liveIds) {
      await expectNativeDisabled(page.locator('#terminal-' + id), 'loading ' + id);
    }
    await expect(power).toBeEnabled();
    await expect(fullDemo).toBeEnabled();
    await expect(power.locator('.mt-key__cap')).toHaveText('POWER');

    // Cancel via Space on the native POWER button while loading.
    await power.focus();
    await page.keyboard.press('Space');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(status).toHaveText('STANDBY');
    await expect(power).toHaveAccessibleName('Start the live preview');
    await expect(launch).toBeVisible();
    await expect(launch).toHaveAccessibleName('Launch live preview');

    // Start again via Space on POWER.
    await page.keyboard.press('Space');
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(power).toHaveAccessibleName('Cancel preview startup');
    // The host allows 20s for startup; the hidden stub iframe's timer can be
    // throttled past 5s, so allow a longer wait while still requiring live.
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 10_000 });
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');
    await expect(power).toHaveAccessibleName('Turn off the preview');
    await expect(play).toHaveAccessibleName('Pause preview');
    await expect(theme).toHaveAccessibleName('Switch preview to light theme');
    await expect(reset).toHaveAccessibleName('Reset preview data');
    await expect(time).toHaveAccessibleName('Time period 1m, next 5m');
    await expect(speed).toHaveAccessibleName('Playback speed 1×, next 4×');
    await expect(fullDemo).toBeEnabled();
    for (const id of liveIds) {
      await expectNativeEnabled(page.locator('#terminal-' + id), 'live ' + id);
    }
    await expect(page.locator('#terminal-play .mt-key__cap')).toHaveText('PAUSE');
    await expect(page.locator('#terminal-theme .mt-key__cap')).toHaveText('THEME');
    await expect(page.locator('#terminal-reset .mt-key__cap')).toHaveText('RESET');
    await expect(page.locator('#terminal-time .mt-key__cap')).toHaveText('TIME');
    await expect(page.locator('#terminal-speed .mt-key__cap')).toHaveText('SPEED');
    await expectNoChineseInEnglishTerminal(page);

    const svgs = await page.locator('#market-terminal svg').evaluateAll((nodes) =>
      nodes.map((node) => ({
        hidden: node.getAttribute('aria-hidden'),
        tag: node.tagName
      }))
    );
    expect(svgs.length, 'terminal must contain decorative inline SVGs').toBeGreaterThan(0);
    for (const svg of svgs) {
      expect(svg.hidden, 'every decorative terminal SVG must be aria-hidden').toBe('true');
    }

    // Pause with Space, resume with Enter.
    await play.focus();
    await page.keyboard.press('Space');
    await expect(status).toHaveText('PAUSED');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');
    await expect(play).toHaveAccessibleName('Play preview');
    await expect(page.locator('#terminal-play .mt-key__cap')).toHaveText('PLAY');
    await expect(play).toBeEnabled();
    // Pending commands disable the native button, which can drop focus; a
    // keyboard user re-focuses (TAB) before the next activation.
    await play.focus();
    await page.keyboard.press('Enter');
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(play).toHaveAccessibleName('Pause preview');

    // Theme with Enter.
    await theme.focus();
    await page.keyboard.press('Enter');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · LIGHT');
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(theme).toHaveAttribute('aria-pressed', 'true');
    await expect(theme).toHaveAccessibleName('Switch preview to dark theme');

    // Period with Space (setPeriod pauses).
    await time.focus();
    await page.keyboard.press('Space');
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · LIGHT');
    await expect(status).toHaveText('PAUSED');
    await expect(time).toHaveAccessibleName('Time period 5m, next 15m');
    await expect(page.locator('#terminal-time .mt-key__val')).toHaveText('5m');

    // Speed with Enter (setSpeed preserves paused/playing).
    await speed.focus();
    await page.keyboard.press('Enter');
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · LIGHT');
    await expect(status).toHaveText('PAUSED');
    await expect(speed).toHaveAccessibleName('Playback speed 4×, next 16×');
    await expect(page.locator('#terminal-speed .mt-key__val')).toHaveText('4×');

    // Resume with Enter, then reset with Space.
    await play.focus();
    await page.keyboard.press('Enter');
    await expect(status).toHaveText('LIVE · PLAYING');
    await reset.focus();
    await page.keyboard.press('Space');
    await expect(status).toHaveText('PAUSED');
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · LIGHT');

    // Power off with Enter.
    await power.focus();
    await page.keyboard.press('Enter');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(status).toHaveText('STANDBY');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(power).toHaveAccessibleName('Start the live preview');
    await expect(time).toHaveAccessibleName('Time period');
    await expect(speed).toHaveAccessibleName('Playback speed');

    // Open the full Demo through the link with Enter.
    await fullDemo.focus();
    const popupPromise = context.waitForEvent('page');
    await page.keyboard.press('Enter');
    const popup = await popupPromise;
    await popup.waitForURL((url) => url.pathname === PREVIEW, {
      timeout: 10_000,
      waitUntil: 'commit'
    });
    const popupUrl = new URL(popup.url());
    expect(popupUrl.pathname, 'the link must open the full Demo').toBe(PREVIEW);
    expect(popupUrl.search).toBe('');
    await expect(page.locator('iframe')).toHaveCount(0);
    await popup.close();
  } finally {
    await stub.unroute();
  }
});

test('focus-visible rings are 2px mint with a 3px offset and are not clipped by the terminal', async ({
  page
}) => {
  test.setTimeout(60_000);
  const stub = await installStub(page);
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');

    // OFF controls.
    for (const selector of ['#terminal-launch', '#terminal-power', '#terminal-full-demo']) {
      await expectFocusRing(page, selector);
    }

    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    for (const selector of [
      '#terminal-power',
      '#terminal-play',
      '#terminal-theme',
      '#terminal-reset',
      '#terminal-time',
      '#terminal-speed',
      '#terminal-full-demo'
    ]) {
      await expectFocusRing(page, selector);
    }

    // The hardware ring stays mint in the light document theme.
    await page.locator('.VPNavBarAppearance button').click();
    await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
    await expectFocusRing(page, '#terminal-play');

    // Error layer actions: retry + Open full demo.
    await waitForStub(page);
    await stubCall(page, 'setIgnoreAcks', true);
    await page.locator('#terminal-time').click();
    await expect(terminal).toHaveAttribute('data-phase', 'unavailable', {
      timeout: 4_000
    });
    await expectFocusRing(page, '#terminal-retry');
    await expectFocusRing(page, '.mt-error__demo');
  } finally {
    await stub.unroute();
  }
});

test('loading iframe is inert/untabbable; live iframe is focusable; aria-live lives only on telemetry and the error status', async ({
  page
}) => {
  test.setTimeout(40_000);
  const stub = await installStub(page, { readyDelay: 4_000 });
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await waitForStub(page);

    const frame = page.locator('#preview-frame');
    const loadingFrame = await frame.evaluate((element) => ({
      tabindex: element.getAttribute('tabindex'),
      ariaHidden: element.getAttribute('aria-hidden'),
      inert: element.inert,
      hasInert: element.hasAttribute('inert')
    }));
    expect(loadingFrame).toEqual({
      tabindex: '-1',
      ariaHidden: 'true',
      inert: true,
      hasInert: true
    });
    await frame.focus();
    expect(
      await page.evaluate(() => document.activeElement?.id || ''),
      'an inert loading iframe must not accept focus'
    ).not.toBe('preview-frame');

    const loadingLive = await page
      .locator('#market-terminal [aria-live]')
      .evaluateAll((nodes) =>
        nodes.map((node) => ({
          id: node.id,
          live: node.getAttribute('aria-live'),
          text: (node.textContent || '').trim()
        }))
      );
    expect(loadingLive).toEqual([
      {
        id: 'terminal-telemetry',
        live: 'polite',
        text: 'LOADING — PREVIEW NOT LOADED'
      }
    ]);
    await expect(page.locator('#terminal-status')).not.toHaveAttribute('aria-live');
    await expect(page.locator('#terminal-meta')).not.toHaveAttribute('aria-live');

    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 9_000 });
    const liveFrame = await frame.evaluate((element) => ({
      tabindex: element.getAttribute('tabindex'),
      ariaHidden: element.getAttribute('aria-hidden'),
      inert: element.inert,
      hasInert: element.hasAttribute('inert')
    }));
    expect(liveFrame).toEqual({
      tabindex: '0',
      ariaHidden: null,
      inert: false,
      hasInert: false
    });
    await frame.focus();
    expect(
      await page.evaluate(() => document.activeElement?.id || ''),
      'the live preview frame must be focusable'
    ).toBe('preview-frame');

    const liveLive = await page
      .locator('#market-terminal [aria-live]')
      .evaluateAll((nodes) =>
        nodes.map((node) => ({
          id: node.id,
          live: node.getAttribute('aria-live'),
          text: (node.textContent || '').trim()
        }))
      );
    expect(liveLive.map((item) => item.id)).toEqual(['terminal-telemetry']);
    expect(liveLive[0]).toEqual({
      id: 'terminal-telemetry',
      live: 'polite',
      text: 'LIVE · PLAYING — KLINE-DEMO · 1m · 1× · DARK'
    });

    // Fail through the pending command timeout to expose the error layer.
    await waitForStub(page);
    await stubCall(page, 'setIgnoreAcks', true);
    await page.locator('#terminal-time').click();
    await expect(terminal).toHaveAttribute('data-phase', 'unavailable', {
      timeout: 4_000
    });
    const errorLive = await page
      .locator('#market-terminal [aria-live]')
      .evaluateAll((nodes) =>
        nodes.map((node) => ({
          id: node.id,
          live: node.getAttribute('aria-live'),
          role: node.getAttribute('role')
        }))
      );
    expect(errorLive.map((item) => item.id).sort()).toEqual([
      'terminal-error',
      'terminal-telemetry'
    ]);
    for (const item of errorLive) {
      expect(item.live, item.id + ' must be a polite live region').toBe('polite');
    }
    const error = page.locator('#terminal-error');
    await expect(error).toHaveAttribute('role', 'status');
    await expect(error).toHaveText('Preview unavailable');
    await expect(error).toBeVisible();
    await expect(page.locator('#market-terminal img.mt-poster')).toBeVisible();

    const topLayer = await page.evaluate(() => {
      const element = document.querySelector('#terminal-error');
      const rect = element.getBoundingClientRect();
      const top = document.elementFromPoint(
        rect.left + rect.width / 2,
        rect.top + rect.height / 2
      );
      return {
        insideErrorLayer: Boolean(top?.closest('.mt-error')),
        tag: top?.tagName || null
      };
    });
    expect(topLayer.insideErrorLayer, 'the error layer must sit over the retained poster').toBe(
      true
    );
  } finally {
    await stub.unroute();
  }
});

test('Chinese home: localized off/loading/live/play/pause/theme/time/speed/reset/error/retry/power, then language switch resets to off', async ({
  page
}) => {
  test.setTimeout(90_000);
  const stub = await installStub(page, { readyDelay: 500, ackDelay: 25 });
  try {
    await openZhHome(page);
    const terminal = page.locator('#market-terminal');
    const status = page.locator('#terminal-status');
    const meta = page.locator('#terminal-meta');
    const launch = page.locator('#terminal-launch');
    const power = page.locator('#terminal-power');
    const play = page.locator('#terminal-play');
    const theme = page.locator('#terminal-theme');
    const reset = page.locator('#terminal-reset');
    const time = page.locator('#terminal-time');
    const speed = page.locator('#terminal-speed');
    const frame = page.locator('#preview-frame');
    const liveIds = ['play', 'theme', 'reset', 'time', 'speed'];

    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(status).toHaveText('待机');
    await expect(meta).toHaveText('尚未加载预览');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(launch).toHaveAccessibleName('启动实时预览');
    await expect(launch.locator('.mt-launch__label')).toHaveText('启动实时预览');
    await expect(page.locator('#terminal-power .mt-key__cap')).toHaveText('电源');
    await expect(page.locator('#terminal-play .mt-key__cap')).toHaveText('播放');
    await expect(page.locator('#terminal-theme .mt-key__cap')).toHaveText('主题');
    await expect(page.locator('#terminal-reset .mt-key__cap')).toHaveText('重置');
    await expect(page.locator('#terminal-time .mt-key__cap')).toHaveText('周期');
    await expect(page.locator('#terminal-speed .mt-key__cap')).toHaveText('速度');
    await expect(page.locator('#terminal-full-demo .mt-key__cap')).toHaveText('完整 Demo');
    await expect(power).toHaveAccessibleName('启动实时预览');
    await expect(play).toHaveAccessibleName('播放预览');
    await expect(theme).toHaveAccessibleName('预览主题');
    await expect(reset).toHaveAccessibleName('重置预览数据');
    await expect(time).toHaveAccessibleName('周期');
    await expect(speed).toHaveAccessibleName('播放速度');
    await expect(page.locator('#terminal-full-demo')).toHaveAccessibleName(
      '在新标签页打开完整的 KLineGP Web Demo'
    );
    await expect(page.locator('.mt-notes__standby')).toHaveText('启动后播放合成行情');
    await expect(page.locator('.mt-notes__synthetic')).toHaveText('合成数据 · 非真实市场行情');
    for (const id of liveIds) {
      await expectNativeDisabled(page.locator('#terminal-' + id), 'zh off ' + id);
    }
    await expectNoEnglishFunctionLabels(page);

    await launch.click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(status).toHaveText('加载中');
    await expect(meta).toHaveText('尚未加载预览');
    await expect(launch).toBeDisabled();
    await expect(launch).toHaveAccessibleName('正在启动实时预览…');
    await expect(launch.locator('.mt-launch__label')).toHaveText('正在启动实时预览…');
    await expect(power).toHaveAccessibleName('取消启动实时预览');
    await expect(frame).toHaveAttribute('src', PREVIEW + '?embed=1&lang=zh');

    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(status).toHaveText('实时 · 播放中');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · 深色');
    await expect(power).toHaveAccessibleName('关闭实时预览');
    await expect(play).toHaveAccessibleName('暂停预览');
    await expect(play.locator('.mt-key__cap')).toHaveText('暂停');
    await expect(theme).toHaveAccessibleName('将预览切换到浅色主题');
    await expect(reset).toHaveAccessibleName('重置预览数据');
    await expect(time).toHaveAccessibleName('周期 1m，下一档 5m');
    await expect(speed).toHaveAccessibleName('播放速度 1×，下一档 4×');
    await expect(frame).toHaveAttribute('src', PREVIEW + '?embed=1&lang=zh');

    await play.click();
    await expect(status).toHaveText('已暂停');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · 深色');
    await expect(play).toHaveAccessibleName('播放预览');
    await expect(play.locator('.mt-key__cap')).toHaveText('播放');

    await theme.click();
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · 浅色');
    await expect(status).toHaveText('已暂停');
    await expect(theme).toHaveAccessibleName('将预览切换到深色主题');
    await expect(theme).toHaveAttribute('aria-pressed', 'true');

    await play.click();
    await expect(status).toHaveText('实时 · 播放中');
    await time.click();
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · 浅色');
    await expect(status).toHaveText('已暂停');
    await expect(time).toHaveAccessibleName('周期 5m，下一档 15m');
    await expect(time.locator('.mt-key__val')).toHaveText('5m');

    await speed.click();
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · 浅色');
    await expect(status).toHaveText('已暂停');
    await expect(speed).toHaveAccessibleName('播放速度 4×，下一档 16×');
    await expect(speed.locator('.mt-key__val')).toHaveText('4×');

    await play.click();
    await expect(status).toHaveText('实时 · 播放中');
    await reset.click();
    await expect(status).toHaveText('已暂停');
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · 浅色');
    await expect(theme).toBeEnabled();

    // Time out the current command by ignoring its acknowledgement.
    await waitForStub(page);
    await stubCall(page, 'setIgnoreAcks', true);
    await theme.click();
    await expect(terminal).toHaveAttribute('data-phase', 'unavailable', {
      timeout: 4_000
    });
    await expect(status).toHaveText('不可用');
    await expect(meta).toHaveText('尚未加载预览');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(page.locator('#market-terminal img.mt-poster')).toBeVisible();
    const error = page.locator('#terminal-error');
    await expect(error).toHaveAttribute('role', 'status');
    await expect(error).toHaveText('预览不可用');
    const retry = page.locator('#terminal-retry');
    await expect(retry).toBeVisible();
    await expect(retry).toBeEnabled();
    await expect(retry).toHaveAccessibleName('重试');
    await expect(retry).toHaveText('重试');
    await expect(page.locator('.mt-error__demo')).toHaveAttribute('href', PREVIEW);
    await expect(page.locator('.mt-error__demo')).toHaveText('打开完整 Demo');
    await expect(page.locator('.mt-error__demo')).toHaveAccessibleName('打开完整 Demo');
    await expect(power).toBeEnabled();
    await expect(power).toHaveAccessibleName('清除预览错误');
    for (const id of liveIds) {
      await expect(page.locator('#terminal-' + id)).toBeDisabled();
    }
    await expect(launch).toHaveCount(0);
    await expectNoEnglishFunctionLabels(page);

    // The next iframe acknowledges, so Retry returns to a fresh default live.
    stub.state.config = { readyDelay: 200, ackDelay: 25 };
    await retry.click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(status).toHaveText('加载中');
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(status).toHaveText('实时 · 播放中');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · 深色');
    await expect(frame).toHaveAttribute('src', PREVIEW + '?embed=1&lang=zh');
    await expectNoEnglishFunctionLabels(page);

    // POWER off then on again for the live language-switch scenario.
    await power.click();
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(status).toHaveText('待机');
    await expect(meta).toHaveText('尚未加载预览');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(launch).toHaveAccessibleName('启动实时预览');
    await power.click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(status).toHaveText('实时 · 播放中');
    await expect(frame).toHaveAttribute('src', PREVIEW + '?embed=1&lang=zh');

    // Switch language via the nav link while live. The counterpart home is a
    // new document: it must be in off with no iframe, not a retained session.
    let switcher = await openLanguageMenu(page);
    await switcher.locator('a[data-locale="en"]').click();
    await page.waitForURL((url) => url.pathname === BASE);
    await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(page.locator('#terminal-status')).toHaveText('STANDBY');
    await expect(page.locator('#terminal-meta')).toHaveText('PREVIEW NOT LOADED');
    await expect(page.locator('#terminal-launch')).toHaveAccessibleName('Launch live preview');

    switcher = await openLanguageMenu(page);
    await switcher.locator('a[data-locale="zh"]').click();
    await page.waitForURL((url) => url.pathname === ZH_HOME);
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN');
    await expect(terminal).toHaveAttribute('data-can-embed', 'true');
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(page.locator('#terminal-status')).toHaveText('待机');
    await expect(page.locator('#terminal-meta')).toHaveText('尚未加载预览');
    await expect(page.locator('#terminal-launch')).toHaveAccessibleName('启动实时预览');
  } finally {
    await stub.unroute();
  }
});
