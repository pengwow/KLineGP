<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue';
import { useData, withBase } from 'vitepress';
import MarketTerminal from './MarketTerminal.vue';

type Locale = 'en' | 'zh';

const { localeIndex, site } = useData();
const isChinese = computed(
  () => localeIndex.value === 'zh' || localeIndex.value.startsWith('zh-')
);
const lang = computed<Locale>(() => (isChinese.value ? 'zh' : 'en'));

const COPY = {
  en: {
    eyebrow: 'RUST × GPUI / MARKET CHART ENGINE',
    h1: ['The market,', 'rendered in Rust.'],
    leadBefore: 'KLineGP is a Rust-native K-line chart engine for GPUI. ',
    leadStrong: 'You own the host and the data;',
    leadAfter: ' it handles the scene, indicators, drawing and interaction.',
    cta: 'Read the docs →',
    installAria: 'Install KLineGP',
    installCommand: 'cargo add klinegp',
    copy: 'COPY',
    copied: 'COPIED',
    copyAria: 'Copy install command',
    copyTitle: 'Copy cargo add klinegp to the clipboard',
    copyFailed: 'Copy failed — select the command and copy it manually.',
    copiedAnnouncement: 'Copied cargo add klinegp to the clipboard.',
    quickstart: 'OPEN THE QUICKSTART →',
    specs: [
      {
        index: '01',
        title: 'Core without UI',
        description: 'Pure computation core with no GPUI dependency'
      },
      {
        index: '02',
        title: 'GPUI native surface',
        description: 'Charts, text, themes and HiDPI'
      },
      {
        index: '03',
        title: 'Market primitives',
        description: 'Indicators, overlays, tick replay and market depth'
      },
      {
        index: '04',
        title: 'Compile-time indicators',
        description: 'Bring custom indicator logic in Rust'
      }
    ],
    railAria: 'Documentation',
    railKicker: 'DOCUMENTATION',
    railSummary: 'Five topics · EN / 中文',
    topics: [
      { slug: 'getting-started', label: 'Getting started ↗' },
      { slug: 'embedding', label: 'Embedding ↗' },
      { slug: 'capabilities', label: 'Capabilities ↗' },
      { slug: 'performance', label: 'Performance ↗' }
    ],
    allDocs: 'All docs →'
  },
  zh: {
    eyebrow: 'RUST × GPUI / 行情图表引擎',
    h1: ['行情，', '用 Rust 渲染。'],
    leadBefore: 'KLineGP 是面向 GPUI 的 Rust 原生 K 线图表引擎。',
    leadStrong: '宿主掌握窗口与数据；',
    leadAfter: '场景、指标、绘制和交互由 KLineGP 负责。',
    cta: '阅读文档 →',
    installAria: '安装 KLineGP',
    installCommand: 'cargo add klinegp',
    copy: '复制',
    copied: '已复制',
    copyAria: '复制安装命令',
    copyTitle: '复制 cargo add klinegp 到剪贴板',
    copyFailed: '复制失败，请手动选择命令并复制。',
    copiedAnnouncement: '已复制 cargo add klinegp 到剪贴板。',
    quickstart: '打开快速开始 →',
    specs: [
      {
        index: '01',
        title: '无 UI 的纯计算核心',
        description: '纯计算核心，不依赖 GPUI'
      },
      {
        index: '02',
        title: 'GPUI 原生渲染面',
        description: '图表、文本、主题与 HiDPI'
      },
      {
        index: '03',
        title: '行情基础原语',
        description: '指标、覆盖层、Tick 回放与盘口'
      },
      {
        index: '04',
        title: '编译期自定义指标',
        description: '用 Rust 提供自己的指标逻辑'
      }
    ],
    railAria: '文档',
    railKicker: '文档',
    railSummary: '五个主题 · EN / 中文',
    topics: [
      { slug: 'getting-started', label: '快速开始 ↗' },
      { slug: 'embedding', label: '嵌入 ↗' },
      { slug: 'capabilities', label: '能力 ↗' },
      { slug: 'performance', label: '性能 ↗' }
    ],
    allDocs: '全部文档 →'
  }
} as const;

const copy = computed(() => COPY[lang.value]);

