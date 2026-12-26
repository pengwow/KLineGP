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
const STARTUP_MS = 25_000;

test.use({ viewport: DESKTOP });

function isPreviewDocument(url) {
  return url.pathname === PREVIEW;
}

function isWasmRequest(url) {
  return /\.wasm(\?|$)/i.test(url.href || url);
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

/**
 * Fulfil only the preview iframe document. JS/WASM and every other preview
 * asset are deliberately not intercepted, so real-app tests stay real.
 */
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

async function openHome(page) {
  await page.goto(HOME, { waitUntil: 'networkidle' });
  await expect(page.locator('#terminal-keys')).toBeVisible({ timeout: 20_000 });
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

async function expectLiveControlsDisabled(page) {
  for (const id of ['play', 'theme', 'reset', 'time', 'speed']) {
    await expect(page.locator('#terminal-' + id)).toBeDisabled();
  }
}

async function expectUnavailable(page, language = 'en') {
  const terminal = page.locator('#market-terminal');
  await expect(terminal).toHaveAttribute('data-phase', 'unavailable');
  await expect(page.locator('#preview-frame')).toHaveCount(0);
  await expect(page.locator('iframe')).toHaveCount(0);
  await expect(page.locator('#market-terminal img.mt-poster')).toBeVisible();
  await expect(page.locator('#terminal-status')).toHaveText(
    language === 'zh' ? '不可用' : 'UNAVAILABLE'
  );
  const error = page.locator('#terminal-error');
  await expect(error).toBeVisible();
  await expect(error).toHaveAttribute('role', 'status');
  await expect(error).toHaveText(language === 'zh' ? '预览不可用' : 'Preview unavailable');
  await expect(page.locator('#terminal-retry')).toBeVisible();
  await expect(page.locator('#terminal-retry')).toBeEnabled();
  await expect(page.locator('#terminal-retry')).toHaveText(language === 'zh' ? '重试' : 'Retry');
  await expect(page.locator('#terminal-power')).toBeEnabled();
  await expectLiveControlsDisabled(page);
  await expect(page.locator('#terminal-launch')).toHaveCount(0);
  // Only POWER, Retry and the full-Demo links remain actionable.
  for (const demo of [
    page.locator('#terminal-full-demo'),
    page.locator('.mt-error__demo')
  ]) {
    await expect(demo).toBeVisible();
    await expect(demo).toHaveAttribute('href', PREVIEW);
    await expect(demo).toHaveAttribute('target', '_blank');
    await expect(demo).toHaveAttribute('rel', /noopener/);
  }
}

test('a blank preview document never posts ready: the real 60s startup timeout fails and POWER clears to standby', async ({
  page
}) => {
  test.setTimeout(90_000);

  const predicate = isPreviewDocument;
  let fulfilled = 0;
  const handler = async (route) => {
    if (route.request().resourceType() !== 'document') {
      await route.continue();
      return;
    }
    fulfilled += 1;
    await route.fulfill({
      status: 200,
      contentType: 'text/html; charset=utf-8',
      body: '<!doctype html><html lang="en"><body><p>blank preview document</p></body></html>'
    });
  };
  await page.route(predicate, handler);
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    const launchAt = Date.now();
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(page.locator('#preview-frame')).toHaveAttribute(
      'src',
      PREVIEW + '?embed=1&lang=en'
    );
    await expect(terminal).toHaveAttribute('data-phase', 'unavailable', {
      timeout: 70_000
    });
    const elapsed = Date.now() - launchAt;
    expect(elapsed, 'blank document must use the real 60s startup timer').toBeGreaterThanOrEqual(
      59_000
    );
    expect(elapsed).toBeLessThanOrEqual(70_000);
    await expect(terminal).toHaveAttribute('data-error-code', 'timeout');
    expect(fulfilled, 'the blank preview document must have been requested').toBeGreaterThan(0);
    await expectUnavailable(page);

    await page.waitForTimeout(350);
    await expect(terminal).toHaveAttribute('data-phase', 'unavailable');
    await expect(page.locator('iframe')).toHaveCount(0);

    // POWER clears the error back to standby; it must not start a new load.
    await page.locator('#terminal-power').click();
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('#terminal-status')).toHaveText('STANDBY');
    await expect(page.locator('#terminal-meta')).toHaveText('PREVIEW NOT LOADED');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(page.locator('#terminal-retry')).toHaveCount(0);
    await expect(page.locator('#terminal-launch')).toBeVisible();
    await expect(page.locator('#terminal-launch')).toBeEnabled();
    expect(fulfilled, 'POWER from unavailable must not reload the preview').toBe(1);
    test.info().annotations.push({
      type: 'timing',
      description: 'blank document -> unavailable ' + elapsed + 'ms'
    });
  } finally {
    await page.unroute(predicate, handler);
  }
});

