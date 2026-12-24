import { test, expect } from '@playwright/test';

const HOST_URL = '__test__/embed-host.html';
const READY_TIMEOUT = 90_000;
const REPLY_TIMEOUT = 10_000;
const QUIET_MS = 1_000;
const SILENT_MS = 250;

const READY = {
  protocol: 'klinegp-preview',
  version: 1,
  type: 'ready',
  state: { playing: false, theme: 'dark', period: '1m', speed: '1x' }
};

function state(overrides = {}) {
  return { playing: false, theme: 'dark', period: '1m', speed: '1x', ...overrides };
}

function command(type, requestId, fields = {}) {
  return { protocol: 'klinegp-preview', version: 1, type, requestId, ...fields };
}

async function readMessages(page) {
  return page.evaluate(() => window.__messages ?? []);
}

async function messageCount(page) {
  return (await readMessages(page)).length;
}

async function waitForCount(page, expected, timeout = REPLY_TIMEOUT) {
  await expect
    .poll(() => messageCount(page), {
      timeout,
      message: 'expected ' + expected + ' recorded host messages'
    })
    .toBe(expected);
}

async function postFromHost(page, payload) {
  await page.evaluate((payload) => {
    const frame = document.getElementById('frame');
    frame.contentWindow.postMessage(payload, window.location.origin);
  }, payload);
}

async function sendValid(page, payload, expectedState) {
  const before = await messageCount(page);
  await postFromHost(page, payload);
  await waitForCount(page, before + 1);
  const messages = await readMessages(page);
  expect(messages).toHaveLength(before + 1);
  const reply = messages[messages.length - 1];
  expect(reply).toEqual({
    protocol: 'klinegp-preview',
    version: 1,
    type: 'state',
    requestId: payload.requestId,
    state: expectedState
  });
  return reply;
}

async function expectIgnored(page, payloads) {
  const before = await messageCount(page);
  for (const payload of payloads) {
    await postFromHost(page, payload);
    await page.waitForTimeout(SILENT_MS);
    expect(
      await messageCount(page),
      'rejected command must stay silent: ' + JSON.stringify(payload)
    ).toBe(before);
  }
}

async function dispatchSynthetic(page, payload, { origin, source }) {
  const frame = page.frames().find((candidate) => candidate !== page.mainFrame());
  expect(frame, 'preview iframe frame must exist').toBeTruthy();
  await frame.evaluate(
    ({ payload, origin, source }) => {
      const eventOrigin = origin === 'same' ? window.location.origin : origin;
      const eventSource = source === 'parent' ? window.parent : window;
      window.dispatchEvent(
        new MessageEvent('message', {
          data: payload,
          origin: eventOrigin,
          source: eventSource
        })
      );
    },
    { payload, origin, source }
  );
}

async function expectSyntheticIgnored(page, payload, routing) {
  const before = await messageCount(page);
  await dispatchSynthetic(page, payload, routing);
  await page.waitForTimeout(SILENT_MS);
  expect(await messageCount(page), 'synthetic message must stay silent').toBe(before);
}

