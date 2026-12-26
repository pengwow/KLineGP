import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { LOCALES } from '../../locales.mjs';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const SITE_DIR = resolve(TEST_DIR, '../..');
const FORBIDDEN = new RegExp(['kline', 'charts'].join(''), 'i');

const PAGES = {
  'data-integration': {
    title: {
      en: 'Data Integration',
      zh: '数据接入',
      ja: 'データ連携',
      ko: '데이터 연동',
      de: 'Datenanbindung',
      fr: 'Intégration des données',
      es: 'Integración de datos',
      'pt-br': 'Integração de dados'
    },
    tokens: [
      'Bar', 'Tick', 'Series', 'Period', 'DataLoader', 'LoadRequest', 'LoadResponse',
      'LoadError', 'LoadStatus', 'RequestTicket', 'LoadKind', 'TickOutcome', 'DropReason',
      'before_ts', 'has_more_older', 'generation', 'push_tick', 'set_loader', 'load_latest',
      'load_older', 'retry_load', 'switch_symbol', 'switch_period', 'load_page_size'
    ]
  },
  indicators: {
    title: {
      en: 'Indicators',
      zh: '指标',
      ja: 'インジケーター',
      ko: '지표',
      de: 'Indikatoren',
      fr: 'Indicateurs',
      es: 'Indicadores',
      'pt-br': 'Indicadores'
    },
    tokens: [
      'Ma', 'Ema', 'Vol', 'Macd', 'Boll', 'Kdj', 'Rsi', 'Sma', 'Bbi', 'Bias',
      'Brar', 'Cci', 'Dmi', 'Cr', 'Psy', 'Dma', 'Trix', 'Obv', 'Vr', 'Wr',
      'Mtm', 'Sar', 'Ao', 'Roc', 'Pvt', 'Emv', 'Avp',
      'IndicatorKind', 'IndicatorKey', 'default_params', 'IndicatorId', 'IndicatorBinding',
      'create_indicator', 'create_indicator_on_axis', 'remove_indicator',
      'toggle_indicator_output', 'set_indicator_key', 'open_param_dialog',
      'confirm_param_dialog', 'cancel_param_dialog', 'set_indicator_axis',
      'IndicatorDefinition', 'register_indicator', 'create_registered_indicator',
      'IndicatorParamSpec', 'IndicatorState', 'OutputSpec'
    ]
  },
  overlays: {
    title: {
      en: 'Overlays & Drawing',
      zh: '画线与覆盖物',
      ja: '描画とオーバーレイ',
      ko: '드로잉과 오버레이',
      de: 'Zeichnen & Overlays',
      fr: 'Dessin et Overlays',
      es: 'Dibujo y Overlays',
      'pt-br': 'Desenho e Overlays'
    },
    tokens: [
      'TrendLine', 'Ray', 'HorizontalLine', 'VerticalLine', 'Rect', 'Fibonacci',
      'FibRetracement', 'HorizontalRay', 'HorizontalSegment', 'VerticalRay',
      'VerticalSegment', 'StraightLine', 'PriceLine', 'ParallelChannel',
      'ParallelStraightLine', 'Brush', 'SimpleAnnotation', 'SimpleTag',
      'OverlayStyle', 'SnapOptions', 'overlay_toolbar', 'overlay_toolbar_groups',
      'overlay_style_editor', 'create_overlay', 'select_overlay',
      'delete_selected_overlay', 'set_overlay_locked', 'set_overlay_visible',
      'replace_overlays', 'set_overlay_style', 'set_overlay_text', 'set_overlay_tool',
      'overlay_store', 'serialize_overlays', 'deserialize_overlays',
      'OVERLAY_FORMAT_VERSION', 'color_index', 'line_width', 'line_style',
      'show_labels', 'fill'
    ]
  },
  'api-view': {
    title: {
      en: 'View API Reference',
      zh: 'View API 速查',
      ja: 'View API リファレンス',
      ko: 'View API 빠른 참조',
      de: 'View-API-Referenz',
      fr: 'Référence de l’API View',
      es: 'Referencia de la API de View',
      'pt-br': 'Referência da API View'
    },
    tokens: [
      'new', 'set_data', 'set_turnover', 'set_loader', 'load_latest', 'load_older',
      'retry_load', 'switch_symbol', 'switch_period', 'push_tick', 'set_viewport',
      'scroll_to_real_time', 'zoom_at_coordinate', 'convert_to_pixel',
      'convert_from_pixel', 'visible_range', 'create_indicator',
      'create_indicator_on_axis', 'remove_indicator', 'toggle_indicator_output',
      'set_indicator_key', 'open_param_dialog', 'create_registered_indicator',
      'set_registered_indicator_params', 'add_y_axis', 'update_y_axis', 'remove_y_axis',
      'set_indicator_axis', 'create_overlay', 'replace_overlays', 'set_overlay_style',
      'set_overlay_text', 'overlay_toolbar_layout', 'apply_overlay_toolbar_action',
      'markers', 'replace_markers', 'clear_markers', 'dismiss_marker_detail',
      'set_theme', 'set_theme_overrides', 'toggle_theme', 'set_locale',
      'set_display_options', 'set_chart_style', 'set_tick_formatters',
      'set_tooltip_formatter', 'set_hotkeys', 'event_listener',
      'subscribe_chart_events', 'unsubscribe_chart_events', 'export_svg',
      'frame_stats', 'accessibility_summary', 'handle_input_event'
    ]
  }
};

