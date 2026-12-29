<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { withBase } from 'vitepress';
import {
  PERIODS,
  SPEEDS,
  buildCommand,
  buildTuiCommand,
  nextIn,
  parseFrameMessage,
  parseTuiFrameMessage
} from '../lib/previewProtocol.mjs';
import { UI } from '../i18n/index.mjs';

type Phase = 'off' | 'loading' | 'live' | 'unavailable';
type Mode = 'gpui' | 'tui';
type ThemeId = 'dark' | 'light';
type Snapshot = { playing: boolean; theme: ThemeId; period: string; speed: string };
type PendingCommand = { id: number; timer: ReturnType<typeof setTimeout> };
type FrameMessage = NonNullable<ReturnType<typeof parseFrameMessage>>;
type TuiFrameMessage = NonNullable<ReturnType<typeof parseTuiFrameMessage>>;

const FRAME_WIDTH = 1280;
// The first load fetches the multi-megabyte WASM bundle. Mobile browsers and
// in-app WebViews can be much slower than desktop, so leave enough room for
// the download and compilation; fatal errors are reported by the preview
// document and fail immediately instead of waiting for this deadline.
const STARTUP_TIMEOUT_MS = 60_000;
const COMMAND_TIMEOUT_MS = 2_000;
const FLIP_SWITCH_MS = 840;
const DESKTOP_LAYOUT_MEDIA = '(min-width: 960px) and (pointer: fine)';

type LocaleCode = 'en' | 'zh' | 'ja' | 'ko' | 'de' | 'fr' | 'es' | 'pt-br';

const props = defineProps<{ locale: LocaleCode }>();

const phase = ref<Phase>('off');
const mode = ref<Mode>('gpui');
const showModes = ref(false);
const switching = ref(false);
const errorCode = ref<string | null>(null);
const canEmbed = ref(false);
const desktopLayout = ref(false);
const terminalRef = ref<HTMLElement | null>(null);
const chassisRef = ref<HTMLElement | null>(null);
const snapshot = ref<Snapshot | null>(null);
const pending = ref<PendingCommand | null>(null);
const scale = ref(1);
const frameRef = ref<HTMLIFrameElement | null>(null);
const screenRef = ref<HTMLElement | null>(null);

// Plain, non-reactive session bookkeeping. Timers capture these values so a
// stale timer or an old iframe can never alter a newer session.
let session = 0;
let requestId = 0;
let switchGeneration = 0;
let flipAnimations: Animation[] = [];
let gotReady = false;
let startupTimer: ReturnType<typeof setTimeout> | undefined;
let mediaQuery: MediaQueryList | null = null;
let resizeObserver: ResizeObserver | null = null;

const copy = computed(() => UI[props.locale].terminal);
// The embedded WASM preview and full Demo currently ship EN/ZH only.
const embedLang = computed(() => (props.locale === 'zh' ? 'zh' : 'en'));

const isTui = computed(() => mode.value === 'tui');
const fullDemoHref = computed(() => withBase(isTui.value ? '/preview-tui/' : '/preview-web/'));
const posterSrc = computed(() =>
  withBase(isTui.value ? '/deep-tape-tui-poster.png' : '/deep-tape-poster.png')
);
const frameSrc = computed(() =>
  isTui.value
    ? withBase('/preview-tui/') + '?embed=1'
    : withBase('/preview-web/') + '?embed=1&lang=' + embedLang.value
);
const frameTitle = computed(() =>
  isTui.value ? copy.value.tuiFrameTitle : copy.value.frameTitle
);
const posterAlt = computed(() =>
  isTui.value ? copy.value.tuiPosterAlt : copy.value.posterAlt
);
const fullDemoLabel = computed(() =>
  isTui.value ? copy.value.tuiFullDemo : copy.value.fullDemo
);
const fullDemoAria = computed(() =>
  isTui.value ? copy.value.tuiFullDemoAria : copy.value.fullDemoAria
);
const fullDemoTouchLabel = computed(() =>
  isTui.value ? copy.value.tuiFullDemo : copy.value.fullDemoTouch
);
const fullDemoTouchAria = computed(() =>
  isTui.value ? copy.value.tuiFullDemoAria : copy.value.fullDemoTouchAria
);
const stageLeft = computed(() =>
  isTui.value ? copy.value.tuiStageLeft : copy.value.stageLeft
);
const stageRight = computed(() =>
  isTui.value ? copy.value.tuiStageRight : copy.value.stageRight
);
const railLeft = computed(() =>
  isTui.value ? copy.value.tuiRailLeft : copy.value.railLeft
);
const launchLabel = computed(() =>
  isTui.value ? copy.value.tuiLaunch : copy.value.launch
);
const launchHint = computed(() =>
  isTui.value ? copy.value.tuiLaunchHint : copy.value.launchHint
);
const launchTouchLabel = computed(() =>
  isTui.value ? copy.value.tuiLaunch : copy.value.launchTouch
);
const launchTouchHint = computed(() =>
  isTui.value ? copy.value.tuiLaunchHint : copy.value.launchHintTouch
);

