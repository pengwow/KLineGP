---
title: テーマと外観
description: Theme トークン、ダークとライトのプリセット、ThemeOverrides、ロケール選択、テーマ色とチャートスタイルの分担を説明します。
---

# テーマと外観

KLineGP のテーマはグローバル状態ではなくデータです：ホストはビューを作成するときに `Theme` 値を注入し、後から置き換えたり、2 つのプリセットを切り替えたり、部分的な `ThemeOverrides` を上に重ねたりできます。テーマは軸、グリッド線、ローソク、tooltip、Overlay を着色します。ドキュメントサイトのテーマとは無関係です。

## 位置づけ

- `Theme` はホストが注入し、グローバルなシングルトンではありません。2 つのビューが同時に異なるテーマを使用できます。
- `Theme::dark()` と `Theme::light()` は 2 つの組み込みプリセットです。どちらも上昇/横ばいに赤、下落に緑を使用します。
- テーマは色データのみです。チャートの形状、レイアウト、データ、ロケールを制御しません。

## テーマトークン

`Theme` はちょうど 12 個のトークンを持ちます。各色は `Color { r, g, b, a }` で、チャネルは `0..=255`、アルファは乗算前（ストレート）です。

| トークン | 型 | 意味 |
|---|---|---|
| `bg` | `Color` | 描画領域の背景色。 |
| `grid` | `Color` | グリッド線の色。 |
| `axis_line` | `Color` | 軸線の色。 |
| `axis_text` | `Color` | 軸ラベルのテキスト色。 |
| `up` | `Color` | 上昇および横ばいのローソク色（プリセットでは赤）。 |
| `down` | `Color` | 下落のローソク色（プリセットでは緑）。 |
| `volume_up` | `Color` | 上昇の出来高バーの色。 |
| `volume_down` | `Color` | 下落の出来高バーの色。 |
| `crosshair` | `Color` | 十字カーソルの色。 |
| `tooltip_bg` | `Color` | tooltip の背景色。 |
| `tooltip_text` | `Color` | tooltip のテキスト色。 |
| `series_palette` | `[Color; 8]` | インジケーター、Overlay、マーカーが使う 8 色パレット。 |

`Color` はテーマ、Overlay スタイル、マーカースタイルが共有するコア色型です。`Theme::with_overrides(&ThemeOverrides) -> Theme` は上書きレイヤーを適用した新しいテーマを返し、基本テーマを変更しません。

## 切り替えと上書き

| ビューメソッド | 動作 |
|---|---|
| `theme()` | 現在有効なテーマ（上書きレイヤーを適用した基本テーマ）を返します。 |
| `base_theme()` | 上書きなしの基本テーマを返します。 |
| `theme_overrides()` | 現在の部分的な上書きレイヤーを返します。 |
| `set_theme(theme, cx)` | 基本テーマを置き換え、既存の上書きをその上に適用したままにします。テキストキャッシュをクリアし、シーンキャッシュを無効化し、エンティティを再構築せずに再描画を要求します。 |
| `set_theme_overrides(overrides, cx)` | 部分的な上書きレイヤーを置き換えます。値が同じ場合は `false` を返し、それ以外は有効テーマを再構築し、キャッシュをクリアして再描画します。 |
| `clear_theme_overrides(cx)` | すべての上書きをクリアして基本テーマを復元します。上書きがない場合は `false` を返します。 |
| `toggle_theme(cx)` | プリセット間を切り替えます：ダークはライトへ、それ以外の基本テーマはダークへ。テーマが変わったかどうかを返します。 |
| `is_light_theme()` | 基本テーマが `Theme::light()` と等しいかどうか。上書きはこの検査に影響しません。 |

`ThemeOverrides` は 12 個のテーマトークンを `Option` フィールドとして映します（`series_palette: Option<[Color; 8]>` を含む）。`ThemeOverrides::new()` は空のレイヤーを作成し、`is_empty()` はすべてのフィールドが `None` かどうかを返し、`apply_to(&Theme)` は未設定のトークンが基本値を保持する新しいテーマを生成します。チェーン式の `with_*` ビルダーは個別のフィールドを設定します。`series_palette` はインデックスごとに部分更新されるのではなく、8 色配列全体として置き換えられます。

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

