/**
 * Pure host/iframe preview protocol helpers.
 *
 * This module is intentionally framework-free, Web-standard JavaScript so it
 * can run in VitePress SSR, in the browser and in node:test. It never imports
 * Vue or touches window/document.
 *
 * Incoming objects may come from another realm (postMessage structured clone
 * produces objects with that realm's prototypes), so every check below uses
 * realm-independent operations: typeof, Array.isArray, Object.keys and
 * Object.prototype.hasOwnProperty.call. No instanceof or prototype identity
 * comparisons are allowed.
 */

export const PROTOCOL = 'klinegp-preview';
export const VERSION = 1;
export const TUI_PROTOCOL = 'klinegp-tui';
export const TUI_VERSION = 1;
export const ERROR_CODES = Object.freeze(['graphics', 'wasm', 'network', 'boot']);
export const TUI_ERROR_CODES = Object.freeze(['wasm', 'network', 'boot', 'timeout']);

export const THEMES = Object.freeze(['dark', 'light']);
export const PERIODS = Object.freeze([
  '1m',
  '5m',
  '15m',
  '30m',
  '1h',
  '4h',
  '1d',
  '1w',
  '1M'
]);
export const SPEEDS = Object.freeze(['1x', '4x', '16x']);

const SNAPSHOT_KEYS = ['playing', 'theme', 'period', 'speed'];
const READY_KEYS = ['protocol', 'version', 'type', 'state'];
const STATE_KEYS = ['protocol', 'version', 'type', 'state'];
const STATE_WITH_REQUEST_KEYS = ['protocol', 'version', 'type', 'requestId', 'state'];
const ERROR_KEYS = ['protocol', 'version', 'type', 'code', 'message'];
const MAX_ERROR_MESSAGE_LENGTH = 500;

const MAX_REQUEST_ID = 4294967295;
const TUI_QUIT_KEYS = ['protocol', 'version', 'type'];
const TUI_ERROR_KEYS = ['protocol', 'version', 'type', 'code', 'message'];

function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function hasExactKeys(object, expectedKeys) {
  const keys = Object.keys(object);
  if (keys.length !== expectedKeys.length) return false;
  for (const key of expectedKeys) {
    if (!Object.prototype.hasOwnProperty.call(object, key)) return false;
  }
  return true;
}

function isValidRequestId(value) {
  return (
    typeof value === 'number' &&
    Number.isSafeInteger(value) &&
    value >= 1 &&
    value <= MAX_REQUEST_ID
  );
}

function parseSnapshot(state) {
  if (!isRecord(state)) return null;
  if (!hasExactKeys(state, SNAPSHOT_KEYS)) return null;
  if (typeof state.playing !== 'boolean') return null;
  if (!THEMES.includes(state.theme)) return null;
  if (!PERIODS.includes(state.period)) return null;
  if (!SPEEDS.includes(state.speed)) return null;

  // Copy only the four allowed fields into a fresh object. The caller's input
  // can never alias or leak extra properties into host state.
  return {
    playing: state.playing,
    theme: state.theme,
    period: state.period,
    speed: state.speed
  };
}

/**
 * Validate an incoming iframe message.
 *
 * @param {unknown} data structured-cloned message payload
 * @returns {{type: 'ready', state: object} | {type: 'state', state: object, requestId?: number} | {type: 'error', code: string, message: string} | null}
 */
export function parseFrameMessage(data) {
  if (!isRecord(data)) return null;
  if (data.protocol !== PROTOCOL || data.version !== VERSION) return null;

  if (data.type === 'ready') {
    if (!hasExactKeys(data, READY_KEYS)) return null;
    const state = parseSnapshot(data.state);
    if (!state) return null;
    return { type: 'ready', state };
  }

  if (data.type === 'state') {
    const withRequestId = Object.prototype.hasOwnProperty.call(data, 'requestId');
    if (!hasExactKeys(data, withRequestId ? STATE_WITH_REQUEST_KEYS : STATE_KEYS)) return null;
    const state = parseSnapshot(data.state);
    if (!state) return null;
    if (!withRequestId) return { type: 'state', state };
    if (!isValidRequestId(data.requestId)) return null;
    return { type: 'state', requestId: data.requestId, state };
  }

  // Preview documents report fatal startup failures before (or after) ready so
  // the host can leave the loading state without waiting for its own timeout.
  // The message is diagnostic only; the host never renders it as HTML.
  if (data.type === 'error') {
    if (!hasExactKeys(data, ERROR_KEYS)) return null;
    if (!ERROR_CODES.includes(data.code)) return null;
    if (typeof data.message !== 'string' || data.message.length === 0) return null;
    if (data.message.length > MAX_ERROR_MESSAGE_LENGTH) return null;
    return { type: 'error', code: data.code, message: data.message };
  }

  return null;
}