function guideFile(locale, slug) {
  const dir = locale.dir ? resolve(SITE_DIR, locale.dir, 'guide') : resolve(SITE_DIR, 'guide');
  return resolve(dir, slug + '.md');
}

function readFrontmatter(source) {
  const block = /^---\r?\n([\s\S]*?)\r?\n---/.exec(source)?.[1];
  assert.ok(block, 'frontmatter block');
  return Object.fromEntries(
    block
      .split(/\r?\n/)
      .filter((line) => /^[A-Za-z0-9_-]+:/.test(line))
      .map((line) => {
        const index = line.indexOf(':');
        return [line.slice(0, index), line.slice(index + 1).trim()];
      })
  );
}

function fenceCount(markdown) {
  return (markdown.match(/^```/gm) || []).length;
}

function relativeLinks(markdown) {
  return [...markdown.matchAll(/\]\(([^)#\s]+\.md)(?:#[^)]+)?\)/g)]
    .map((match) => match[1])
    .filter((target) => !target.includes('://'));
}

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

// 词边界匹配：避免 `Ma` 命中 `Macd`、`Cr` 命中 `Create` 之类的子串误判
function tokenPattern(token) {
  return new RegExp('(?<![A-Za-z0-9_])' + escapeRegExp(token) + '(?![A-Za-z0-9_])');
}

test('new guide pages exist in all eight locales with matching titles, H1, fences and links', () => {
  for (const [slug, spec] of Object.entries(PAGES)) {
    const englishFile = guideFile(LOCALES[0], slug);
    assert.ok(existsSync(englishFile), LOCALES[0].code + '/' + slug + ' missing');
    const english = readFileSync(englishFile, 'utf8');
    for (const locale of LOCALES) {
      const file = guideFile(locale, slug);
      assert.ok(existsSync(file), locale.code + '/' + slug + ' missing');
      const source = readFileSync(file, 'utf8');
      const meta = readFrontmatter(source);
      assert.equal(meta.title, spec.title[locale.code], locale.code + '/' + slug + ' title');
      assert.ok(meta.description && meta.description.length > 10, locale.code + '/' + slug + ' description');
      const h1 = /^# (.+)$/m.exec(source)?.[1]?.trim();
      assert.equal(h1, spec.title[locale.code], locale.code + '/' + slug + ' H1');
      assert.equal(
        fenceCount(source),
        fenceCount(english),
        locale.code + '/' + slug + ' code fence parity'
      );
      const dir = dirname(file);
      for (const target of relativeLinks(source)) {
        const name = target.split('/').pop();
        assert.ok(existsSync(resolve(dir, name)), locale.code + '/' + slug + ' link target ' + target);
      }
    }
  }
});

test('new guide pages carry the required technical tokens in every locale', () => {
  for (const [slug, spec] of Object.entries(PAGES)) {
    for (const locale of LOCALES) {
      const file = guideFile(locale, slug);
      assert.ok(existsSync(file), locale.code + '/' + slug + ' missing');
      const source = readFileSync(file, 'utf8');
      for (const token of spec.tokens) {
        assert.match(
          source,
          tokenPattern(token),
          locale.code + '/' + slug + ' missing token: ' + token
        );
      }
    }
  }
});

test('new guide pages avoid the forbidden reference-site keyword and internal records', () => {
  for (const slug of Object.keys(PAGES)) {
    for (const locale of LOCALES) {
      const file = guideFile(locale, slug);
      assert.ok(existsSync(file), locale.code + '/' + slug + ' missing');
      const source = readFileSync(file, 'utf8');
      assert.equal(FORBIDDEN.test(source), false, locale.code + '/' + slug + ' has forbidden keyword');
      assert.equal(/\/(?:superpowers|adr|research)\//i.test(source), false, locale.code + '/' + slug + ' internal link');
      assert.equal(/\/docs\/benchmarks\//i.test(source), false, locale.code + '/' + slug + ' baseline link');
    }
  }
});
