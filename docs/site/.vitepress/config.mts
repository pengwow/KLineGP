import { defineConfig } from 'vitepress';
import { normalizeBase } from '../scripts/site-base.mjs';

const repository = 'https://github.com/pengwow/KLineGP';
const repositoryBlob = 'https://github.com/pengwow/KLineGP/blob/main/';

const englishNav = [
  { text: 'Documentation', link: '/guide/getting-started' },
  { text: 'Demo ↗', link: '/preview-web/', target: '_blank', rel: 'noopener' },
  { text: 'GitHub ↗', link: repository, target: '_blank', rel: 'noopener' }
];

const chineseNav = [
  { text: '文档', link: '/zh/guide/getting-started' },
  { text: '演示 ↗', link: '/preview-web/', target: '_blank', rel: 'noopener' },
  { text: 'GitHub ↗', link: repository, target: '_blank', rel: 'noopener' }
];

const projectLinks = [
  ['Changelog', '更新日志', 'CHANGELOG.md'],
  ['Performance benchmark notes', '性能基准说明', 'docs/benchmark.md'],
  ['Release guide', '发布指南', 'docs/releasing.md'],
  ['Web preview guide', 'Web 预览指南', 'demo/preview-web/README.md'],
  ['Desktop preview guide', '桌面预览指南', 'demo/preview-desktop/README.md'],
  ['License', '许可证', 'LICENSE']
];

const projectItems = (language) =>
  projectLinks.map(([en, zh, path]) => ({
    text: language === 'en' ? en : zh,
    link: repositoryBlob + path,
    target: '_blank',
    rel: 'noopener'
  }));

const guideSidebar = (prefix, language) => {
  const items = language === 'en'
    ? [
        ['Getting Started', 'getting-started'],
        ['Embedding', 'embedding'],
        ['Capabilities', 'capabilities'],
        ['Performance', 'performance'],
        ['Web Demo', 'web-demo']
      ]
    : [
        ['快速开始', 'getting-started'],
        ['嵌入', 'embedding'],
        ['能力', 'capabilities'],
        ['性能', 'performance'],
        ['Web 演示', 'web-demo']
      ];

  return [
    ...items.map(([text, slug]) => ({ text, link: `${prefix}${slug}` })),
    {
      text: language === 'en' ? 'Project' : '项目',
      items: projectItems(language)
    }
  ];
};

const englishTheme = {
  nav: englishNav,
  sidebar: { '/guide/': guideSidebar('/guide/', 'en') }
};

const chineseTheme = {
  nav: chineseNav,
  sidebar: { '/zh/guide/': guideSidebar('/zh/guide/', 'zh') },
  // VitePress keeps its built-in chrome labels in English unless a locale says otherwise.
  outline: { label: '本页目录' },
  docFooter: { prev: '上一页', next: '下一页' },
  darkModeSwitchLabel: '外观',
  lightModeSwitchTitle: '切换到浅色主题',
  darkModeSwitchTitle: '切换到深色主题',
  sidebarMenuLabel: '菜单',
  returnToTopLabel: '返回顶部',
  langMenuLabel: '切换语言',
  skipToContentLabel: '跳到正文'
};

const chineseSearchTranslations = {
  button: { buttonText: '搜索', buttonAriaLabel: '搜索' },
  modal: {
    displayDetails: '显示详细列表',
    resetButtonTitle: '重置搜索',
    backButtonTitle: '关闭搜索',
    noResultsText: '没有找到结果',
    footer: {
      selectText: '选择',
      selectKeyAriaLabel: '回车',
      navigateText: '切换',
      navigateUpKeyAriaLabel: '上箭头',
      navigateDownKeyAriaLabel: '下箭头',
      closeText: '关闭',
      closeKeyAriaLabel: 'Esc'
    }
  }
};

const base = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const englishDescription = 'Documentation and live Web demo for KLineGP, a Rust-native K-line chart engine for GPUI.';
const chineseDescription = 'KLineGP 文档中心与实时 Web 演示：面向 GPUI 的 Rust 原生 K 线图表引擎。';

export default defineConfig({
  base,
  title: 'KLineGP',
  description: englishDescription,
  appearance: 'dark',
  // VitePress renders head attrs verbatim (no automatic base prefix), so use the normalized base here.
  head: [['link', { rel: 'icon', href: `${base}favicon.svg` }]],
  locales: {
    root: {
      label: 'English',
      lang: 'en-US',
      link: '/',
      description: englishDescription,
      themeConfig: englishTheme
    },
    zh: {
      label: '简体中文',
      lang: 'zh-CN',
      link: '/zh/',
      description: chineseDescription,
      themeConfig: chineseTheme
    }
  },
  themeConfig: {
    ...englishTheme,
    siteTitle: 'KLine<em>GP</em>',
    logo: { src: '/brand-mark.svg', alt: 'KLineGP' },
    // VitePress 1.6 reads themeConfig.search.provider (localSearch is ignored).
    search: {
      provider: 'local',
      options: {
        locales: {
          zh: { translations: chineseSearchTranslations }
        }
      }
    }
  }
});