+test('missing WebGL2 and WebGPU reports a graphics error from the real preview without waiting for startup timeout', async ({
  page
}) => {
  test.setTimeout(30_000);
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
      if (String(type).includes('webgl') || String(type).includes('webgpu')) return null;
      return original.call(this, type, ...rest);
    };
    try {
      Object.defineProperty(Navigator.prototype, 'gpu', {
        get: () => undefined,
        configurable: true
      });
    } catch {}
  });
  await openHome(page);
  const terminal = page.locator('#market-terminal');
  const launchAt = Date.now();
  await page.locator('#terminal-launch').click();
  await expect(terminal).toHaveAttribute('data-phase', 'unavailable', { timeout: 5_000 });
  const elapsed = Date.now() - launchAt;
  expect(elapsed, 'a reported graphics failure must not wait for the startup timeout').toBeLessThan(
    5_000
  );
  await expect(terminal).toHaveAttribute('data-error-code', 'graphics');
  await expect(page.locator('.mt-error__hint')).toHaveText(
    'This browser does not provide WebGL2 or WebGPU. Open the full Demo in your system browser.'
  );
  await expect(page.locator('iframe')).toHaveCount(0);
  await expectUnavailable(page);
  test.info().annotations.push({
    type: 'timing',
    description: 'missing graphics -> unavailable ' + elapsed + 'ms'
  });
});

test('handshake timeout: a paused ready whose setPlaying is ignored fails about 2s later; POWER returns to standby', async ({
  page
}) => {
  test.setTimeout(40_000);
  const stub = await installStub(page, { ignoreAcks: true, readyDelay: 1_000 });
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    await page.locator('#terminal-launch').click();
    await waitForStub(page);
    await expect(terminal).toHaveAttribute('data-phase', 'loading');

    await expect
      .poll(async () => (await getReceived(page)).length, { timeout: 3_000 })
      .toBe(1);
    const received = await getReceived(page);
    expect(received[0]).toEqual({
      type: 'setPlaying',
      requestId: 1,
      payload: { playing: true }
    });
    const timeline = await stubCall(page, 'getTimeline');
    expect(timeline.readyAt, 'the stub must timestamp its ready message').toBeGreaterThan(0);
    const readyAt = timeline.readyAt;

    // Still pending inside the real 2s command window.
    await expect(page.locator('#terminal-status')).toHaveText('LOADING');
    await expect(page.locator('#terminal-meta')).toHaveText('PREVIEW NOT LOADED');
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expectLiveControlsDisabled(page);
    await expect(page.locator('#terminal-power')).toBeEnabled();
    await expect(page.locator('#terminal-full-demo')).toBeEnabled();
    await expect(page.locator('#terminal-full-demo')).toHaveAttribute('href', PREVIEW);
    await page.waitForTimeout(350);
    await expect(terminal).toHaveAttribute('data-phase', 'loading');

    await expect(terminal).toHaveAttribute('data-phase', 'unavailable', {
      timeout: 3_000
    });
    const elapsed = Date.now() - readyAt;
    expect(elapsed, 'handshake ack timeout must use the real 2s timer').toBeGreaterThanOrEqual(
      1_700
    );
    expect(elapsed).toBeLessThan(3_000);
    await expectUnavailable(page);

    await page.locator('#terminal-power').click();
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('#terminal-status')).toHaveText('STANDBY');
    await expect(page.locator('#terminal-meta')).toHaveText('PREVIEW NOT LOADED');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(page.locator('#terminal-launch')).toBeVisible();
    await expect(page.locator('#terminal-launch')).toBeEnabled();
    test.info().annotations.push({
      type: 'timing',
      description: 'paused ready -> ignored setPlaying -> unavailable ' + elapsed + 'ms'
    });
  } finally {
    await stub.unroute();
  }
});

