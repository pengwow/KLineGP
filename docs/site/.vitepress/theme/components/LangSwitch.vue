<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { useData, withBase } from 'vitepress';
import { LOCALES, localeByIndex } from '../../../locales.mjs';
import { UI } from '../i18n/index.mjs';
import { rememberLocale } from '../lib/localeDetection.mjs';

const { page, localeIndex, site } = useData();
const detailsRef = ref<HTMLDetailsElement | null>(null);
const current = computed(() => localeByIndex(localeIndex.value));
const switchLabel = computed(() => UI[current.value.code].site.chrome.language);
const cleanUrls = computed(() => site.value.cleanUrls === true);

// page.relativePath is 'guide/x.md' for English and '<dir>/guide/x.md' for the
// other locales; every locale home is '<dir>/index.md'.
const topic = computed(() => {
  let path = (page.value.relativePath ?? '').replace(/^\/+/, '');
  const dir = current.value.dir;
  if (dir && path.startsWith(dir + '/')) path = path.slice(dir.length + 1);
  if (path === 'index.md') return '';
  if (path.endsWith('.md')) path = path.slice(0, -3);
  else if (path.endsWith('.html')) path = path.slice(0, -5);
  return path.replace(/^\/+|\/+$/g, '');
});

// VitePress cleanUrls is false here, so guide links carry the static .html target.
const suffix = computed(() => (cleanUrls.value ? '' : '.html'));

function hrefFor(locale) {
  if (topic.value === '') return withBase(locale.path);
  return withBase(locale.path + topic.value + suffix.value);
}

function remember(code) {
  rememberLocale(code);
}

function closeMenu() {
  if (detailsRef.value) detailsRef.value.open = false;
}

function closeOnOutsideClick(event) {
  if (detailsRef.value && !detailsRef.value.contains(event.target)) closeMenu();
}

onMounted(() => document.addEventListener('click', closeOnOutsideClick));
onBeforeUnmount(() => document.removeEventListener('click', closeOnOutsideClick));
</script>

<template>
  <details ref="detailsRef" class="dt-lang-switch" @keydown.esc="closeMenu">
    <summary
      class="dt-lang-switch__summary"
      :aria-label="switchLabel + ': ' + current.label"
    >
      <span class="dt-lang-switch__current">{{ current.shortLabel }}</span>
      <span class="dt-lang-switch__chevron" aria-hidden="true">▾</span>
    </summary>
    <ul class="dt-lang-switch__menu" :aria-label="switchLabel">
      <li v-for="locale in LOCALES" :key="locale.code">
        <a
          :data-locale="locale.code"
          :href="hrefFor(locale)"
          :lang="locale.lang"
          :hreflang="locale.lang"
          :aria-current="locale.code === current.code ? 'page' : undefined"
          @click="remember(locale.code)"
        >{{ locale.label }}</a>
      </li>
    </ul>
  </details>
</template>
