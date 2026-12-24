<script setup lang="ts">
import { computed } from 'vue';
import { useData, withBase } from 'vitepress';

const { page, localeIndex, site } = useData();

const isChinese = computed(
  () => localeIndex.value === 'zh' || localeIndex.value.startsWith('zh-')
);
const cleanUrls = computed(() => site.value.cleanUrls === true);

// page.relativePath is 'guide/x.md' for English and 'zh/guide/x.md' for Chinese;
// the two homes are 'index.md' and 'zh/index.md'.
const topic = computed(() => {
  let path = (page.value.relativePath ?? '').replace(/^\/+/, '');
  if (path.startsWith('zh/')) path = path.slice(3);
  if (path === 'index.md') return '';
  if (path.endsWith('.md')) path = path.slice(0, -3);
  else if (path.endsWith('.html')) path = path.slice(0, -5);
  return path.replace(/^\/+|\/+$/g, '');
});

// VitePress cleanUrls is false here, so guide links carry the static .html target.
const suffix = computed(() => (cleanUrls.value ? '' : '.html'));

const englishHref = computed(() =>
  topic.value === '' ? withBase('/') : withBase('/' + topic.value + suffix.value)
);
const chineseHref = computed(() =>
  topic.value === '' ? withBase('/zh/') : withBase('/zh/' + topic.value + suffix.value)
);

const switchLabel = computed(() => (isChinese.value ? '语言' : 'Language'));
</script>

<template>
  <nav class="dt-lang-switch" :aria-label="switchLabel">
    <a
      data-locale="en"
      :href="englishHref"
      lang="en-US"
      hreflang="en-US"
      :aria-current="isChinese ? undefined : 'page'"
    >EN</a>
    <span class="dt-lang-switch__sep" aria-hidden="true">/</span>
    <a
      data-locale="zh"
      :href="chineseHref"
      lang="zh-CN"
      hreflang="zh-CN"
      :aria-current="isChinese ? 'page' : undefined"
    >中文</a>
  </nav>
</template>