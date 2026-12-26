<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue';
import { useData, withBase } from 'vitepress';
import MarketTerminal from './MarketTerminal.vue';

import { localeByIndex } from '../../../locales.mjs';
import { UI } from '../i18n/index.mjs';

const { localeIndex, site } = useData();
const locale = computed(() => localeByIndex(localeIndex.value));
const lang = computed(() => locale.value.code);
const copy = computed(() => UI[lang.value].home);

const cleanUrls = computed(() => site.value.cleanUrls === true);
const suffix = computed(() => (cleanUrls.value ? '' : '.html'));
const localePrefix = computed(() => locale.value.path);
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
  <div class="dt-home" :lang="locale.lang">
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
        <MarketTerminal :locale="lang" />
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
