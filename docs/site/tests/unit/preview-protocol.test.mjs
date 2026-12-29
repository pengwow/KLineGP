import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';

import {
  PROTOCOL,
  VERSION,
  THEMES,
  PERIODS,
  SPEEDS,
  ERROR_CODES,
  parseFrameMessage,
  parseTuiFrameMessage,
  TUI_PROTOCOL,
  TUI_VERSION,
  buildCommand,
  buildTuiCommand,
  nextIn
} from '../../.vitepress/theme/lib/previewProtocol.mjs';

const READY_STATE = { playing: false, theme: 'dark', period: '1m', speed: '1x' };

function ready(overrides = {}) {
  return {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'ready',
    state: { ...READY_STATE },
    ...overrides
  };
}

function state(requestId, overrides = {}, stateOverrides = {}) {
  const envelope = {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'state',
    state: { ...READY_STATE, ...stateOverrides },
    ...overrides
  };
  if (requestId !== undefined) envelope.requestId = requestId;
  return envelope;
}

function error(code = 'graphics', overrides = {}) {
  return {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'error',
    code,
    message: 'WebGL2 and WebGPU are unavailable',
    ...overrides
  };
}

test('exports the shared protocol constants', () => {
  assert.equal(PROTOCOL, 'klinegp-preview');
  assert.equal(VERSION, 1);
  assert.deepEqual([...THEMES], ['dark', 'light']);
  assert.deepEqual([...PERIODS], ['1m', '5m', '15m', '30m', '1h', '4h', '1d', '1w', '1M']);
  assert.deepEqual([...SPEEDS], ['1x', '4x', '16x']);
  assert.deepEqual([...ERROR_CODES], ['graphics', 'wasm', 'network', 'boot']);
});

test('parseFrameMessage accepts a strict ready envelope with a fresh four-field snapshot', () => {
  const input = ready();
  const parsed = parseFrameMessage(input);
  assert.deepEqual(parsed, { type: 'ready', state: { ...READY_STATE } });
  assert.deepEqual(Object.keys(parsed).sort(), ['state', 'type']);
  assert.deepEqual(Object.keys(parsed.state).sort(), ['period', 'playing', 'speed', 'theme']);
  assert.equal(Object.prototype.hasOwnProperty.call(parsed, 'requestId'), false);
  assert.notEqual(parsed.state, input.state, 'snapshot must be copied into a fresh object');
  input.state.playing = true;
  input.state.period = '5m';
  assert.deepEqual(parsed.state, { ...READY_STATE });
});

test('parseFrameMessage accepts state with and without a requestId', () => {
  const withId = parseFrameMessage(state(7, {}, { playing: true, theme: 'light', period: '5m', speed: '4x' }));
  assert.deepEqual(withId, {
    type: 'state',
    requestId: 7,
    state: { playing: true, theme: 'light', period: '5m', speed: '4x' }
  });
  assert.deepEqual(Object.keys(withId).sort(), ['requestId', 'state', 'type']);

  const withoutId = parseFrameMessage(state(undefined));
  assert.deepEqual(withoutId, { type: 'state', state: { ...READY_STATE } });
  assert.equal(Object.prototype.hasOwnProperty.call(withoutId, 'requestId'), false);
});

test('parseFrameMessage accepts state at both requestId bounds', () => {
  assert.equal(parseFrameMessage(state(1)).requestId, 1);
  assert.equal(parseFrameMessage(state(4294967295)).requestId, 4294967295);
});

test('parseFrameMessage accepts each strict startup error code', () => {
  for (const code of ERROR_CODES) {
    const input = error(code);
    const parsed = parseFrameMessage(input);
    assert.deepEqual(parsed, {
      type: 'error',
      code,
      message: 'WebGL2 and WebGPU are unavailable'
    });
    assert.deepEqual(Object.keys(parsed).sort(), ['code', 'message', 'type']);
    input.message = 'changed after parsing';
    assert.equal(parsed.message, 'WebGL2 and WebGPU are unavailable');
  }
});