const cleanUrls = computed(() => site.value.cleanUrls === true);
const suffix = computed(() => (cleanUrls.value ? '' : '.html'));
const localePrefix = computed(() => (isChinese.value ? '/zh/' : '/'));
const gettingStarted = computed(() =>
  withBase(localePrefix.value + 'guide/getting-started' + suffix.value)
);
const topics = computed(() =>
  copy.value.topics.map((topic) => ({
    ...topic,
    href: withBase(localePrefix.value + 'guide/' + topic.slug + suffix.value)
  }))
);

const copied = ref(false);
const copyState = ref<'idle' | 'copied' | 'failed'>('idle');
const copyStatus = ref('');
let copyTimer: ReturnType<typeof setTimeout> | undefined;

async function copyCommand() {
  if (copyTimer) {
    clearTimeout(copyTimer);
    copyTimer = undefined;
  }
  try {
    await navigator.clipboard.writeText('cargo add klinegp');
    copied.value = true;
    copyState.value = 'copied';
    copyStatus.value = copy.value.copiedAnnouncement;
    copyTimer = setTimeout(() => {
      copied.value = false;
      copyState.value = 'idle';
      copyStatus.value = '';
      copyTimer = undefined;
    }, 1500);
  } catch {
    copied.value = false;
    copyState.value = 'failed';
    copyStatus.value = copy.value.copyFailed;
  }
}

onBeforeUnmount(() => {
  if (copyTimer) {
    clearTimeout(copyTimer);
    copyTimer = undefined;
  }
});
</script>

<template>
  <div class="dt-home" :lang="isChinese ? 'zh-CN' : 'en-US'">
    <section class="dt-hero" aria-labelledby="dt-hero-title">
      <div class="dt-hero__copy">
        <p class="dt-eyebrow">
          <span class="dt-eyebrow__line" aria-hidden="true"></span>
          <span>{{ copy.eyebrow }}</span>
        </p>
        <h1 id="dt-hero-title" class="dt-hero__title">
          <span class="dt-hero__line">{{ copy.h1[0] }}</span>
          {{ ' ' }}
          <span class="dt-hero__line dt-hero__line--accent">{{ copy.h1[1] }}</span>
        </h1>
        <p class="dt-lead">{{ copy.leadBefore }}<strong>{{ copy.leadStrong }}</strong>{{ copy.leadAfter }}</p>
        <div class="dt-actions">
          <a class="dt-cta" :href="gettingStarted">{{ copy.cta }}</a>
          <div class="dt-install" role="group" :aria-label="copy.installAria">
            <span class="dt-install__prompt" aria-hidden="true">$</span>
            <code class="dt-install__command">{{ copy.installCommand }}</code>
            <span class="dt-install__caret" aria-hidden="true"></span>
            <button
              type="button"
              class="dt-install__copy"
              :aria-label="copy.copyAria"
              :title="copy.copyTitle"
              :data-copy-state="copyState"
              @click="copyCommand"
            >{{ copied ? copy.copied : copy.copy }}</button>
            <span class="dt-visually-hidden dt-copy-status" role="status" aria-live="polite">{{ copyStatus }}</span>
          </div>
        </div>
        <ol class="dt-specs">
          <li v-for="spec in copy.specs" :key="spec.index" class="dt-spec">
            <span class="dt-spec__index">{{ spec.index }}</span>
            <h3 class="dt-spec__title">{{ spec.title }}</h3>
            <p class="dt-spec__description">{{ spec.description }}</p>
          </li>
        </ol>
        <a class="dt-quickstart" :href="gettingStarted">{{ copy.quickstart }}</a>
      </div>

      <div class="dt-hero__visual">
        <MarketTerminal :lang="lang" />
      </div>
    </section>

    <nav class="dt-rail" :aria-label="copy.railAria">
      <div class="dt-rail__label">
        <span class="dt-rail__kicker">{{ copy.railKicker }}</span>
        <span class="dt-rail__summary">{{ copy.railSummary }}</span>
      </div>
      <a
        v-for="topic in topics"
        :key="topic.slug"
        class="dt-rail__link"
        :href="topic.href"
      >{{ topic.label }}</a>
      <a class="dt-rail__link dt-rail__all" :href="gettingStarted">{{ copy.allDocs }}</a>
    </nav>
  </div>
</template>
