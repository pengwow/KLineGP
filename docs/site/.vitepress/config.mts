import { defineConfig } from 'vitepress';
import { normalizeBase } from '../scripts/site-base.mjs';
import { DEFAULT_LOCALE, LOCALES } from '../locales.mjs';
import { SECTIONS, allSlugs } from '../docs-map.mjs';
import { UI } from './theme/i18n/index.mjs';
import { buildLocaleRedirectScript } from './theme/lib/localeDetection.mjs';

const repository = 'https://github.com/pengwow/KLineGP';
const repositoryBlob = 'https://github.com/pengwow/KLineGP/blob/main/';
const base = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');

function uiFor(locale) {
  const copy = UI[locale.code];
  if (!copy) throw new Error('Missing UI copy for locale ' + locale.code);
  return copy;
}

function themeFor(locale) {
  const { site: copy } = uiFor(locale);
  const chrome = copy.chrome;
  // 侧栏条目文本必须来自 locale UI；缺失时直接抛错，避免静默回退到 slug。
  const labelFor = (slug: string) => {
    const topic = copy.guideTopics.find((candidate) => candidate.slug === slug);
    if (!topic) throw new Error('Missing guide topic label for ' + slug);
    return topic.label;
  };
  return {
    nav: [
      { text: copy.nav.docs, link: `${locale.path}guide/getting-started` },
      {
        text: copy.nav.demo,
        link: '/preview-web/',
        target: '_blank',
        rel: 'noopener'
      },
      { text: 'GitHub', link: repository, target: '_blank', rel: 'noopener' }
    ],
    sidebar: {
      [`${locale.path}guide/`]: [
        ...SECTIONS.map((section) => ({
          text: copy.sectionLabels[section.id],
          collapsed: false,
          items: section.slugs.map((slug) => ({
            text: labelFor(slug),
            link: `${locale.path}guide/${slug}`
          }))
        })),
        {
          text: copy.projectLabel,
          items: copy.projectLinks.map(({ file, label }) => ({
            text: label,
            link: repositoryBlob + file,
            target: '_blank',
            rel: 'noopener'
          }))
        }
      ]
    },
    outline: { label: chrome.outline },
    docFooter: { prev: chrome.previous, next: chrome.next },
    darkModeSwitchLabel: chrome.appearance,
    lightModeSwitchTitle: chrome.lightTheme,
    darkModeSwitchTitle: chrome.darkTheme,
    sidebarMenuLabel: chrome.menu,
    returnToTopLabel: chrome.returnToTop,
    langMenuLabel: chrome.changeLanguage,
    skipToContentLabel: chrome.skipToContent
  };
}

// VitePress local search uses MiniSearch's default whitespace/punctuation
// tokenizer, which treats a whole CJK phrase as one token. Index Han, Kana and
// Hangul text as unigrams and bigrams (and keep Latin words whole) so localized
// queries match. This function must stay self-contained: VitePress serializes it
// into the client bundle for query-time tokenization.
const tokenizeLocalSearch = (text: string) => {
  const cjk = /[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\uac00-\ud7af\uff66-\uff9f]/;
  const word = /[\p{L}\p{N}]/u;
  const tokens: string[] = [];
  let latin = '';
  let han = '';
  const flushLatin = () => {
    if (latin) {
      tokens.push(latin);
      latin = '';
    }
  };
  const flushHan = () => {
    if (!han) return;
    for (let index = 0; index < han.length; index += 1) {
      tokens.push(han[index]);
      if (index + 1 < han.length) tokens.push(han.slice(index, index + 2));
    }
    han = '';
  };
  for (const char of String(text).toLowerCase()) {
    if (cjk.test(char)) {
      flushLatin();
      han += char;
    } else if (word.test(char)) {
      flushHan();
      latin += char;
    } else {
      flushLatin();
      flushHan();
    }
  }
  flushLatin();
  flushHan();
  return tokens;
};

const slugs = allSlugs();
for (const locale of LOCALES) {
  const copy = uiFor(locale);
  const configured = new Set(copy.site.guideTopics.map((topic) => topic.slug));
  for (const slug of slugs) {
    if (!configured.has(slug)) {
      throw new Error(`Missing guide topic ${slug} for ${locale.code}`);
    }
  }
  for (const section of SECTIONS) {
    if (!copy.site.sectionLabels?.[section.id]) {
      throw new Error(`Missing section label ${section.id} for ${locale.code}`);
    }
  }
}

const defaultUi = uiFor(DEFAULT_LOCALE);
const defaultTheme = themeFor(DEFAULT_LOCALE);

export default defineConfig({
  base,
  // skill 源文件由 build-ai-assets 复制到产物目录，不能作为 VitePress 页面渲染。
  srcExclude: ['skills/**'],
  // 代码块在明暗主题下都使用深色底，语法高亮统一采用 GitHub Dark 默认配色，
  // 避免浅色高亮主题的深色文字落在深色背景上看不清。
  markdown: {
    theme: { light: 'github-dark-default', dark: 'github-dark-default' }
  },
  title: 'KLineGP',
  description: defaultUi.site.description,
  appearance: 'dark',
  // VitePress renders head attrs verbatim (no automatic base prefix), so use the normalized base here.
  head: [
    ['link', { rel: 'icon', href: `${base}favicon.svg` }],
    // GoatCounter 访问统计：首屏由 count.js 自动上报，SPA 路由切换由 theme/index.ts 补报。
    [
      'script',
      {
        'data-goatcounter': 'https://stats.quantcell.top/count',
        async: '',
        src: 'https://stats.quantcell.top/count.js'
      }
    ]
  ],
  locales: Object.fromEntries(
    LOCALES.map((locale) => [
      locale.key,
      {
        label: locale.label,
        lang: locale.lang,
        link: locale.path,
        description: uiFor(locale).site.description,
        themeConfig: themeFor(locale)
      }
    ])
  ),
  themeConfig: {
    ...defaultTheme,
    siteTitle: 'KLine<em>GP</em>',
    logo: { src: '/brand-mark.svg', alt: 'KLineGP' },
    // VitePress 1.6 reads themeConfig.search.provider (localSearch is ignored).
    search: {
      provider: 'local',
      options: {
        miniSearch: {
          options: {
            tokenize: tokenizeLocalSearch
          }
        },
        locales: Object.fromEntries(
          LOCALES.filter((locale) => locale.code !== 'en').map((locale) => [
            locale.key,
            { translations: uiFor(locale).site.search }
          ])
        )
      }
    }
  },
  transformHead({ pageData }) {
    if (pageData.relativePath !== 'index.md') return [];
    return [['script', {}, buildLocaleRedirectScript({ base })]];
  }
});