test('an acknowledged handshake that replies playing=false goes live PAUSED without fake playback', async ({
  page
}) => {
  test.setTimeout(30_000);
  const stub = await installStub(page, { replyOverrides: { playing: false } });
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(terminal).toHaveAttribute('data-phase', 'live');
    await expect(page.locator('#terminal-status')).toHaveText('PAUSED');
    await expect(page.locator('#terminal-meta')).toHaveText(
      'KLINE-DEMO · 1m · 1× · DARK'
    );
    await expect(page.locator('#terminal-play')).toHaveAccessibleName('Play preview');
    await expect(page.locator('#terminal-play .mt-key__cap')).toHaveText('PLAY');
    await expect(page.locator('#terminal-play')).toBeEnabled();
    await expect(page.locator('#terminal-time .mt-key__val')).toHaveText('1m');
    await expect(page.locator('#terminal-speed .mt-key__val')).toHaveText('1×');

    const received = await getReceived(page);
    expect(received).toEqual([
      { type: 'setPlaying', requestId: 1, payload: { playing: true } }
    ]);
    await page.waitForTimeout(300);
    expect(await getReceived(page), 'the host must not fake or retry playback').toEqual(
      received
    );
    await expect(terminal).toHaveAttribute('data-phase', 'live');
    await expect(page.locator('#terminal-status')).toHaveText('PAUSED');
  } finally {
    await stub.unroute();
  }
});

test('a live command with no acknowledgement keeps the old readout, blocks another command and fails at 2s', async ({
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
    await expect(page.locator('#terminal-meta')).toHaveText(
      'KLINE-DEMO · 1m · 1× · DARK'
    );

    await waitForStub(page);
    await stubCall(page, 'setIgnoreAcks', true);
    const before = await getReceived(page);
    expect(before).toHaveLength(1);

    await page.evaluate(() => document.querySelector('#terminal-time').click());
    await expect
      .poll(async () => (await getReceived(page)).length, { timeout: 1_500 })
      .toBe(before.length + 1);
    const during = await getReceived(page);
    expect(during.at(-1)).toEqual({
      type: 'setPeriod',
      requestId: 2,
      payload: { period: '5m' }
    });
    const timeline = await stubCall(page, 'getTimeline');
    const commandRecordedAt = timeline.receivedAt.at(-1)?.at;
    expect(commandRecordedAt, 'the stub must timestamp the received TIME command').toBeGreaterThan(
      0
    );

    // No optimistic readout: the previous period remains until the ack.
    await expect(page.locator('#terminal-time .mt-key__val')).toHaveText('1m');
    await expect(page.locator('#terminal-meta')).toHaveText(
      'KLINE-DEMO · 1m · 1× · DARK'
    );
    await expect(terminal).toHaveAttribute('data-phase', 'live');
    await expectLiveControlsDisabled(page);

    // A synthetic activation of another live control while pending must not
    // be able to start a second command (the button is also natively disabled).
    await page.evaluate(() => {
      document
        .querySelector('#terminal-speed')
        .dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
    });
    await page.waitForTimeout(200);
    expect(await getReceived(page), 'no second command may be sent while pending').toEqual(
      during
    );
    await page.waitForTimeout(350);
    await expect(terminal).toHaveAttribute('data-phase', 'live');

    await expect(terminal).toHaveAttribute('data-phase', 'unavailable', {
      timeout: 3_000
    });
    const elapsed = Date.now() - commandRecordedAt;
    expect(elapsed, 'command ack timeout must use the real 2s timer').toBeGreaterThanOrEqual(
      1_700
    );
    expect(elapsed).toBeLessThan(3_000);
    await expectUnavailable(page);
    await expect(page.locator('#terminal-time .mt-key__val')).toHaveText('—');
    test.info().annotations.push({
      type: 'timing',
      description: 'live TIME without ack -> unavailable ' + elapsed + 'ms'
    });
  } finally {
    await stub.unroute();
  }
});