const isLive = computed(() => phase.value === 'live');
const isPlaying = computed(() => snapshot.value?.playing === true);
const isLightTheme = computed(() => snapshot.value?.theme === 'light');
const controlsDisabled = computed(() => phase.value !== 'live' || pending.value !== null);

const statusText = computed(() => {
  if (phase.value === 'live') {
    return snapshot.value?.playing ? copy.value.livePlaying : copy.value.paused;
  }
  if (phase.value === 'loading') return copy.value.loading;
  if (phase.value === 'unavailable') return copy.value.unavailable;
  return copy.value.standby;
});

function formatSpeed(speed: string) {
  return speed.replace(/x$/, '×');
}

const metaText = computed(() => {
  const current = snapshot.value;
  if (phase.value !== 'live' || !current) return copy.value.notLoaded;
  const theme = current.theme === 'light' ? copy.value.themeLight : copy.value.themeDark;
  return `KLINE-DEMO · ${current.period} · ${formatSpeed(current.speed)} · ${theme}`;
});

const displayPeriod = computed(() =>
  phase.value === 'live' && snapshot.value ? snapshot.value.period : '—'
);
const displaySpeed = computed(() =>
  phase.value === 'live' && snapshot.value ? formatSpeed(snapshot.value.speed) : '—'
);

const stateTone = computed(() => {
  if (phase.value === 'unavailable') return 'error';
  if (phase.value === 'loading') return 'loading';
  if (phase.value === 'live') {
    return snapshot.value?.playing ? 'playing' : 'paused';
  }
  return 'standby';
});

const telemetryText = computed(() => statusText.value + ' — ' + metaText.value);

const noteText = computed(() => {
  if (phase.value === 'live') {
    if (isTui.value) return copy.value.tuiNoteLive;
    return snapshot.value?.playing ? copy.value.notePlaying : copy.value.notePaused;
  }
  if (phase.value === 'loading') return copy.value.noteLoading;
  if (phase.value === 'unavailable') return copy.value.noteUnavailable;
  return isTui.value ? copy.value.tuiNoteOff : copy.value.noteOff;
});

const unavailableHint = computed(() => {
  switch (errorCode.value) {
    case 'graphics':
      return copy.value.unavailableGraphics;
    case 'wasm':
      return copy.value.unavailableWasm;
    case 'network':
      return copy.value.unavailableNetwork;
    case 'timeout':
      return copy.value.unavailableTimeout;
    default:
      return copy.value.unavailableHint;
  }
});

const powerAria = computed(() => {
  if (phase.value === 'loading') return copy.value.powerAriaLoading;
  if (phase.value === 'live') return copy.value.powerAriaLive;
  if (phase.value === 'unavailable') return copy.value.powerAriaUnavailable;
  return copy.value.powerAriaOff;
});

const playAria = computed(() => (isPlaying.value ? copy.value.pauseAria : copy.value.playAria));
const playCaption = computed(() =>
  isPlaying.value ? copy.value.pauseAction : copy.value.playAction
);

const themeAria = computed(() => {
  if (phase.value !== 'live' || !snapshot.value) return copy.value.themeAriaIdle;
  return snapshot.value.theme === 'light'
    ? copy.value.themeAriaToDark
    : copy.value.themeAriaToLight;
});

const timeAria = computed(() => {
  if (phase.value !== 'live' || !snapshot.value) return copy.value.timeAriaIdle;
  return copy.value.timeAriaLive(
    snapshot.value.period,
    nextIn(PERIODS, snapshot.value.period)
  );
});

const speedAria = computed(() => {
  if (phase.value !== 'live' || !snapshot.value) return copy.value.speedAriaIdle;
  return copy.value.speedAriaLive(
    formatSpeed(snapshot.value.speed),
    formatSpeed(nextIn(SPEEDS, snapshot.value.speed))
  );
});

function clearStartupTimer() {
  if (startupTimer !== undefined) {
    clearTimeout(startupTimer);
    startupTimer = undefined;
  }
}

function clearPending() {
  const current = pending.value;
  if (!current) return;
  clearTimeout(current.timer);
  pending.value = null;
}

function applyScreenWidth(width: number) {
  if (!Number.isFinite(width) || width <= 0) return;
  scale.value = width / FRAME_WIDTH;
}

function measureScreen() {
  const screen = screenRef.value;
  if (screen) applyScreenWidth(screen.clientWidth);
}