test('parseFrameMessage rejects malformed startup error envelopes', () => {
  assert.equal(parseFrameMessage(error('other')), null);
  assert.equal(parseFrameMessage(error('Graphics')), null);
  assert.equal(parseFrameMessage(error('graphics', { message: '' })), null);
  assert.equal(parseFrameMessage(error('graphics', { message: 1 })), null);
  assert.equal(parseFrameMessage(error('graphics', { message: 'x'.repeat(501) })), null);
  assert.equal(parseFrameMessage(error('graphics', { requestId: 1 })), null);
  assert.equal(parseFrameMessage(error('graphics', { state: READY_STATE })), null);
  assert.equal(parseFrameMessage(error('graphics', { extra: true })), null);
  const missingCode = error();
  delete missingCode.code;
  assert.equal(parseFrameMessage(missingCode), null);
  const missingMessage = error();
  delete missingMessage.message;
  assert.equal(parseFrameMessage(missingMessage), null);
});

test('parseFrameMessage does not depend on same-realm prototypes', () => {
  const foreign = vm.runInNewContext(
    '({ protocol: "klinegp-preview", version: 1, type: "state", requestId: 3, state: { playing: true, theme: "light", period: "1h", speed: "16x" } })'
  );
  assert.notEqual(Object.getPrototypeOf(foreign), Object.prototype);
  assert.deepEqual(parseFrameMessage(foreign), {
    type: 'state',
    requestId: 3,
    state: { playing: true, theme: 'light', period: '1h', speed: '16x' }
  });

  const nullProto = Object.assign(Object.create(null), {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'ready',
    state: Object.assign(Object.create(null), READY_STATE)
  });
  assert.deepEqual(parseFrameMessage(nullProto), { type: 'ready', state: { ...READY_STATE } });
});

test('parseFrameMessage rejects null, primitives, arrays and functions', () => {
  for (const value of [null, undefined, 'ready', 0, 1, true, [], [ready()], () => ready()]) {
    assert.equal(parseFrameMessage(value), null, 'expected rejection for ' + String(value));
  }
});

test('parseFrameMessage rejects protocol, version and type violations', () => {
  const invalid = [
    ready({ protocol: 'other' }),
    ready({ protocol: 'KLineGP-preview' }),
    ready({ protocol: undefined }),
    ready({ version: 2 }),
    ready({ version: '1' }),
    ready({ version: 1.5 }),
    ready({ version: undefined }),
    ready({ type: 'unknown' }),
    ready({ type: 'STATE' }),
    ready({ type: 'setPlaying' }),
    ready({ type: undefined }),
    { protocol: 'klinegp-preview', version: 1, state: { ...READY_STATE } }
  ];
  for (const value of invalid) {
    assert.equal(parseFrameMessage(value), null, JSON.stringify(value));
  }
});

test('parseFrameMessage rejects missing and extra envelope keys', () => {
  const missing = ready();
  delete missing.protocol;
  assert.equal(parseFrameMessage(missing), null);

  const missingState = ready();
  delete missingState.state;
  assert.equal(parseFrameMessage(missingState), null);

  const missingType = ready();
  delete missingType.type;
  assert.equal(parseFrameMessage(missingType), null);

  assert.equal(parseFrameMessage(ready({ extra: true })), null);
  assert.equal(parseFrameMessage(ready({ requestId: 1 })), null, 'ready must not carry requestId');
  assert.equal(parseFrameMessage(ready({ requestId: undefined })), null);
  assert.equal(parseFrameMessage(state(1, { extra: 1 })), null);
  const undefinedId = state(1);
  undefinedId.requestId = undefined;
  assert.equal(parseFrameMessage(undefinedId), null, 'requestId own key with undefined must be rejected');
});

test('parseFrameMessage rejects a state snapshot with missing, extra or mistyped fields', () => {
  const missing = state(1);
  delete missing.state.speed;
  assert.equal(parseFrameMessage(missing), null);

  for (const extra of [{ volume: 1 }, { requestId: 1 }, { playing: false, extra: undefined }]) {
    const value = state(1);
    Object.assign(value.state, extra);
    assert.equal(parseFrameMessage(value), null, JSON.stringify(extra));
  }

  for (const playing of [1, 0, 'true', 'false', null, undefined]) {
    const value = state(1);
    value.state.playing = playing;
    assert.equal(parseFrameMessage(value), null, 'playing ' + JSON.stringify(playing));
  }
});

