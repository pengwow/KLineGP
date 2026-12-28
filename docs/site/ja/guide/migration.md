---
title: バージョンと互換性
description: バージョン方針、0.2.0 における ChartEvent と Layer の破壊的変更、新しいイベントマーカー API、アップグレード手順を説明します。
---

# バージョンと互換性

KLineGP はセマンティックバージョニングに従います。現在のリリースは `0.2.0`（2026-12-25）で、最初の公開リリースは `0.1.0`（2026-12-22）でした。バージョンがまだ 1.0 未満のため、マイナーリリースに破壊的な API 変更が含まれることがあります。このページでは `0.2.0` で変わった内容、どの変更がソースレベルで破壊的か、ホストをアップグレードする方法を説明します。

## バージョン方針

- リリースは `SemVer` に従います。`1.0.0` より前はマイナーリリースに破壊的な API 変更が含まれることがあり、パッチリリースは修正用に予約されています。
- 現在のバージョンは `0.2.0`（2026-12-25 リリース）、最初の公開バージョンは `0.1.0`（2026-12-22 リリース）です。
- バージョン履歴とリリースごとの注記はリポジトリの [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) にあります。
- リリース済みバージョンの API シグネチャは [docs.rs/klinegp](https://docs.rs/klinegp) と [docs.rs/klinegp-core](https://docs.rs/klinegp-core) に公開されています。

## 未リリースの 0.3 互換性

次のマイナーリリース（0.3、未リリース）では、以下のソースコードレベルの変更が入ります。現在公開されているバージョンは引き続き `0.2.0` です。

- `ChartEvent`、`Layer`、`HotkeyAction`、`OutputDraw`、`Period` が `#[non_exhaustive]` になりました。下流コードの網羅的な match にはワイルドカードの腕（`_`）を追加してください。
- `Period` に `Second1`、`Second5`、`Second15`、`Second30`、`Year1`、`Custom(PeriodSpec)` が追加され、新しい公開型 `PeriodSpec { unit: PeriodUnit, span: u32 }` と `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }` が導入されます。`"Min1"` などの既存の期間 JSON は読み込めます。カスタム期間は外部タグ形式 `{"Custom":{"unit":"Minute","span":2}}` を使用します。`Custom(PeriodSpec)` がデータを持つため、`Period` はフィールドなしの列挙型ではなくなりました。`period as u8` のような整数キャストはコンパイルできなくなります。下の `tag` マッピングのような明示的な `match`、`label()`、または serde に置き換えてください。
- `DisplayOptions` の `price_precision` と `group_thousands` の間に `volume_precision: Option<u8>` が追加されます。完全な構造体リテラルにはフィールドを追加するか、`..Default::default()` を使用してください。網羅的な分解パターンも同様に、フィールドを追加するか `..` を使用してください。
- `SymbolMeta` は core クレートとファサードから公開され、ビューに `set_symbol_meta(meta, cx)` と `symbol_meta()` が追加されます。`set_symbol_meta` はどちらの精度フィールドも `0..=12` にクランプします。正規化後の値が同じ場合は `false` を返し、シーンキャッシュの無効化、`ui_revision` の加算、通知は行いません。変更時はキャッシュを無効化し、`ui_revision` を加算して通知します。`set_data` と成功した `switch_symbol` はメタデータをクリアし、`switch_period` は保持し、ローダーがないために失敗した銘柄切り替えでは変更しません。`SymbolMeta::display_name` はアクセシビリティ要約にのみ影響します。`DisplayOptions::with_symbol_meta` が唯一の結合入口で、銘柄の精度を優先し、グローバルオプションをフォールバックにします。
- `ChartConfig` の末尾に 2 つの `bool` フィールド `zoom_enabled` と `scroll_enabled` が追加され、どちらも既定で `true` です。完全な構造体リテラルには両方のフィールドを追加するか、`..Default::default()`（または `ChartConfig::single_pane()` などの別の基点）を使用してください。網羅的な分解パターンも同様に追加するか `..` を使用してください。どちらも実行時にビューの getter/setter で再描画なしに切り替えられます。`PaneInsert` と新しいペイン、オーバーレイ、ビューポートのメソッドは追加 API です。`overlay_store` JSON のバージョンは変わりません。
- `ChartEvent`（すでに `#[non_exhaustive]`）は `RealtimeStatusChanged` の後に 4 つのバリアントを追加します：`PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`、`ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`、`CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }`、`PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`。新しい公開型 `ViewportActionKind { Zoom, Scroll }` も追加されます。ワイルドカードの腕を持つ既存の match は引き続きコンパイルでき、既存の 7 種類のイベントと `RealtimeStatusChanged` の意味と相対順は変わりません。`set_pane_height_ratio` は成功時に `PanesChanged` を発行するようになりました。プログラムによる `zoom_at_*` と `scroll_*`（`scroll_to_real_time` を含む）は、ビューポートが実際に変わった場合に `VisibleRangeChanged` の後に `ViewportAction` を発行します。`set_viewport` は引き続き `VisibleRangeChanged` のみを発行します。Cargo、バージョン、`overlay_store` に変更はありません。

移行例：

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## 0.2.0 の破壊的変更

`0.2.0` リリースは読み取り専用のイベントマーカーレイヤーを追加し、網羅的にマッチングする下流コードに対して 2 つのソースレベルの破壊的変更をもたらします：

- `ChartEvent` に 2 つの新しいバリアント `MarkersChanged` と `MarkerInteractionChanged` が追加されました。`ChartEvent` に対する下流の網羅的 `match` には、両方のバリアントの分岐またはワイルドカードアームを追加する必要があります。
- `Layer` に新しい `Marker` バリアントが追加されました。`Layer` に対する下流の網羅的 `match` には `Layer::Marker` 分岐を追加する必要があります。マーカーのバブルは `Layer::Marker` に描画され、引出線は `Layer::Overlay`、詳細カードは `Layer::Tooltip` に残ります。
- イベントのディスパッチ順は並べ替えではなく拡張されました：元の 5 種類のイベントは相対順を維持し、2 つのマーカーイベントは `OverlayToolChanged` の後に追加され、先に `MarkersChanged`、次に `MarkerInteractionChanged` が来ます。イベントスナップショットはマーカーのリビジョンとマーカーインタラクション id だけを保存します。

## 0.2.0 で追加されたもの

- `klinegp-core` と `klinegp` ファサードの両方からエクスポートされる読み取り専用マーカー型とヘルパー：`ChartMarker`、`MarkerId`、`MarkerAnchor`（`Bar` と `Point`）、`MarkerSide`（`Above` と `Below`）、`MarkerStyle`（テーマパレットのインデックス 0..8）、`MarkerDetail`、`MarkerError`、および `validate_markers` と、バブル、カード、フレームのレイアウトおよびヒットテスト用ヘルパー。
- 新しいビューのマーカー API：

| ビューメソッド | 動作 |
|---|---|
| `markers` | 現在のマーカーをホスト順で返します。ホストがリストを提出するまでは空です。 |
| `replace_markers` | 完全なマーカーリストをトランザクション的に検証して置き換えます。同一のリストは no-op です。 |
| `clear_markers` | マーカーとホバー/固定詳細状態をクリアします。 |
| `hovered_marker` | 現在ホバー要約を表示しているマーカー id（存在する場合）。 |
| `active_marker` | 詳細カードが固定されているマーカー id（存在する場合）。 |
| `dismiss_marker_detail` | マーカーリストを変更せず、固定された詳細カードだけを閉じます。 |

- `preview-web` の単一チャートワークベンチは、「Example markers · not strategy signals」/「示例标记，非策略信号」とラベル付けされた合成のホスト所有サンプルマーカーを表示します。マトリックスビューとデスクトッププレビューは変わりません。
- `0.2.0` は狭いビューポート向け価格軸の公開項目も追加します。`COMPACT_PRICE_AXIS_BREAKPOINT`、`COMPACT_PRICE_AXIS_WIDTH`、`PriceAxisStyle`、`_with_style` 接尾辞を持つシーンビルダーヘルパーなどです。完全なリストは CHANGELOG と docs.rs にあります。

## アップグレード手順

1. 依存バージョンを更新します。`klinegp = "0.2.0"` を使用し、`gpui = "=0.3.0"` を固定します。計算カーネルだけが必要なホストは `klinegp-core = "0.2.0"` に依存してもかまいません。
2. `ChartEvent` の網羅的マッチに 2 つのマーカーバリアント（またはワイルドカードアーム）を追加して修正し、`Layer` の網羅的マッチがある場合は `Layer::Marker` 分岐を追加します。
3. イベントマーカーを使用しない場合、他の変更は必要ありません。新しいイベントやシーンプリミティブは届かず、既存の `SimpleAnnotation` / `SimpleTag`、描画ツール、スタイルエディター、グループ化ツールバー、`overlay_store` v1 JSON、`TooltipFormatter` の動作は変わりません。
4. マーカーを採用する場合は、[イベントマーカー](markers.md)と[イベント](events.md)を読み、`replace_markers` でデータを提出してください。マーカーは読み取り専用の表示データで、`overlay_store` には書き込まれないことに注意してください。
5. 追加の完全なリストは CHANGELOG と docs.rs を確認してください。`overlay_store` v1 JSON に移行は不要です。

`ChartEvent` の網羅的マッチの修正は次のようになります：

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## 互換性とプラットフォーム

- ツールチェーン：Rust 1.100.0（edition 2024）。GPUI は `gpui = "=0.3.0"` に固定されています。
- リリース環境の検証：macOS arm64 のみ。他のプラットフォームは検証されていません。
- ライセンス：Apache-2.0。
- 永続化：`overlay_store` v1 JSON は変わらず、移行は不要です。

## 0.1.0 より前

以前の公開 API は存在しなかったため、`0.1.0` より前のバージョンに対する移行の約束はありません。

## 関連リンク

- [はじめに](getting-started.md) — `0.2.0` をインストールし、固定されたツールチェーンを揃える。
- [機能](capabilities.md) — 全機能面と既知の境界。
- [イベントマーカー](markers.md) — マーカーのデータモデル、検証、インタラクション、制限。
- [イベント](events.md) — `ChartEvent` のペイロード、ディスパッチ順、サブスクリプション。
