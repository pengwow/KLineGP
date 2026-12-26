import { LOCALE_STORAGE_KEY, LOCALES } from '../../../locales.mjs';

/** Return the root redirect target derived from a stored choice or browser languages. */
export function resolveRootRedirect({ pathname, base, storedLocale, languages, locales }) {
  const normalizedBase = base.endsWith('/') ? base : base + '/';
  if (pathname !== normalizedBase && pathname !== normalizedBase + 'index.html') {
    return '';
  }

  const targetFor = (code) => {
    const locale = locales.find((candidate) => candidate.code === code);
    if (!locale || locale.code === 'en') return '';
    return normalizedBase + locale.routePrefix;
  };

  if (typeof storedLocale === 'string' && storedLocale) {
    const stored = locales.find((candidate) => candidate.code === storedLocale.toLowerCase());
    if (stored) return targetFor(stored.code);
  }

  for (const language of Array.isArray(languages) ? languages : []) {
    const primary = String(language || '').toLowerCase().replace(/_/g, '-').split('-')[0];
    if (!primary) continue;
    const locale = locales.find((candidate) => candidate.browserPrefix === primary);
    if (locale) return targetFor(locale.code);
  }

  return '';
}

export function buildLocaleRedirectScript({
  base,
  locales = LOCALES,
  storageKey = LOCALE_STORAGE_KEY
}) {
  const config = JSON.stringify({
    base,
    storageKey,
    locales: locales.map(({ code, routePrefix, browserPrefix }) => ({
      code,
      routePrefix,
      browserPrefix
    }))
  }).replace(/</g, '\\u003c');
  const resolver = resolveRootRedirect.toString();
  return (
    '(function(){try{var c=' +
    config +
    ';var s=null;try{s=window.localStorage.getItem(c.storageKey)}catch(e){}' +
    ';var l=Array.isArray(navigator.languages)&&navigator.languages.length' +
    '?navigator.languages:[navigator.language];' +
    'var t=(' +
    resolver +
    ')({pathname:window.location.pathname,base:c.base,storedLocale:s,languages:l,locales:c.locales});' +
    'if(t){window.location.replace(t+window.location.search+window.location.hash)}}catch(e){}})();'
  );
}

export function rememberLocale(code) {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, code);
  } catch {
    // A blocked storage API must never prevent the language link from working.
  }
}
