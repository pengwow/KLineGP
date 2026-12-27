---
title: エラーと検証
description: 公開エラー列挙型、検証エントリーポイント、再試行フラグ、コールバックやホストデータが不正な場合のフォールバック規則を説明します。
---

# エラーと検証

このページは公開エラー型と検証エントリーポイントのクイックリファレンスです。KLineGP は失敗を `Result`、`bool`、`Option` の戻り値で表現し、ライブラリレベルのグローバルエラーコールバックやログシステムはありません。ホストはエラーを記録・表示し、再試行可能と示されている場合に再試行します。完全な型定義とドキュメントは [docs.rs/klinegp](https://docs.rs/klinegp) と [docs.rs/klinegp-core](https://docs.rs/klinegp-core) を参照してください。

## 検証エントリーポイント

| エントリーポイント | エラー型 |
|---|---|
| `Bar::validate()` と `Tick::validate()` | `BarError`、`TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` と `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` と `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`、`serialize_overlays`、`deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`；`IndicatorRegistry::build` と View のカスタムインジケーター作成・更新（`create_registered_indicator`、`set_registered_indicator_params`） | `IndicatorDefinitionError`；`IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |

## ドメイン別のエラー型

### バー、ティック、シリーズ

| エラー型 | バリアント |
|---|---|
| `BarError` | `NonFinite { field }`、`InvalidOhlc { open, high, low, close }`、`NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`、`NonFiniteVolume`、`NegativeVolumeDelta` |
| `SeriesError` | `Bar`、`NonIncreasingTimestamp { previous, got }`、`PrependNotOlder { existing_ts, got_ts }`、`InvalidTick`、`TurnoverLength { expected, got }`、`InvalidTurnover { index }` |

`BarError::NonFinite { field }` は問題のフィールド名（`open`、`high`、`low`、`close`、`volume`）を示します。`InvalidOhlc` は `high < max(open, close)` または `low > min(open, close)` のときに 4 つの価格を報告します。`SeriesError` は `Bar` と `InvalidTick` を透過的に包み、タイムスタンプと売買代金の不整合を問題値とともに報告します。

### インジケーター

| エラー型 | バリアント |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`、`NonFinite`、`NotInteger { index }`、`OutOfRange { index }`、`InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`、`Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`、`Invalid(String)` |

`InvalidRelation` が運ぶ関係制約には、MACD の `fast < slow`、SMA の `weight <= period`、AO の `short < long`、SAR の start factor が max factor を超えないことが含まれます。パラメーターダイアログに表示できるローカライズされたメッセージを得るには `IndicatorParamError::localized_message(locale)` を呼び出します。

### オーバーレイと永続化

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`。`InvalidLineWidth` は `0.5..=8.0` の範囲外の値を拒否し、`InvalidColorIndex` は 8 以上のインデックスを拒否します。
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`、および `OVERLAY_FORMAT_VERSION = 1`。`InvalidOverlay` は 0 始まりの `index` とコアの `OverlayError` を `source` として運びます。未知のバージョンは黙ってアップグレードされるのではなく報告されます。

### マーカー

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`；`validate_markers` はリスト全体にわたる id の一意性も確認します。
- マーカーテキストの制限：`label` は最大 32 文字、詳細の `title` は最大 64、`summary` は最大 120、詳細行は最大 8 行で各行最大 160 文字、`color_index` は 8 未満。テキストはトリムされず、空白のみのテキストや制御文字は拒否されます。

### 読み込み、スケール、SVG

- `LoadError { message, retryable }`；同じ組が `LoadStatus::Error { message, retryable }` に現れます。`retry_load` は `retryable` が true のときだけ再試行し、ローダーがなければ再試行は拒否されます。
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`；`ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`。警告はエラーではなく、縮退したスケールとともに返されます。
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`；`NotRendered` は描画済みシーンキャッシュがまだ存在しないときにビューのエントリーポイントだけが生成します。

## 縮退とフォールバック規則

- **フォーマッター：** 空、空白のみ、または制御文字を含むテキストを返す軸ラベルコールバックは組み込みラベルへフォールバックします。空リストを返す `TooltipFormatter` は tooltip を非表示にします。保持された行に空白のみまたは制御文字を含むものがある場合、結果全体が組み込みの 7 行にフォールバックします。先頭の `MAX_TOOLTIP_LINES = 32` 行までが保持されます。
- **マーカー：** 正確にヒットしていない Bar アンカー、プロット外の Point アンカー、プロットより広いバブル、避ける空間がない側は、そのマーカーを現在のフレームだけスキップさせます。ホストのリストは変わりません。古いホバーや固定 id は自動的にクリアされます。
- **読み込み：** generation の不一致はレスポンス全体を `LoadApply::Stale` として破棄します。一致する進行中のリクエストがない重複または偽造レスポンスは副作用なしで `LoadApply::Ignored` になります。`Failed { retryable }` が `retry_load` で再試行できるかを決めます。
- **軸：** 不正な `AxisRange::Fixed` は `Auto` にフォールバックします。正でない Log の下限、または正の基準を持たない Percent スケールは `ScaleWarning` を伴って Linear に縮退します。`add_y_axis` は重複 id や未知のペインに対して `false` を返します。`create_indicator_on_axis` は未知の軸 id を主軸へ正規化します。`convert_*_on_axis` は未知の軸に対してフォールバックせず `None` を返します。
- **永続化：** `overlay_store` は未知のバージョン、不正な Overlay、重複 id、不正な JSON を拒否します。`replace_overlays` と `replace_markers` はまずリスト全体を検証するため、失敗しても以前の状態は変更されません。
- **`Result` 以外のエントリーポイント：** `set_overlay_style`、`set_overlay_text` などの setter は `bool` を返し、失敗時に状態を変更しません。`create_indicator` は不正なキーや未知のペインに対して `None` を返します。

## ホスト側の処理指針

- 再試行を提示する前に `retryable` を確認してください。再試行不可の `LoadError` は恒久的なエラーとして表示します。
- インジケーターのパラメーターダイアログでパラメーターエラーを表示するには `IndicatorParamError::localized_message(locale)` を使用します。
- `UnsupportedVersion` の場合はユーザーの古いファイルを黙って上書きせず、見つかったバージョンと期待するバージョンを報告します。
- 問題のある項目を特定できるよう、エラーのコンテキスト（`index`、`id`、`field`、`kind`）を記録します。
- ホストデータのエラーは入力検証の失敗として扱い、コミットする前にバッチを拒否します。ライブラリのログや panic フックに依存しないでください。

## 制限

- このページは公開エラー型と検証・フォールバックの規約のみを列挙し、docs.rs の API ドキュメントを置き換えるものではありません。
- 一部のランタイム API は型付きエラーではなく `bool` や `Option` を返します。
- `LoadError` は `message` と `retryable` のみを運びます。
- ライブラリはエラーコード列挙型や集中ログシステムを提供しません。

## 関連リンク

- [コアデータ型](api-types.md) — `Bar`、`Tick`、`Series`、`Overlay`、`ChartMarker` とエンベロープ型。
- [View API リファレンス](api-view.md) — ランタイムメソッドの戻り値の型。
- [データ連携](data-integration.md) — 読み込み、generation チケット、`LoadApply` の結果。
- [イベントマーカー](markers.md) — マーカーのテキスト制限と検証。
- [描画とオーバーレイ](overlays.md) — Overlay の検証と `overlay_store` の永続化。