test('pending guard: a synchronous second click sends exactly one setPeriod and controls re-enable only after the ack', async ({
  page
}) => {
  test.setTimeout(30_000);
  const stub = await installStub(page, { ackDelay: 1_000 });
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await waitForStub(page);

    // Two clicks in one task: Vue has set pendingCommand synchronously, but
    // the DOM disabled attribute has not flushed yet.
    await page.evaluate(() => {
      const time = document.querySelector('#terminal-time');
      time.click();
      time.click();
    });

    await expect(page.locator('#terminal-time')).toBeDisabled();
    await expect
      .poll(
        async () =>
          (await getReceived(page)).filter((command) => command.type === 'setPeriod').length,
        { timeout: 800 }
      )
      .toBe(1);
    const during = await getReceived(page);
    expect(during).toEqual([
      { type: 'setPlaying', requestId: 1, payload: { playing: true } },
      { type: 'setPeriod', requestId: 2, payload: { period: '5m' } }
    ]);
    await expect(page.locator('#terminal-time .mt-key__val')).toHaveText('1m');
    await expect(terminal).toHaveAttribute('data-phase', 'live');
    await expectLiveControlsDisabled(page);

    await expect(page.locator('#terminal-time .mt-key__val')).toHaveText('5m', {
      timeout: 3_000
    });
    await expect(page.locator('#terminal-status')).toHaveText('PAUSED');
    await expect(page.locator('#terminal-meta')).toHaveText(
      'KLINE-DEMO · 5m · 1× · DARK'
    );
    await expect(page.locator('#terminal-play')).toBeEnabled({ timeout: 2_000 });
    for (const id of ['play', 'theme', 'reset', 'time', 'speed']) {
      await expect(page.locator('#terminal-' + id)).toBeEnabled();
    }
    expect(
      (await getReceived(page)).filter((command) => command.type === 'setPeriod'),
      'exactly one period step may be requested'
    ).toHaveLength(1);
  } finally {
    await stub.unroute();
  }
});

test('POWER cancels a delayed ready; late delivery cannot revive off and a new session starts from defaults', async ({
  page
}) => {
  test.setTimeout(30_000);
  const stub = await installStub(page, { readyDelay: 2_000 });
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await waitForStub(page);
    expect(
      await page.evaluate(() => {
        window.__firstTask8Frame = document.querySelector('#preview-frame');
        return Boolean(window.__firstTask8Frame);
      })
    ).toBe(true);

    await page.evaluate(() => document.querySelector('#terminal-power').click());
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(page.locator('#terminal-status')).toHaveText('STANDBY');
    await expect(page.locator('#terminal-meta')).toHaveText('PREVIEW NOT LOADED');

    // Wait beyond the 2s ready delay. The detached old frame must not revive
    // the terminal, answer a later request, or clear standby.
    await page.waitForTimeout(2_400);
    await expect(terminal).toHaveAttribute('data-phase', 'off');
    await expect(page.locator('iframe')).toHaveCount(0);
    await expect(page.locator('#terminal-status')).toHaveText('STANDBY');
    await expect(page.locator('#terminal-meta')).toHaveText('PREVIEW NOT LOADED');

    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(page.locator('#terminal-status')).toHaveText('LIVE · PLAYING');
    await expect(page.locator('#terminal-meta')).toHaveText(
      'KLINE-DEMO · 1m · 1× · DARK'
    );
    const fresh = await page.evaluate(() => {
      const current = document.querySelector('#preview-frame');
      return {
        sameElement: current === window.__firstTask8Frame,
        oldConnected: window.__firstTask8Frame?.isConnected === true,
        currentConnected: current?.isConnected === true
      };
    });
    expect(fresh).toEqual({
      sameElement: false,
      oldConnected: false,
      currentConnected: true
    });
  } finally {
    await stub.unroute();
  }
});

