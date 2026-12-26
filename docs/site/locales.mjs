export const LOCALE_STORAGE_KEY = 'klinegp-locale';

// Order controls the language menu and browser-detection priority.
export const LOCALES = [
  {
    key: 'root',
    code: 'en',
    dir: '',
    routePrefix: '',
    path: '/',
    lang: 'en-US',
    label: 'English',
    shortLabel: 'EN',
    browserPrefix: 'en'
  },
  {
    key: 'zh',
    code: 'zh',
    dir: 'zh',
    routePrefix: 'zh/',
    path: '/zh/',
    lang: 'zh-CN',
    label: '简体中文',
    shortLabel: '中文',
    browserPrefix: 'zh'
  },
  {
    key: 'ja',
    code: 'ja',
    dir: 'ja',
    routePrefix: 'ja/',
    path: '/ja/',
    lang: 'ja-JP',
    label: '日本語',
    shortLabel: '日本語',
    browserPrefix: 'ja'
  },
  {
    key: 'ko',
    code: 'ko',
    dir: 'ko',
    routePrefix: 'ko/',
    path: '/ko/',
    lang: 'ko-KR',
    label: '한국어',
    shortLabel: '한국어',
    browserPrefix: 'ko'
  },
  {
    key: 'de',
    code: 'de',
    dir: 'de',
    routePrefix: 'de/',
    path: '/de/',
    lang: 'de-DE',
    label: 'Deutsch',
    shortLabel: 'DE',
    browserPrefix: 'de'
  },
  {
    key: 'fr',
    code: 'fr',
    dir: 'fr',
    routePrefix: 'fr/',
    path: '/fr/',
    lang: 'fr-FR',
    label: 'Français',
    shortLabel: 'FR',
    browserPrefix: 'fr'
  },
  {
    key: 'es',
    code: 'es',
    dir: 'es',
    routePrefix: 'es/',
    path: '/es/',
    lang: 'es-ES',
    label: 'Español',
    shortLabel: 'ES',
    browserPrefix: 'es'
  },
  {
    key: 'pt-br',
    code: 'pt-br',
    dir: 'pt-br',
    routePrefix: 'pt-br/',
    path: '/pt-br/',
    lang: 'pt-BR',
    label: 'Português (Brasil)',
    shortLabel: 'PT',
    browserPrefix: 'pt'
  }
];

export const DEFAULT_LOCALE = LOCALES[0];

export function localeByIndex(index) {
  return LOCALES.find((locale) => locale.key === index) ?? DEFAULT_LOCALE;
}

export function localeByCode(code) {
  return LOCALES.find((locale) => locale.code === code) ?? DEFAULT_LOCALE;
}

export function guideSlugs() {
  return ['getting-started', 'embedding', 'capabilities', 'performance', 'web-demo'];
}
