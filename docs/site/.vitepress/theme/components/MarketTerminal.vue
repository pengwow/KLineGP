<script setup lang="ts">
import { computed, ref } from 'vue';
import { withBase } from 'vitepress';

type Locale = 'en' | 'zh';

// The host state machine arrives in the next task. This shell starts in the
// static off state and never claims it can embed until the host says so.
const props = defineProps<{ lang: Locale }>();

const phase = ref<'off' | 'loading' | 'live' | 'unavailable'>('off');
const canEmbed = ref(false);
const lang = computed<Locale>(() => (props.lang === 'zh' ? 'zh' : 'en'));

const COPY = {
  en: {
    terminalAria: 'KLineGP market terminal preview',
    stageLeft: 'MARKET DISPLAY / WEB',
    stageRight: '01 — KLINE-DEMO',
    railLeft: 'PRICE SURFACE · SYNTHETIC FEED',
    posterAlt: 'KLineGP Web preview: synthetic candlestick chart, indicators and market depth',
    launch: 'Open the full KLineGP Web demo',
    launchHint: 'WebGPU / WebGL2 · interactive preview needs a desktop pointer',
    fullDemo: 'FULL DEMO',
    fullDemoAria: 'Open the full KLineGP Web demo in a new tab',
    standby: 'STANDBY · PREVIEW NOT LOADED',
    synthetic: 'SYNTHETIC DATA · NOT REAL MARKET FEED'
  },
  zh: {
    terminalAria: 'KLineGP 行情终端预览',
    stageLeft: '行情显示 / WEB',
    stageRight: '01 — KLINE-DEMO',
    railLeft: '价格界面 · 合成行情',
    posterAlt: 'KLineGP Web 预览：合成 K 线图、指标与盘口',
    launch: '打开完整的 KLineGP Web Demo',
    launchHint: 'WebGPU / WebGL2 · 互动预览需要桌面指针',
    fullDemo: '完整 Demo',
    fullDemoAria: '在新标签页打开完整的 KLineGP Web Demo',
    standby: '待机 · 尚未加载预览',
    synthetic: '合成数据 · 非真实市场行情'
  }
} as const;

const copy = computed(() => COPY[lang.value]);
const fullDemoHref = withBase('/preview-web/');
const posterSrc = withBase('/deep-tape-poster.png');
</script>

<template>
  <section
    id="market-terminal"
    class="market-terminal"
    :data-phase="phase"
    :data-can-embed="canEmbed ? 'true' : 'false'"
    :aria-label="copy.terminalAria"
  >
    <div class="mt-topline">
      <span class="mt-topline__left">{{ copy.stageLeft }}</span>
      <span class="mt-topline__right">{{ copy.stageRight }}</span>
    </div>

    <div class="mt-chassis">
      <div class="mt-rail">
        <div class="mt-rail__left">
          <span class="mt-pulse" aria-hidden="true"></span>
          <span class="mt-rail__brand">KLINE</span>
          <span class="mt-rail__sep" aria-hidden="true">/</span>
          <span class="mt-rail__descriptor">{{ copy.railLeft }}</span>
        </div>
        <div class="mt-rail__right">
          <span class="mt-rail__runtime"><b>RUST</b> → WASM</span>
          <span class="mt-rail__dimensions">1280 × 596</span>
        </div>
      </div>

      <div class="mt-screen">
        <img
          class="mt-poster"
          :src="posterSrc"
          width="1280"
          height="596"
          :alt="copy.posterAlt"
          loading="eager"
          decoding="async"
          fetchpriority="high"
        />
        <div class="mt-gate">
          <a
            id="terminal-launch"
            class="mt-launch"
            :href="fullDemoHref"
            target="_blank"
            rel="noopener"
            :aria-label="copy.launch"
          >
            <span class="mt-launch__icon" aria-hidden="true">
              <svg viewBox="0 0 12 12" width="12" height="12" focusable="false">
                <path d="M3 2.2 9.4 6 3 9.8Z" fill="currentColor" />
              </svg>
            </span>
            <span class="mt-launch__copy">
              <span class="mt-launch__label">{{ copy.launch }}</span>
              <span class="mt-launch__hint">{{ copy.launchHint }}</span>
            </span>
          </a>
        </div>
      </div>

      <div class="mt-deck">
        <a
          id="terminal-full-demo"
          class="mt-key mt-key--action mt-key--full"
          :href="fullDemoHref"
          target="_blank"
          rel="noopener"
          :aria-label="copy.fullDemoAria"
        >
          <span class="mt-key__icon" aria-hidden="true">
            <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" focusable="false">
              <path d="M7 17 17 7" />
              <path d="M8 7h9v9" />
            </svg>
          </span>
          <span class="mt-key__cap">{{ copy.fullDemo }}</span>
        </a>
      </div>
    </div>

    <div class="mt-notes">
      <span class="mt-notes__standby">{{ copy.standby }}</span>
      <span class="mt-notes__synthetic">{{ copy.synthetic }}</span>
    </div>
  </section>
</template>