test('sibling frames, stale replies and synthetic messages are ignored; the current frame keeps working', async ({
  page
}) => {
  test.setTimeout(40_000);
  const stub = await installStub(page, { readyDelay: 4_000 });
  try {
    await openHome(page);
    const terminal = page.locator('#market-terminal');
    const status = page.locator('#terminal-status');
    const meta = page.locator('#terminal-meta');
    await page.locator('#terminal-launch').click();
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await waitForStub(page);

    // A sibling same-origin iframe served by the test server (not intercepted
    // by the preview-document route). Its own script posts ready on load.
    await page.evaluate((source) => {
      const sibling = document.createElement('iframe');
      sibling.id = 'sibling-frame';
      sibling.title = 'sibling test frame';
      sibling.src = source;
      sibling.style.cssText =
        'position:fixed;left:-10000px;top:0;width:320px;height:200px;border:0;';
      document.body.appendChild(sibling);
    }, BASE + '__test__/bridge-stub.html?role=sibling');
    await page.waitForFunction(
      () => Boolean(document.querySelector('#sibling-frame')?.contentWindow?.__stub),
      undefined,
      { timeout: 5_000 }
    );
    await page.evaluate(() => {
      document.querySelector('#sibling-frame').contentWindow.__stub.sendRaw({
        protocol: 'klinegp-preview',
        version: 1,
        type: 'ready',
        state: { playing: true, theme: 'light', period: '1d', speed: '16x' }
      });
    });
    await page.waitForTimeout(250);
    await expect(terminal).toHaveAttribute('data-phase', 'loading');
    await expect(status).toHaveText('LOADING');
    await expect(meta).toHaveText('PREVIEW NOT LOADED');

    // The current preview frame becomes ready and completes its handshake.
    await expect(terminal).toHaveAttribute('data-phase', 'live', { timeout: 5_000 });
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(meta).toHaveText('KLINE-DEMO · 1m · 1× · DARK');

    // Finish one real command, then another, to leave an old requestId behind.
    await page.locator('#terminal-time').click();
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · DARK', { timeout: 2_000 });
    await expect(status).toHaveText('PAUSED');
    await page.locator('#terminal-play').click();
    await expect(status).toHaveText('LIVE · PLAYING', { timeout: 2_000 });
    const received = await getReceived(page);
    expect(received).toEqual([
      { type: 'setPlaying', requestId: 1, payload: { playing: true } },
      { type: 'setPeriod', requestId: 2, payload: { period: '5m' } },
      { type: 'setPlaying', requestId: 3, payload: { playing: true } }
    ]);

    // A valid state from the sibling frame is not from the current preview.
    await page.evaluate(() => {
      document.querySelector('#sibling-frame').contentWindow.__stub.sendRaw({
        protocol: 'klinegp-preview',
        version: 1,
        type: 'state',
        state: { playing: false, theme: 'light', period: '1d', speed: '16x' }
      });
    });
    await page.waitForTimeout(150);
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · DARK');
    await expect(status).toHaveText('LIVE · PLAYING');

    // Old and mismatched requestIds from the current frame are stale replies,
    // not authoritative state, because no command is pending.
    await page.evaluate(() => {
      const frame = document.querySelector('#preview-frame');
      for (const requestId of [2, 99]) {
        frame.contentWindow.__stub.sendRaw({
          protocol: 'klinegp-preview',
          version: 1,
          type: 'state',
          requestId,
          state: { playing: false, theme: 'light', period: '15m', speed: '16x' }
        });
      }
    });
    await page.waitForTimeout(150);
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · DARK');
    await expect(status).toHaveText('LIVE · PLAYING');

    // Synthetic MessageEvents: correct payload and frame source, wrong origin.
    await page.evaluate(() => {
      const frame = document.querySelector('#preview-frame');
      window.dispatchEvent(
        new MessageEvent('message', {
          data: {
            protocol: 'klinegp-preview',
            version: 1,
            type: 'state',
            requestId: 3,
            state: { playing: false, theme: 'light', period: '15m', speed: '16x' }
          },
          origin: 'https://wrong-origin.example',
          source: frame.contentWindow
        })
      );
    });
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · DARK');

    // Correct origin, wrong source (the parent window itself).
    await page.evaluate(() => {
      window.dispatchEvent(
        new MessageEvent('message', {
          data: {
            protocol: 'klinegp-preview',
            version: 1,
            type: 'state',
            requestId: 3,
            state: { playing: false, theme: 'light', period: '15m', speed: '16x' }
          },
          origin: window.location.origin,
          source: window
        })
      );
    });
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 1× · DARK');
    await expect(status).toHaveText('LIVE · PLAYING');

    // Normal correlated replies still work after every ignored message.
    await page.locator('#terminal-speed').click();
    await expect(meta).toHaveText('KLINE-DEMO · 5m · 4× · DARK', { timeout: 2_000 });
    await expect(status).toHaveText('LIVE · PLAYING');
    await expect(page.locator('#terminal-speed .mt-key__val')).toHaveText('4×');
    expect(await getReceived(page)).toHaveLength(received.length + 1);
    await expect(terminal).toHaveAttribute('data-phase', 'live');
  } finally {
    await stub.unroute();
  }
});