test('parseFrameMessage rejects every invalid enum value', () => {
  const invalid = [];
  for (const theme of ['neon', 'Dark', '', 1, null, undefined]) {
    invalid.push(state(1, {}, { theme }));
  }
  for (const period of ['2m', '1M ', '1mo', '1D', '', 1, null, undefined]) {
    invalid.push(state(1, {}, { period }));
  }
  for (const speed of ['2x', '1×', '4×', '16X', '', 1, null, undefined]) {
    invalid.push(state(1, {}, { speed }));
  }
  for (const value of invalid) {
    assert.equal(parseFrameMessage(value), null, JSON.stringify(value.state));
  }
});

test('parseFrameMessage rejects invalid requestId kinds and ranges', () => {
  const invalid = [0, -1, 1.5, '1', true, null, Number.MAX_SAFE_INTEGER + 1, 4294967296, 2 ** 53];
  for (const requestId of invalid) {
    const value = state(1);
    value.requestId = requestId;
    assert.equal(parseFrameMessage(value), null, 'requestId ' + String(requestId));
  }
  const absent = state(undefined);
  assert.equal(parseFrameMessage(absent).requestId, undefined);
});

test('buildCommand emits the exact envelope for every fixed command', () => {
  assert.deepEqual(buildCommand('setPlaying', 1, { playing: true }), {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'setPlaying',
    requestId: 1,
    playing: true
  });
  assert.deepEqual(Object.keys(buildCommand('setPlaying', 1, { playing: false })).sort(), [
    'playing',
    'protocol',
    'requestId',
    'type',
    'version'
  ]);
  assert.deepEqual(buildCommand('setTheme', 2, { theme: 'light' }), {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'setTheme',
    requestId: 2,
    theme: 'light'
  });
  assert.deepEqual(Object.keys(buildCommand('setTheme', 2, { theme: 'dark' })).sort(), [
    'protocol',
    'requestId',
    'theme',
    'type',
    'version'
  ]);
  assert.deepEqual(buildCommand('setPeriod', 3, { period: '5m' }), {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'setPeriod',
    requestId: 3,
    period: '5m'
  });
  assert.deepEqual(Object.keys(buildCommand('setPeriod', 3, { period: '1M' })).sort(), [
    'period',
    'protocol',
    'requestId',
    'type',
    'version'
  ]);
  assert.deepEqual(buildCommand('setSpeed', 4, { speed: '16x' }), {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'setSpeed',
    requestId: 4,
    speed: '16x'
  });
  assert.deepEqual(Object.keys(buildCommand('setSpeed', 4, { speed: '4x' })).sort(), [
    'protocol',
    'requestId',
    'speed',
    'type',
    'version'
  ]);
  assert.deepEqual(buildCommand('reset', 5), {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'reset',
    requestId: 5
  });
  assert.deepEqual(buildCommand('reset', 4294967295, {}), {
    protocol: 'klinegp-preview',
    version: 1,
    type: 'reset',
    requestId: 4294967295
  });
});

test('buildCommand does not mutate the caller payload', () => {
  const playing = { playing: true };
  Object.freeze(playing);
  buildCommand('setPlaying', 1, playing);
  assert.deepEqual(playing, { playing: true });

  const theme = { theme: 'light' };
  Object.freeze(theme);
  buildCommand('setTheme', 2, theme);
  assert.deepEqual(theme, { theme: 'light' });
});