function start() {
  if (!canEmbed.value) return;
  if (phase.value !== 'off' && phase.value !== 'unavailable') return;

  clearStartupTimer();
  clearPending();
  session += 1;
  requestId = 0;
  gotReady = false;
  snapshot.value = null;
  errorCode.value = null;
  phase.value = 'loading';

  const thisSession = session;
  startupTimer = setTimeout(() => {
    if (thisSession !== session || phase.value !== 'loading') return;
    startupTimer = undefined;
    fail('timeout');
  }, STARTUP_TIMEOUT_MS);
}

function shutdown() {
  clearStartupTimer();
  clearPending();
  session += 1;
  requestId = 0;
  gotReady = false;
  snapshot.value = null;
  errorCode.value = null;
  phase.value = 'off';
}

function fail(code = 'unknown') {
  clearStartupTimer();
  clearPending();
  session += 1;
  requestId = 0;
  gotReady = false;
  snapshot.value = null;
  errorCode.value = code;
  phase.value = 'unavailable';
}

function postHostCommand(type: string, payload: Record<string, unknown> = {}) {
  if (pending.value !== null) return false;

  const id = requestId + 1;
  let command: Record<string, unknown>;
  try {
    command = isTui.value
      ? buildTuiCommand(type, id, payload)
      : buildCommand(type, id, payload);
  } catch {
    fail('command-invalid');
    return false;
  }
  requestId = id;

  const thisSession = session;
  const timer = setTimeout(() => {
    if (thisSession !== session) return;
    if (pending.value?.id !== id) return;
    fail('command-timeout');
  }, COMMAND_TIMEOUT_MS);
  pending.value = { id, timer };

  const target = frameRef.value?.contentWindow;
  try {
    if (!target) throw new Error('preview frame is unavailable');
    target.postMessage(command, window.location.origin);
  } catch {
    fail('command-failed');
    return false;
  }
  return true;
}

function focusTuiFrame() {
  if (!isTui.value) return;
  void nextTick(() => {
    if (desktopLayout.value) frameRef.value?.focus();
  });
}

function markLive(state: Snapshot) {
  snapshot.value = state;
  phase.value = 'live';
  focusTuiFrame();
}

function handleLoadingMessage(message: FrameMessage | TuiFrameMessage) {
  if (message.type === 'quit') return;
  if (message.type === 'error') {
    console.warn('[KLineGP preview] startup failed:', message.code, message.message);
    fail(message.code);
    return;
  }

  if (message.type === 'ready') {
    if (gotReady) return;
    gotReady = true;
    clearStartupTimer();
    snapshot.value = message.state;
    if (message.state.playing) {
      markLive(message.state);
    } else {
      // The real app booted paused. Ask it to play once and wait for the
      // matching authoritative reply before exposing the iframe as live.
      postHostCommand('setPlaying', { playing: true });
    }
    return;
  }

  // Only the reply to the handshake request is accepted while loading.
  if (!gotReady) return;
  const currentPending = pending.value;
  if (!currentPending) return;
  if (message.requestId !== currentPending.id) return;
  clearPending();
  markLive(message.state);
}

function handleLiveMessage(message: FrameMessage | TuiFrameMessage) {
  if (message.type === 'quit') {
    shutdown();
    return;
  }
  if (message.type === 'error') {
    console.warn('[KLineGP preview] live session failed:', message.code, message.message);
    fail(message.code);
    return;
  }
  if (message.type !== 'state') return;
  const currentPending = pending.value;

  if (message.requestId !== undefined) {
    // A correlated reply is accepted only for the one pending command.
    if (!currentPending || message.requestId !== currentPending.id) return;
    clearPending();
    snapshot.value = message.state;
    return;
  }

  // Unsolicited state updates the readout but never confirms a pending command.
  snapshot.value = message.state;
}

function onFrameMessage(event: MessageEvent) {
  if (event.origin !== window.location.origin) return;
  if (phase.value !== 'loading' && phase.value !== 'live') return;
  const frameWindow = frameRef.value?.contentWindow;
  if (!frameWindow || event.source !== frameWindow) return;

  if (isTui.value) {
    const tuiMessage = parseTuiFrameMessage(event.data);
    if (!tuiMessage) return;
    if (phase.value === 'loading') {
      handleLoadingMessage(tuiMessage);
    } else {
      handleLiveMessage(tuiMessage);
    }
    return;
  }

  const message = parseFrameMessage(event.data);
  if (!message) return;

  if (phase.value === 'loading') {
    handleLoadingMessage(message);
  } else {
    handleLiveMessage(message);
  }
}

function canSendLiveCommand() {
  return (
    canEmbed.value &&
    phase.value === 'live' &&
    pending.value === null &&
    snapshot.value !== null
  );
}

function togglePlay() {
  if (!canSendLiveCommand() || !snapshot.value) return;
  postHostCommand('setPlaying', { playing: !snapshot.value.playing });
}