GPUI アダプターはコア色を 1 か所で GPUI 色へ変換します：`rgba(color: Color)` は GPUI の `Rgba`（乗算前の 0.0..=1.0 チャネル）を返し、`hsla(color: Color)` は GPUI の `Hsla` を返し、焼き込まれたテキストランの色に使われます。

## ロケールとフォント

- `Locale::{ZhCn, EnUs}` はサポートされる 2 つの UI 言語を列挙します。`Locale::ALL` は両方を安定した順で返し、既定は `ZhCn` です。
- `locale()` は現在の言語を返し、`set_locale(locale, cx)` は切り替えます。実際の変化があると開いているパラメーターダイアログを再翻訳し、テキストキャッシュをクリアし、シーンを無効化して再描画を要求します。同じ値では `false` を返します。`ChartConfig.locale` は初期言語を設定します。
- ロケールは表示テキストのみに影響します。数値形式は `DisplayOptions`、時刻形式はチャート単位の `ChartTimeZone` で制御され（tooltip の接尾辞は `DisplayOptions.show_timezone_suffix`）、ロケールの影響を受けません。
- `font_family: Option<SharedString>` は `ChartConfig` でフォントファミリーを設定します。`None` は GPUI の既定 `.SystemUIFont` を使用します。`font_family` に実行時 setter はありません。

## テーマ色とチャートスタイル

`ChartStyle` はメインシリーズの描画方法を選択し、テーマ色とは分離されています。`ChartConfig.chart_style` は初期形状を設定し、`chart_style()` はそれを読み取り、`set_chart_style(style, cx)` は実行時に切り替えます。実際の変化はシーンキャッシュを無効にし、再描画を要求するだけです。

| スタイル | 描画 |
|---|---|
| `ChartStyle::CandleSolid` | 実体のローソクと全体の高さのヒゲ。既定で従来の描画です。 |
| `ChartStyle::CandleStroke` | すべてのローソクが中空の輪郭で、ヒゲは実体の周囲に描画されます。 |
| `ChartStyle::CandleUpStroke` | 上昇ローソク（`close > open`）が中空で、それ以外は実体です。 |
| `ChartStyle::CandleDownStroke` | 下落ローソク（`close < open`）が中空で、それ以外は実体です。 |
| `ChartStyle::Ohlc` | 高値-安値の縦棒に左始値・右終値のティックを付け、実体の塗りはありません。 |
| `ChartStyle::Area` | 終値の線と描画領域の下端までの半透明の塗り。孤立した単一点は小さなドットで描画されます。 |

色はテーマが供給します：`up` と `down` がローソクを着色し（`close >= open` は横ばいを含めて上昇として扱います）、`Area` は線に `series_palette[0]` を使用します。チャートスタイルはメインシリーズにのみ影響し、インジケーター出力、軸、出来高ペイン、データには影響しません。

## 制限

- 存在するのは 12 個の `Theme` / `ThemeOverrides` トークンだけで、任意の追加テーマトークンはありません。
- テーマはグローバルではなく、各ビューが所有し、ホストが注入します。
- `OverlayStyle.color` と `MarkerStyle.color` の両方が `OverlayColor` を使用します：8 色 `series_palette` の `Palette(index)`（`0..8`）または任意の RGBA の `Custom(Color)`。`MarkerStyle` は `shape: MarkerShape` も保持します。
- `set_theme` と `toggle_theme` は現在の上書きレイヤーを保持します。プリセットへ完全に戻すには、`clear_theme_overrides` で別途上書きをクリアします。
- `is_light_theme()` は基本テーマを `Theme::light()` と比較します。カスタム基本テーマは `toggle_theme` でダークとして扱われます。

## 関連リンク

- [設定とレイアウト](api-config.md) — `chart_style`、`locale`、`theme_overrides`、`font_family` を含む `ChartConfig` のフィールド。
- [描画とオーバーレイ](overlays.md) — テーマパレットまたはカスタム RGBA 色を使う Overlay スタイル。
- [イベントマーカー](markers.md) — テーマパレットをインデックスするマーカースタイル。
- [軸とフォーマット](axes-and-formatting.md) — テーマ色とは別の表示フォーマット。