test('buildCommand throws TypeError for programmer errors', () => {
  assert.throws(() => buildCommand('setVolume', 1, {}), TypeError);
  assert.throws(() => buildCommand('unknown', 1), TypeError);
  assert.throws(() => buildCommand('', 1), TypeError);

  for (const requestId of [0, -1, 1.5, '1', NaN, Infinity, 4294967296, true, null, undefined]) {
    assert.throws(
      () => buildCommand('reset', requestId),
      TypeError,
      'requestId ' + String(requestId)
    );
  }

  assert.throws(() => buildCommand('setPlaying', 1), TypeError);
  assert.throws(() => buildCommand('setPlaying', 1, {}), TypeError);
  assert.throws(() => buildCommand('setPlaying', 1, { playing: 'true' }), TypeError);
  assert.throws(() => buildCommand('setPlaying', 1, { playing: 1 }), TypeError);
  assert.throws(() => buildCommand('setPlaying', 1, { playing: true, extra: 1 }), TypeError);
  assert.throws(() => buildCommand('setTheme', 1, { theme: 'neon' }), TypeError);
  assert.throws(() => buildCommand('setTheme', 1, {}), TypeError);
  assert.throws(() => buildCommand('setTheme', 1, { theme: 'dark', extra: 1 }), TypeError);
  assert.throws(() => buildCommand('setPeriod', 1, { period: '2m' }), TypeError);
  assert.throws(() => buildCommand('setPeriod', 1, {}), TypeError);
  assert.throws(() => buildCommand('setSpeed', 1, { speed: '2x' }), TypeError);
  assert.throws(() => buildCommand('setSpeed', 1, {}), TypeError);
  assert.throws(() => buildCommand('reset', 1, { extra: 1 }), TypeError);
  assert.throws(() => buildCommand('reset', 1, { reset: true }), TypeError);
  assert.throws(() => buildCommand('reset', 1, null), TypeError);
  assert.throws(() => buildCommand('reset', 1, []), TypeError);
});

test('nextIn cycles through the fixed list and falls back to the first item', () => {
  assert.equal(nextIn(PERIODS, '1m'), '5m');
  assert.equal(nextIn(PERIODS, '5m'), '15m');
  assert.equal(nextIn(PERIODS, '15m'), '30m');
  assert.equal(nextIn(PERIODS, '30m'), '1h');
  assert.equal(nextIn(PERIODS, '1h'), '4h');
  assert.equal(nextIn(PERIODS, '4h'), '1d');
  assert.equal(nextIn(PERIODS, '1d'), '1w');
  assert.equal(nextIn(PERIODS, '1w'), '1M');
  assert.equal(nextIn(PERIODS, '1M'), '1m');
  assert.equal(nextIn(SPEEDS, '1x'), '4x');
  assert.equal(nextIn(SPEEDS, '4x'), '16x');
  assert.equal(nextIn(SPEEDS, '16x'), '1x');
  assert.equal(nextIn(PERIODS, 'unknown'), '1m');
  assert.equal(nextIn(PERIODS, ''), '1m');
  assert.equal(nextIn(SPEEDS, '2x'), '1x');
  assert.equal(nextIn(THEMES, 'dark'), 'light');
  assert.equal(nextIn(THEMES, 'light'), 'dark');
  assert.equal(nextIn(THEMES, 'neon'), 'dark');
});