/**
 * Validate a message from the browser TUI page. This is a deliberately small
 * protocol: the page owns its keyboard and tick loops, while the host sends
 * the same four-field target commands as the GPUI preview and receives the
 * authoritative state snapshot after each command.
 *
 * @param {unknown} data structured-cloned message payload
 * @returns {{type: 'ready', state: object} | {type: 'state', state: object, requestId?: number} | {type: 'quit'} | {type: 'error', code: string, message: string} | null}
 */
export function parseTuiFrameMessage(data) {
  if (!isRecord(data)) return null;
  if (data.protocol !== TUI_PROTOCOL || data.version !== TUI_VERSION) return null;

  if (data.type === 'ready') {
    if (!hasExactKeys(data, READY_KEYS)) return null;
    const state = parseSnapshot(data.state);
    if (!state) return null;
    return { type: 'ready', state };
  }

  if (data.type === 'state') {
    const withRequestId = Object.prototype.hasOwnProperty.call(data, 'requestId');
    if (!hasExactKeys(data, withRequestId ? STATE_WITH_REQUEST_KEYS : STATE_KEYS)) return null;
    const state = parseSnapshot(data.state);
    if (!state) return null;
    if (!withRequestId) return { type: 'state', state };
    if (!isValidRequestId(data.requestId)) return null;
    return { type: 'state', requestId: data.requestId, state };
  }

  if (data.type === 'quit') {
    if (!hasExactKeys(data, TUI_QUIT_KEYS)) return null;
    return { type: 'quit' };
  }

  if (data.type === 'error') {
    if (!hasExactKeys(data, TUI_ERROR_KEYS)) return null;
    if (!TUI_ERROR_CODES.includes(data.code)) return null;
    if (typeof data.message !== 'string' || data.message.length === 0) return null;
    if (data.message.length > MAX_ERROR_MESSAGE_LENGTH) return null;
    return { type: 'error', code: data.code, message: data.message };
  }

  return null;
}

function requireExactPayload(payload, expectedKeys) {
  if (!isRecord(payload)) {
    throw new TypeError('Command payload must be an object');
  }
  if (!hasExactKeys(payload, expectedKeys)) {
    throw new TypeError('Command payload must have exactly: ' + expectedKeys.join(', '));
  }
}

/**
 * Build a host -> iframe command envelope. Invalid programmer input is a
 * TypeError; incoming invalid data is handled as null by parseFrameMessage.
 */
export function buildCommand(type, requestId, payload = {}) {
  return buildEnvelope(PROTOCOL, VERSION, type, requestId, payload);
}

/**
 * Build a host -> TUI iframe command using the same target-value schema as
 * the GPUI preview, under the distinct `klinegp-tui` protocol.
 */
export function buildTuiCommand(type, requestId, payload = {}) {
  return buildEnvelope(TUI_PROTOCOL, TUI_VERSION, type, requestId, payload);
}

function buildEnvelope(protocol, version, type, requestId, payload) {
  if (!isValidRequestId(requestId)) {
    throw new TypeError('requestId must be a positive integer up to 4294967295');
  }

  const command = { protocol, version, type, requestId };

  switch (type) {
    case 'setPlaying':
      requireExactPayload(payload, ['playing']);
      if (typeof payload.playing !== 'boolean') {
        throw new TypeError('playing must be a boolean');
      }
      command.playing = payload.playing;
      break;
    case 'setTheme':
      requireExactPayload(payload, ['theme']);
      if (!THEMES.includes(payload.theme)) {
        throw new TypeError('theme must be dark or light');
      }
      command.theme = payload.theme;
      break;
    case 'setPeriod':
      requireExactPayload(payload, ['period']);
      if (!PERIODS.includes(payload.period)) {
        throw new TypeError('period must be one of the supported period ids');
      }
      command.period = payload.period;
      break;
    case 'setSpeed':
      requireExactPayload(payload, ['speed']);
      if (!SPEEDS.includes(payload.speed)) {
        throw new TypeError('speed must be one of the supported speed ids');
      }
      command.speed = payload.speed;
      break;
    case 'reset':
      requireExactPayload(payload, []);
      break;
    default:
      throw new TypeError('Unknown preview command type');
  }

  return command;
}

/**
 * Return the next value in a fixed ordered list, wrapping at the end. An
 * unknown current value falls back to the first list item.
 */
export function nextIn(list, current) {
  if (!Array.isArray(list) || list.length === 0) return undefined;
  const index = list.indexOf(current);
  if (index === -1) return list[0];
  return list[(index + 1) % list.length];
}