test('the embedded preview bridges state and accepts only strict host commands', async ({
  page
}) => {
  test.setTimeout(240_000);

  const pageErrors = [];
  const consoleErrors = [];
  const failedPreviewAssets = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') consoleErrors.push(message.text());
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
      failedPreviewAssets.push('HTTP ' + response.status() + ' ' + pathname);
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
    failedPreviewAssets.push('FAILED ' + pathname);
  });

  await page.goto(HOST_URL, { waitUntil: 'domcontentloaded' });

  // Ready is announced exactly once, only after the first rendered frame.
  await waitForCount(page, 1, READY_TIMEOUT);
  const first = (await readMessages(page))[0];
  expect(first).toEqual(READY);
  expect(Object.prototype.hasOwnProperty.call(first, 'requestId')).toBe(false);
  await page.waitForTimeout(QUIET_MS);
  expect(await messageCount(page), 'ready must not be repeated').toBe(1);

  // Ordered target-value sequence; period reset pauses but keeps the other values.
  await sendValid(page, command('setPlaying', 1, { playing: true }), state({ playing: true }));
  await sendValid(
    page,
    command('setTheme', 2, { theme: 'light' }),
    state({ playing: true, theme: 'light' })
  );
  await sendValid(page, command('setPeriod', 3, { period: '5m' }), state({ theme: 'light', period: '5m' }));
  await sendValid(
    page,
    command('setSpeed', 4, { speed: '4x' }),
    state({ theme: 'light', period: '5m', speed: '4x' })
  );
  await sendValid(
    page,
    command('setPlaying', 5, { playing: true }),
    state({ playing: true, theme: 'light', period: '5m', speed: '4x' })
  );
  await sendValid(
    page,
    command('reset', 6),
    state({ theme: 'light', period: '5m', speed: '4x' })
  );
  await sendValid(
    page,
    command('setTheme', 7, { theme: 'light' }),
    state({ theme: 'light', period: '5m', speed: '4x' })
  );
  await page.waitForTimeout(QUIET_MS);
  expect(await messageCount(page), 'no unsolicited duplicate state messages').toBe(8);

  const baseline = state({ theme: 'light', period: '5m', speed: '4x' });

  // Group 1: never accepts protocol/version/type/requestId shape violations.
  await expectIgnored(page, [
    { ...command('setPlaying', 100, { playing: true }), protocol: 'not-klinegp-preview' },
    { ...command('setPlaying', 101, { playing: true }), version: 2 },
    { ...command('setPlaying', 102, { playing: true }), version: '1' },
    { ...command('setPlaying', 103, { playing: true }), type: 'setVolume' },
    { protocol: 'klinegp-preview', version: 1, type: 'setPlaying', playing: true },
    { version: 1, type: 'setPlaying', requestId: 104, playing: true },
    command('setPlaying', 0, { playing: true }),
    command('setPlaying', -1, { playing: true }),
    command('setPlaying', 1.5, { playing: true }),
    command('setPlaying', '1', { playing: true }),
    command('setPlaying', 4294967296, { playing: true }),
    command('setPlaying', true, { playing: true })
  ]);
  await sendValid(page, command('setSpeed', 8, { speed: '4x' }), baseline);
  // Non-object payloads (including undefined, where JSON.stringify returns undefined) are ignored.
  await expectIgnored(page, [undefined, null, 42, true, 'setPlaying', [], ['setPlaying']]);
  await sendValid(page, command('setSpeed', 9, { speed: '4x' }), baseline);

  // Group 2: theme enum and theme field shape; theme stays light.
  await expectIgnored(page, [
    command('setTheme', 110, { theme: 'neon' }),
    { protocol: 'klinegp-preview', version: 1, type: 'setTheme', requestId: 111 },
    command('setTheme', 112, { theme: 'dark', extra: true }),
    command('setTheme', 113, { theme: 7 })
  ]);
  await sendValid(page, command('setSpeed', 10, { speed: '4x' }), baseline);
  await expectSyntheticIgnored(
    page,
    command('setTheme', 114, { theme: 'dark' }),
    { origin: 'https://evil.example', source: 'parent' }
  );
  await sendValid(page, command('setSpeed', 11, { speed: '4x' }), baseline);

  // Group 3: period enum and missing period.
  await expectIgnored(page, [
    command('setPeriod', 120, { period: '2m' }),
    { protocol: 'klinegp-preview', version: 1, type: 'setPeriod', requestId: 121 }
  ]);
  await sendValid(page, command('setSpeed', 12, { speed: '4x' }), baseline);

  // Group 4: speed enum and missing speed.
  await expectIgnored(page, [
    command('setSpeed', 130, { speed: '8x' }),
    { protocol: 'klinegp-preview', version: 1, type: 'setSpeed', requestId: 131 }
  ]);
  await sendValid(page, command('setTheme', 13, { theme: 'light' }), baseline);

  // Group 5: playing kind and missing playing.
  await expectIgnored(page, [
    command('setPlaying', 140, { playing: 'true' }),
    command('setPlaying', 141, { playing: 1 }),
    { protocol: 'klinegp-preview', version: 1, type: 'setPlaying', requestId: 142 }
  ]);
  await sendValid(page, command('setTheme', 14, { theme: 'light' }), baseline);
  // A valid command dispatched inside the iframe from its own window is ignored.
  await expectSyntheticIgnored(
    page,
    command('setPlaying', 143, { playing: true }),
    { origin: 'same', source: 'self' }
  );
  await sendValid(page, command('setTheme', 15, { theme: 'light' }), baseline);

  // Group 6: reset must not accept extra fields.
  await expectIgnored(page, [command('reset', 150, { extra: true })]);
  await sendValid(page, command('setTheme', 16, { theme: 'light' }), baseline);

  // Quiet period: no late, duplicate or periodic state traffic.
  const settled = await messageCount(page);
  await page.waitForTimeout(QUIET_MS);
  expect(await messageCount(page), 'no messages after the final acknowledgement').toBe(settled);

  expect(pageErrors, 'uncaught page errors').toEqual([]);
  expect(consoleErrors, 'console errors').toEqual([]);
  expect(failedPreviewAssets, 'failed preview assets').toEqual([]);
});