test('parseTuiFrameMessage accepts strict snapshots, quit and error envelopes', () => {
  const base = { protocol: TUI_PROTOCOL, version: TUI_VERSION };
  assert.equal(TUI_PROTOCOL, 'klinegp-tui');
  assert.equal(TUI_VERSION, 1);
  assert.deepEqual(
    parseTuiFrameMessage({ ...base, type: 'ready', state: { ...READY_STATE } }),
    { type: 'ready', state: { ...READY_STATE } }
  );
  assert.deepEqual(
    parseTuiFrameMessage({
      ...base,
      type: 'state',
      state: { ...READY_STATE, playing: true, speed: '4x' }
    }),
    { type: 'state', state: { ...READY_STATE, playing: true, speed: '4x' } }
  );
  assert.deepEqual(
    parseTuiFrameMessage({
      ...base,
      type: 'state',
      requestId: 7,
      state: { ...READY_STATE, theme: 'light', period: '1M' }
    }),
    {
      type: 'state',
      requestId: 7,
      state: { ...READY_STATE, theme: 'light', period: '1M' }
    }
  );
  assert.deepEqual(parseTuiFrameMessage({ ...base, type: 'quit' }), { type: 'quit' });
  assert.deepEqual(
    parseTuiFrameMessage({
      ...base,
      type: 'error',
      code: 'network',
      message: 'The bundle failed to load'
    }),
    { type: 'error', code: 'network', message: 'The bundle failed to load' }
  );
  for (const code of ['wasm', 'network', 'boot', 'timeout']) {
    assert.equal(parseTuiFrameMessage({ ...base, type: 'error', code, message: 'x' })?.code, code);
  }

  assert.equal(parseTuiFrameMessage(null), null);
  assert.equal(parseTuiFrameMessage('ready'), null);
  assert.equal(parseTuiFrameMessage({ ...base, type: 'ready' }), null);
  assert.equal(
    parseTuiFrameMessage({ ...base, type: 'state', requestId: 0, state: { ...READY_STATE } }),
    null
  );
  assert.equal(
    parseTuiFrameMessage({ ...base, type: 'state', requestId: 7 }),
    null
  );
  assert.equal(
    parseTuiFrameMessage({ ...base, type: 'state', state: { ...READY_STATE, extra: 1 } }),
    null
  );
  assert.equal(parseTuiFrameMessage({ ...base, type: 'state', state: {} }), null);
  assert.equal(parseTuiFrameMessage({ ...base, type: 'ready', extra: 1 }), null);
  assert.equal(parseTuiFrameMessage({ protocol: 'klinegp-preview', version: 1, type: 'ready' }), null);
  assert.equal(parseTuiFrameMessage({ ...base, version: 2, type: 'ready' }), null);
  assert.equal(
    parseTuiFrameMessage({ ...base, type: 'error', code: 'graphics', message: 'x' }),
    null
  );
  assert.equal(parseTuiFrameMessage({ ...base, type: 'error', code: 'boot', message: '' }), null);
  assert.equal(
    parseTuiFrameMessage({ ...base, type: 'error', code: 'boot', message: 'x'.repeat(501) }),
    null
  );
  assert.equal(
    parseTuiFrameMessage({ ...base, type: 'error', code: 'boot', message: 'x', extra: 1 }),
    null
  );
});

test('buildTuiCommand emits the TUI protocol envelope and validates payloads', () => {
  assert.deepEqual(buildTuiCommand('setPlaying', 1, { playing: true }), {
    protocol: 'klinegp-tui',
    version: 1,
    type: 'setPlaying',
    requestId: 1,
    playing: true
  });
  assert.deepEqual(buildTuiCommand('setTheme', 2, { theme: 'light' }), {
    protocol: 'klinegp-tui',
    version: 1,
    type: 'setTheme',
    requestId: 2,
    theme: 'light'
  });
  assert.deepEqual(buildTuiCommand('setPeriod', 3, { period: '1M' }), {
    protocol: 'klinegp-tui',
    version: 1,
    type: 'setPeriod',
    requestId: 3,
    period: '1M'
  });
  assert.deepEqual(buildTuiCommand('setSpeed', 4, { speed: '16x' }), {
    protocol: 'klinegp-tui',
    version: 1,
    type: 'setSpeed',
    requestId: 4,
    speed: '16x'
  });
  assert.deepEqual(buildTuiCommand('reset', 5), {
    protocol: 'klinegp-tui',
    version: 1,
    type: 'reset',
    requestId: 5
  });
  for (const requestId of [0, -1, 1.5, '1', NaN, Infinity, 4294967296, true, null, undefined]) {
    assert.throws(() => buildTuiCommand('reset', requestId), TypeError);
  }
  assert.throws(() => buildTuiCommand('setPlaying', 1, { playing: 1 }), TypeError);
  assert.throws(() => buildTuiCommand('setTheme', 1, { theme: 'neon' }), TypeError);
  assert.throws(() => buildTuiCommand('setPeriod', 1, { period: '2m' }), TypeError);
  assert.throws(() => buildTuiCommand('setSpeed', 1, { speed: '2x' }), TypeError);
  assert.throws(() => buildTuiCommand('reset', 1, { extra: true }), TypeError);
  assert.throws(() => buildTuiCommand('unknown', 1), TypeError);
});