function cycleTheme() {
  if (!canSendLiveCommand() || !snapshot.value) return;
  postHostCommand('setTheme', {
    theme: snapshot.value.theme === 'dark' ? 'light' : 'dark'
  });
}

function cyclePeriod() {
  if (!canSendLiveCommand() || !snapshot.value) return;
  postHostCommand('setPeriod', {
    period: nextIn(PERIODS, snapshot.value.period)
  });
}

function cycleSpeed() {
  if (!canSendLiveCommand() || !snapshot.value) return;
  postHostCommand('setSpeed', {
    speed: nextIn(SPEEDS, snapshot.value.speed)
  });
}

function resetPreview() {
  if (!canSendLiveCommand()) return;
  postHostCommand('reset');
}

function commitSwitch(next: Mode, resume: boolean) {
  shutdown();
  mode.value = next;
  if (resume) {
    void nextTick(() => start());
  }
}

function cancelFlip() {
  for (const animation of flipAnimations) {
    try {
      animation.cancel();
    } catch {
      // The animation may already have finished and been removed.
    }
  }
  flipAnimations = [];
}

async function switchMode(next: Mode) {
  if (!showModes.value || next === mode.value || switching.value) return;
  const resume = phase.value === 'live' || phase.value === 'loading';
  const root = terminalRef.value;
  const chassis = chassisRef.value;
  const reduceMotion =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (!root || !chassis || reduceMotion || typeof chassis.animate !== 'function') {
    commitSwitch(next, resume);
    return;
  }

  const generation = ++switchGeneration;
  switching.value = true;
  let committed = false;
  try {
    root.style.setProperty('--mt-flip-duration', FLIP_SWITCH_MS + 'ms');
    await nextTick();
    if (generation !== switchGeneration || !chassisRef.value) return;
    const outgoing = chassisRef.value.animate(
      [
        { transform: 'perspective(1500px) rotateY(0deg) scale(1)', filter: 'brightness(1)' },
        {
          transform: 'perspective(1500px) rotateY(90deg) scale(0.94)',
          filter: 'brightness(0.42)'
        }
      ],
      {
        duration: FLIP_SWITCH_MS / 2,
        easing: 'cubic-bezier(0.55, 0.05, 0.85, 0.4)',
        fill: 'forwards'
      }
    );
    flipAnimations.push(outgoing);
    await outgoing.finished;
    if (generation !== switchGeneration) return;
    outgoing.cancel();
    // The chassis is edge-on here: swap renderers while nothing is visible.
    chassisRef.value.style.transform = 'perspective(1500px) rotateY(-90deg) scale(0.94)';
    chassisRef.value.style.filter = 'brightness(0.42)';
    commitSwitch(next, resume);
    committed = true;
    await nextTick();
    if (generation !== switchGeneration || !chassisRef.value) return;
    const incoming = chassisRef.value.animate(
      [
        {
          transform: 'perspective(1500px) rotateY(-90deg) scale(0.94)',
          filter: 'brightness(0.42)'
        },
        { transform: 'perspective(1500px) rotateY(0deg) scale(1)', filter: 'brightness(1)' }
      ],
      {
        duration: FLIP_SWITCH_MS / 2,
        easing: 'cubic-bezier(0.12, 0.55, 0.2, 1)',
        fill: 'forwards'
      }
    );
    flipAnimations.push(incoming);
    await incoming.finished;
    if (generation !== switchGeneration) return;
    incoming.cancel();
  } catch {
    if (generation === switchGeneration && !committed) commitSwitch(next, resume);
  } finally {
    if (generation === switchGeneration) {
      cancelFlip();
      if (terminalRef.value) terminalRef.value.style.removeProperty('--mt-flip-duration');
      if (chassisRef.value) {
        chassisRef.value.style.removeProperty('transform');
        chassisRef.value.style.removeProperty('filter');
      }
      switching.value = false;
    }
  }
}

function onPower() {
  if (phase.value === 'off') {
    start();
  } else {
    // loading cancels, live shuts down and unavailable clears its error.
    shutdown();
  }
}

function primaryControlId() {
  if (phase.value === 'live') return 'terminal-play';
  if (phase.value === 'off') return 'terminal-launch';
  if (phase.value === 'unavailable') return 'terminal-retry';
  return desktopLayout.value ? 'terminal-power' : 'terminal-cancel';
}

function handleLayoutChange(event: MediaQueryListEvent) {
  const next = event.matches;
  if (next === desktopLayout.value) return;
  const root = terminalRef.value;
  const focusWasInTerminal = Boolean(
    root && document.activeElement && root.contains(document.activeElement)
  );
  desktopLayout.value = next;
  if (!focusWasInTerminal) return;
  void nextTick(() => {
    const target = root?.querySelector<HTMLElement>('#' + primaryControlId());
    target?.focus();
  });
}

onMounted(() => {
  window.addEventListener('message', onFrameMessage);

  const params = new URLSearchParams(window.location.search);
  if (params.get('mode') === 'tui') mode.value = 'tui';
  // Reveal the GPUI/TUI switch after hydration so the server-rendered page
  // without JavaScript keeps only the static poster and launch anchor.
  showModes.value = true;

  mediaQuery = window.matchMedia(DESKTOP_LAYOUT_MEDIA);
  desktopLayout.value = mediaQuery.matches;
  canEmbed.value = true;
  if (mediaQuery.addEventListener) {
    mediaQuery.addEventListener('change', handleLayoutChange);
  }

  measureScreen();
  if (typeof ResizeObserver !== 'undefined') {
    resizeObserver = new ResizeObserver((entries) => {
      const entry = entries[0];
      const width = entry?.contentRect?.width ?? screenRef.value?.clientWidth ?? 0;
      applyScreenWidth(width);
    });
    if (screenRef.value) resizeObserver.observe(screenRef.value);
  }
});

watch(
  () => props.locale,
  () => {
    // A language switch is a new preview document; never keep the old one.
    shutdown();
  }
);

onBeforeUnmount(() => {
  window.removeEventListener('message', onFrameMessage);
  switchGeneration += 1;
  cancelFlip();
  switching.value = false;
  if (mediaQuery && mediaQuery.removeEventListener) {
    mediaQuery.removeEventListener('change', handleLayoutChange);
  }
  mediaQuery = null;
  resizeObserver?.disconnect();
  resizeObserver = null;
  clearStartupTimer();
  clearPending();
  session += 1;
  requestId = 0;
  gotReady = false;
  snapshot.value = null;
});
</script>

<template>
  <section
    id="market-terminal"
    ref="terminalRef"
    class="market-terminal"
    :data-phase="phase"
    :data-mode="mode"
    :data-error-code="errorCode || undefined"
    :data-can-embed="canEmbed ? 'true' : 'false'"
    :data-layout="canEmbed ? (desktopLayout ? 'desktop' : 'touch') : undefined"
    :data-switching="switching ? 'true' : undefined"
    :aria-label="copy.terminalAria"
    :aria-busy="phase === 'loading' ? 'true' : undefined"
  >
    <svg class="mt-sprite" aria-hidden="true" focusable="false" width="0" height="0">
      <defs>
        <symbol id="mt-icon-power" viewBox="0 0 24 24">
          <path d="M12 3v9" />
          <path d="M7.2 6.3a7 7 0 1 0 9.6 0" />
        </symbol>
        <symbol id="mt-icon-play" viewBox="0 0 24 24">
          <path d="M8 5.2 18.4 12 8 18.8Z" fill="currentColor" stroke="none" />
        </symbol>
        <symbol id="mt-icon-pause" viewBox="0 0 24 24">
          <rect x="7" y="5" width="3.4" height="14" rx="1" fill="currentColor" stroke="none" />
          <rect x="13.6" y="5" width="3.4" height="14" rx="1" fill="currentColor" stroke="none" />
        </symbol>
        <symbol id="mt-icon-sun" viewBox="0 0 24 24">
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M19.1 4.9l-1.4 1.4M6.3 17.7l-1.4 1.4" />
        </symbol>
        <symbol id="mt-icon-moon" viewBox="0 0 24 24">
          <path d="M20.5 14.2A8.5 8.5 0 0 1 9.8 3.5a8.5 8.5 0 1 0 10.7 10.7Z" />
        </symbol>
        <symbol id="mt-icon-reset" viewBox="0 0 24 24">
          <path d="M3.5 4v5h5" />
          <path d="M4.2 9a8 8 0 1 1 2.1 8.3" />
        </symbol>
        <symbol id="mt-icon-arrow" viewBox="0 0 24 24">
          <path d="M7 17 17 7" />
          <path d="M8 7h9v9" />
        </symbol>
      </defs>
    </svg>

    <div v-if="showModes" class="mt-modebar">
      <span class="mt-modebar__label">{{ copy.modeLabel }}</span>
      <div
        class="mt-mode-switch"
        role="group"
        :aria-label="copy.modeAria"
        :aria-busy="switching ? 'true' : undefined"
      >
        <button
          id="terminal-mode-gpui"
          type="button"
          class="mt-mode-switch__btn"
          :class="{ 'is-active': mode === 'gpui' }"
          :aria-pressed="mode === 'gpui'"
          @click="switchMode('gpui')"
        >GPUI</button>
        <button
          id="terminal-mode-tui"
          type="button"
          class="mt-mode-switch__btn"
          :class="{ 'is-active': mode === 'tui' }"
          :aria-pressed="mode === 'tui'"
          @click="switchMode('tui')"
        >TUI</button>
      </div>
    </div>

    <div class="mt-topline">
      <span class="mt-topline__left">{{ stageLeft }}</span>
      <span class="mt-topline__right">{{ stageRight }}</span>
    </div>

    <div class="mt-chassis" ref="chassisRef">
      <div class="mt-rail">
        <div class="mt-rail__left">
          <span class="mt-pulse" aria-hidden="true"></span>
          <span class="mt-rail__brand">KLINE</span>
          <span class="mt-rail__sep" aria-hidden="true">/</span>
          <span class="mt-rail__descriptor">{{ railLeft }}</span>
        </div>
        <div class="mt-rail__right">
          <span class="mt-rail__runtime"><b>RUST</b> → WASM</span>
          <span class="mt-rail__dimensions">1280 × 596</span>
        </div>
      </div>

      <div class="mt-screen" ref="screenRef">
        <img
          class="mt-poster"
          :src="posterSrc"
          width="1280"
          height="596"
          :alt="posterAlt"
          :aria-hidden="phase === 'live' ? 'true' : undefined"
          loading="eager"
          decoding="async"
          fetchpriority="high"
        />
        <iframe
          v-if="canEmbed && (phase === 'loading' || phase === 'live')"
          :key="mode"
          id="preview-frame"
          ref="frameRef"
          class="mt-frame"
          :class="{ 'mt-frame--live': phase === 'live' }"
          :src="frameSrc"
          :title="frameTitle"
          :style="{ transform: 'scale(' + scale + ')' }"
          :tabindex="desktopLayout && phase === 'live' ? 0 : -1"
          :aria-hidden="desktopLayout && phase === 'live' ? undefined : 'true'"
          :inert="!(desktopLayout && phase === 'live')"
        ></iframe>
        <div v-if="!canEmbed || phase !== 'live'" class="mt-gate" :data-mode="phase">
          <a
            v-if="!canEmbed"
            id="terminal-launch"
            class="mt-launch"
            :href="fullDemoHref"
            target="_blank"
            rel="noopener"
            :aria-label="copy.launchStaticAria"
          >
            <span class="mt-launch__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="16" height="16" focusable="false">
                <use href="#mt-icon-play" />
              </svg>
            </span>
            <span class="mt-launch__copy">
              <span class="mt-launch__label">{{ copy.launchStatic }}</span>
              <span class="mt-launch__hint">{{ copy.launchHintStatic }}</span>
            </span>
          </a>
          <template v-else>
            <div v-if="phase === 'unavailable'" class="mt-error">
              <p
                id="terminal-error"
                class="mt-error__text"
                role="status"
                aria-live="polite"
                aria-atomic="true"
              >{{ copy.previewUnavailable }}</p>
              <p v-if="unavailableHint" class="mt-error__hint">{{ unavailableHint }}</p>
              <div class="mt-error__actions">
                <button
                  id="terminal-retry"
                  type="button"
                  class="mt-error__action mt-error__action--retry"
                  @click="start"
                >{{ copy.retry }}</button>
                <a
                  class="mt-error__action mt-error__action--demo mt-error__demo"
                  :href="fullDemoHref"
                  target="_blank"
                  rel="noopener"
                >{{ copy.openFullDemo }}</a>
              </div>
            </div>
            <template v-else-if="phase === 'off'">
              <button
                v-if="desktopLayout"
                id="terminal-launch"
                type="button"
                class="mt-launch"
                :aria-label="launchLabel"
                @click="start"
              >
                <span class="mt-launch__icon" aria-hidden="true">
                  <svg aria-hidden="true" viewBox="0 0 24 24" width="16" height="16" focusable="false">
                    <use href="#mt-icon-play" />
                  </svg>
                </span>
                <span class="mt-launch__copy">
                  <span class="mt-launch__label">{{ launchLabel }}</span>
                  <span class="mt-launch__hint">{{ launchHint }}</span>
                </span>
              </button>
              <button
                v-else
                id="terminal-launch"
                type="button"
                class="mt-launch mt-launch--touch"
                :aria-label="launchTouchLabel"
                @click="start"
              >
                <span class="mt-launch__icon" aria-hidden="true">
                  <svg aria-hidden="true" viewBox="0 0 24 24" width="16" height="16" focusable="false">
                    <use href="#mt-icon-play" />
                  </svg>
                </span>
                <span class="mt-launch__copy">
                  <span class="mt-launch__label">{{ launchTouchLabel }}</span>
                  <span class="mt-launch__hint">{{ launchTouchHint }}</span>
                </span>
              </button>
            </template>
            <template v-else-if="phase === 'loading'">
              <button
                v-if="desktopLayout"
                id="terminal-launch"
                type="button"
                class="mt-launch mt-launch--loading"
                :aria-label="copy.starting"
                disabled
                aria-disabled="true"
              >
                <span class="mt-launch__icon mt-launch__icon--loading" aria-hidden="true">
                  <svg aria-hidden="true" viewBox="0 0 24 24" width="16" height="16" focusable="false">
                    <use href="#mt-icon-play" />
                  </svg>
                </span>
                <span class="mt-launch__copy">
                  <span class="mt-launch__label">{{ copy.starting }}</span>
                  <span class="mt-launch__hint">{{ launchHint }}</span>
                </span>
              </button>
              <div v-else class="mt-touch-gate-card">
                <span class="mt-touch-spinner" aria-hidden="true"></span>
                <p class="mt-touch-gate-card__title" role="status" aria-live="polite">{{ copy.starting }}</p>
                <p class="mt-touch-gate-card__hint">{{ copy.loadingTouchHint }}</p>
                <button id="terminal-cancel" type="button" class="mt-touch-cancel" @click="shutdown">{{ copy.cancelLoading }}</button>
              </div>
            </template>
          </template>
        </div>
      </div>

      <div v-if="canEmbed && desktopLayout" class="mt-deck">
        <div class="mt-readout" :data-tone="stateTone">
          <span class="mt-led" aria-hidden="true"></span>
          <div class="mt-readout__stack">
            <span id="terminal-status" class="mt-status">{{ statusText }}</span>
            <span id="terminal-meta" class="mt-meta">{{ metaText }}</span>
          </div>
          <span id="terminal-telemetry" class="dt-visually-hidden" aria-live="polite" aria-atomic="true">{{ telemetryText }}</span>
        </div>

        <div id="terminal-keys" class="mt-keys">
          <button
            id="terminal-power"
            type="button"
            class="mt-key mt-key--power"
            :aria-label="powerAria"
            @click="onPower"
          >
            <span class="mt-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use href="#mt-icon-power" />
              </svg>
            </span>
            <span class="mt-key__cap">{{ copy.power }}</span>
          </button>

          <button
            id="terminal-play"
            type="button"
            class="mt-key mt-key--play"
            :aria-label="playAria"
            :disabled="controlsDisabled"
            :data-on="isPlaying ? 'true' : 'false'"
            @click="togglePlay"
          >
            <span class="mt-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use v-if="isPlaying" href="#mt-icon-pause" />
                <use v-else href="#mt-icon-play" />
              </svg>
            </span>
            <span class="mt-key__cap">{{ playCaption }}</span>
          </button>

          <button
            id="terminal-theme"
            type="button"
            class="mt-key"
            :aria-label="themeAria"
            :aria-pressed="isLightTheme ? 'true' : 'false'"
            :data-on="isLightTheme ? 'true' : 'false'"
            :disabled="controlsDisabled"
            @click="cycleTheme"
          >
            <span class="mt-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use v-if="isLightTheme" href="#mt-icon-sun" />
                <use v-else href="#mt-icon-moon" />
              </svg>
            </span>
            <span class="mt-key__cap">{{ copy.themeCap }}</span>
          </button>

          <button
            id="terminal-reset"
            type="button"
            class="mt-key"
            :aria-label="copy.resetAria"
            :disabled="controlsDisabled"
            @click="resetPreview"
          >
            <span class="mt-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use href="#mt-icon-reset" />
              </svg>
            </span>
            <span class="mt-key__cap">{{ copy.reset }}</span>
          </button>

          <button
            id="terminal-time"
            type="button"
            class="mt-key"
            :aria-label="timeAria"
            :disabled="controlsDisabled"
            @click="cyclePeriod"
          >
            <span class="mt-key__val">{{ displayPeriod }}</span>
            <span class="mt-key__cap">{{ copy.time }}</span>
          </button>

          <button
            id="terminal-speed"
            type="button"
            class="mt-key"
            :aria-label="speedAria"
            :disabled="controlsDisabled"
            @click="cycleSpeed"
          >
            <span class="mt-key__val">{{ displaySpeed }}</span>
            <span class="mt-key__cap">{{ copy.speed }}</span>
          </button>

          <a
            id="terminal-full-demo"
            class="mt-key mt-key--action mt-key--full"
            :href="fullDemoHref"
            target="_blank"
            rel="noopener"
            :aria-label="fullDemoAria"
          >
            <span class="mt-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use href="#mt-icon-arrow" />
              </svg>
            </span>
            <span class="mt-key__cap">{{ fullDemoLabel }}</span>
          </a>
        </div>

      </div>

      <div v-else-if="canEmbed && phase === 'live'" class="mt-touch-deck">
        <div class="mt-touch-deck__head">
          <div class="mt-readout" :data-tone="stateTone">
            <span class="mt-led" aria-hidden="true"></span>
            <div class="mt-readout__stack">
              <span id="terminal-status" class="mt-status">{{ statusText }}</span>
              <span id="terminal-meta" class="mt-meta">{{ metaText }}</span>
            </div>
            <span id="terminal-telemetry" class="dt-visually-hidden" aria-live="polite" aria-atomic="true">{{ telemetryText }}</span>
          </div>
          <button
            id="terminal-power"
            type="button"
            class="mt-touch-close"
            :aria-label="powerAria"
            @click="onPower"
          >{{ copy.touchClose }}</button>
        </div>

        <p v-if="isTui" class="mt-tui-touch-hint">{{ copy.tuiTouchHint }}</p>
        <div
          id="terminal-keys"
          class="mt-touch-controls"
          role="group"
          :aria-label="copy.touchControlsAria"
        >
          <button
            id="terminal-play"
            type="button"
            class="mt-touch-key mt-touch-key--play"
            :aria-label="playAria"
            :disabled="controlsDisabled"
            :data-on="isPlaying ? 'true' : 'false'"
            @click="togglePlay"
          >
            <span class="mt-touch-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use v-if="isPlaying" href="#mt-icon-pause" />
                <use v-else href="#mt-icon-play" />
              </svg>
            </span>
            <span class="mt-touch-key__label">{{ playCaption }}</span>
          </button>

          <button
            id="terminal-theme"
            type="button"
            class="mt-touch-key"
            :aria-label="themeAria"
            :aria-pressed="isLightTheme ? 'true' : 'false'"
            :data-on="isLightTheme ? 'true' : 'false'"
            :disabled="controlsDisabled"
            @click="cycleTheme"
          >
            <span class="mt-touch-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use v-if="isLightTheme" href="#mt-icon-sun" />
                <use v-else href="#mt-icon-moon" />
              </svg>
            </span>
            <span class="mt-touch-key__label">{{ isLightTheme ? copy.themeTouchToDark : copy.themeTouchToLight }}</span>
          </button>

          <button
            id="terminal-time"
            type="button"
            class="mt-touch-key"
            :aria-label="timeAria"
            :disabled="controlsDisabled"
            @click="cyclePeriod"
          >
            <span class="mt-touch-key__val">{{ displayPeriod }}</span>
            <span class="mt-touch-key__cap">{{ copy.time }}</span>
          </button>

          <button
            id="terminal-speed"
            type="button"
            class="mt-touch-key"
            :aria-label="speedAria"
            :disabled="controlsDisabled"
            @click="cycleSpeed"
          >
            <span class="mt-touch-key__val">{{ displaySpeed }}</span>
            <span class="mt-touch-key__cap">{{ copy.speed }}</span>
          </button>

          <button
            id="terminal-reset"
            type="button"
            class="mt-touch-key"
            :aria-label="copy.resetAria"
            :disabled="controlsDisabled"
            @click="resetPreview"
          >
            <span class="mt-touch-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use href="#mt-icon-reset" />
              </svg>
            </span>
            <span class="mt-touch-key__cap">{{ copy.reset }}</span>
          </button>

          <a
            id="terminal-full-demo"
            class="mt-touch-key mt-touch-key--full"
            :href="fullDemoHref"
            target="_blank"
            rel="noopener"
            :aria-label="fullDemoTouchAria"
          >
            <span class="mt-touch-key__label">{{ fullDemoTouchLabel }}</span>
            <span class="mt-touch-key__icon" aria-hidden="true">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
                <use href="#mt-icon-arrow" />
              </svg>
            </span>
          </a>
        </div>
      </div>

      <div v-else-if="canEmbed && (phase === 'off' || phase === 'loading')" class="mt-static-keys mt-touch-static-keys">
        <a
          id="terminal-full-demo"
          class="mt-key mt-key--action mt-key--full"
          :href="fullDemoHref"
          target="_blank"
          rel="noopener"
          :aria-label="fullDemoAria"
        >
          <span class="mt-key__icon" aria-hidden="true">
            <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
              <use href="#mt-icon-arrow" />
            </svg>
          </span>
          <span class="mt-key__cap">{{ fullDemoLabel }}</span>
        </a>
      </div>

      <div v-else-if="!canEmbed" class="mt-static-keys">
        <a
          id="terminal-full-demo"
          class="mt-key mt-key--action mt-key--full"
          :href="fullDemoHref"
          target="_blank"
          rel="noopener"
          :aria-label="fullDemoAria"
        >
          <span class="mt-key__icon" aria-hidden="true">
            <svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
              <use href="#mt-icon-arrow" />
            </svg>
          </span>
          <span class="mt-key__cap">{{ fullDemoLabel }}</span>
        </a>
      </div>
    </div>

    <div class="mt-notes">
      <span class="mt-notes__standby">{{ noteText }}</span>
      <span class="mt-notes__synthetic">{{ copy.synthetic }}</span>
    </div>
  </section>
</template>
