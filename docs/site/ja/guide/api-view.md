---
title: View API リファレンス
description: データロードやビューポート制御からインジケーター、オーバーレイ、マーカー、イベント、エクスポートまで、KLineChartView のメソッドをグループ別にまとめたクイックリファレンスです。
---

# View API リファレンス

このページは、現在のリリースにおける `KLineChartView` の公開メソッドをグループ別にまとめたクイックリファレンスです。各表はメソッド名と 1 行の動作説明を列挙します。完全なパラメーター型、戻り値型、ドキュメントコメントは [docs.rs/klinegp](https://docs.rs/klinegp) にあります。メソッドはソース順ではなく機能領域ごとにグループ化され、ここに列挙されたすべてのメソッドはホストコードから呼び出せます。ウォークスルーは[データ連携](data-integration.md)、[インジケーター](indicators.md)、[描画とオーバーレイ](overlays.md)、[機能](capabilities.md)を参照してください。

一般的なホストのシーケンスは複数のグループを続けて操作します：

```rust
// Data, viewport, indicator and export calls are all plain methods on the view.
view.set_data(series, cx);
view.set_loader(loader);
view.load_latest(cx);
view.scroll_to_real_time(cx);
if let Some(id) = view.create_indicator(
    PaneId(1),
    IndicatorKey::default_for(IndicatorKind::Macd),
    cx,
) {
    view.open_param_dialog(id, cx);
}
let svg = view.export_svg(&SvgExportOptions::default());
```

`bool` を返すメソッドは状態が実際に変わったかどうかを報告します（同じ値、未知の id、実行できないアクションは `false` を返します）。インスタンスを割り当てたりリスト全体を受け取ったりするメソッドは `Option`、`Result`、または新しい id を返します。再描画が必要な変更系メソッドは GPUI の `cx` コンテキストを受け取り自らビューに通知しますが、`push_tick` と `push_bar` は例外で、ビューをダーティとしてマークするだけで、再描画のトリガーはホストに委ねます。

## コンストラクタと状態クエリ

| メソッド | 動作 |
|---|---|
| `new(series, config, theme, cx)` | 初期シリーズ、`ChartConfig`、ベーステーマからビューエンティティを作成します。ウィンドウやルートは作成しません。 |
| `layout()` | 現在のペイン構成（仕切りドラッグはペインの高さ比率を即座に更新します）。 |
| `solved_layout()` | 最新フレームから解決されたレイアウト。初回描画前は `None`。 |
| `maximized_pane()` | 現在最大化されているペイン。完全なレイアウト表示時は `None`。 |
| `axis_layout_options()` | 現在の時間軸の高さ、外部軸の幅、ペイン間隔（論理 px）。 |
| `set_axis_layout_options(options, cx)` | それらの軸レイアウトオプションをアトミックに置き換えます。何かが変わったかどうかを返します。 |
| `state()` | 現在のコアチャート状態：ビューポート、自動追従、クロスヘア、リビジョン。 |
| `viewport()` | 現在のビューポートのスナップショット（論理 px）。 |
| `interaction()` | 現在のコアインタラクション状態（保留中のパン、パン中、クロスヘア、描画中、...）。 |
| `resizing_divider()` | 現在ドラッグ中のペイン仕切りのインデックス。0 はペイン 0 と 1 の間。 |
| `frame_stats()` | 最後に完了した描画の統計（フレームタイミング、ダーティフラグの消費、リアルタイム更新）。 |
| `marker_layout_stats()` | 最後に構築されたシーンからの `MarkerLayoutStats`。シーンキャッシュが存在する前は既定値。マーカー/ビューポートの変更は次の描画前処理の成功後に更新され、シーンキャッシュをクリアするとシーン再構築まで既定値に戻ります。 |
| `text_cache_stats()` | 累積のテキストキャッシュ統計。 |
| `accessibility_summary()` | ローカライズされたアクセシブル要約：銘柄、期間、バー数、オーバーレイ数、選択、アクティブなツール、テーマ。 |

## ペイン

| メソッド | 動作 |
|---|---|
| `create_indicator_pane(key, insert, cx)` | 新しいインジケーターペインとその組み込みインスタンスをアトミックに作成します。`insert: PaneInsert` は `After(PaneId)` または `End`。無効な key、未知の `After` ターゲット、ペイン/インジケーター id の枯渇では `None` を返し、レイアウトと状態は変わりません。 |
| `create_registered_indicator_pane(key, insert, cx)` | 登録済みのカスタム定義から同じアトミック作成を行います。`Result<(PaneId, IndicatorId), IndicatorBuildError>` を返し、未知のターゲットや id 枯渇では `Invalid`。 |
| `remove_pane(pane, cx)` | メイン以外のペインとそのインジケーターを削除します。メインまたは未知の id では `false`。残りのペイン id は振り直されず、最大化中のペインを削除すると先に完全なレイアウトへ戻します。 |
| `set_pane_height_ratio(pane, ratio, cx)` | 設定の高さ比率だけを書き込みます。有限かつ `> 0` の ratio が必要で、変化したかを返し、成功時は `PanesChanged` を発行し、ジオメトリの再解決やインタラクションのリセットは行いません。 |
| `set_pane_maximized(pane, cx)` | 1 ペインを最大化（`Some`）するか完全なレイアウトに戻します（`None`）。一時的な単一ペインのレイアウトだけを解決するため、`layout()` は完全な構成を保持します。変化がない場合や未知のペインでは `false`。 |

`maximized_pane()` は現在最大化中のペイン、または `None` を返します。

## データとロード

| メソッド | 動作 |
|---|---|
| `set_data(series, cx)` | シリーズを置き換えます：ローダーを `Idle` にリセットし、インジケーターを再構築し、キャッシュとクロスヘアをクリアし、通知します。自動追従がビューポートを右端に戻すかどうかを決めます。 |
| `set_turnover(turnover, cx)` | 現在のシリーズの売買代金列を設定または解除し、インジケーターを再構築します。`Result<(), SeriesError>` を返します。 |
| `push_tick(tick)` | バケットに揃えられたティックを形成中のバーに適用します。有効な更新はビューをダーティとしてマークするだけで、通知は決して行いません。 |
| `push_bar(bar, turnover)` | `Series::apply_bar` を通じて完全なリアルタイムバーを適用します。有効な更新はビューをダーティとしてマークするだけで、通知は決して行いません。`Result<BarOutcome, SeriesError>` を返します。 |
| `realtime_status()` | 現在の `RealtimeStatus`：`Idle`、`Unsupported`、`Subscribing`、`Subscribed`、`Error`。 |
| `restart_realtime(cx)` | 現在のセッションを破棄し、現在の銘柄と期間で購読を開始します。ローダーが受理したかどうかを返します。ローダーがない場合やシリーズが空の場合は `Idle` になって `false` を返し、ローダーが購読非対応の場合は `Unsupported` になって `false` を返します。 |
| `stop_realtime(cx)` | 現在の購読セッションを停止し、状態やリソースが実際に解放されたかどうかを返します。状態は `Idle` に戻ります。 |
| `series()` | 現在の `Series` の参照。 |
| `set_loader(loader)` | ロード API が使う非同期の `DataLoader` をインストールします。 |
| `load_latest(cx)` | 最新ページを要求します。ローダーがなければ `false` を返します。 |
| `load_older(cx)` | 1 ページ古い履歴を要求します。ロード済みで、さらに履歴があり、シリーズが空でなく（最初のバーがある）、older リクエストが実行中でないときだけ `true` を返します。 |
| `retry_load(cx)` | 最後の再試行可能な失敗を再試行します。ローダーがない、またはエラーが再試行可能でないとき `false` を返します。 |
| `switch_symbol(symbol, cx)` | 銘柄を切り替えます：シリーズをクリアし、インジケーターを再構築し、ビューポートをリセットし、Latest リクエストを開始します。ローダーがなければ `false` を返します。 |
| `switch_period(period, cx)` | 同じリセット手順で期間を切り替えます。ローダーがなければ `false` を返します。 |
| `apply_load_result(ticket, result, cx)` | ローダーの結果を `RequestTicket` に対して適用し、`LoadApply` の結果（`Stale`、`Ignored`、`Replaced`、`Prepended`、`Failed`）を返します。 |
| `load_status()` | 現在の `LoadStatus`（`Idle`、`Loading`、`Loaded`、`Error`）。 |
| `loader_generation()` | 現在のロード世代。リフレッシュ、切り替え、Latest の再試行で進みます。 |
| `has_more_older()` | ページングのためにさらに古い履歴が利用可能かどうか。 |
| `is_loading_latest()` | Latest リクエストが実行中かどうか。 |
| `is_loading_older()` | 古いページのリクエストが実行中かどうか。 |
| `is_realtime_dirty()` | リアルタイムのティックまたはバー更新が次の prepaint を待っているかどうか。 |
| `load_retry_rect()` | ロードバナーの再試行ヒット領域のキャッシュ（バナーが現在有効な場合）。 |
| `load_banner_layout()` | ロードバナーのレイアウトのキャッシュ。まだ描画されていないか古い場合は `None`。 |

`push_bar` は `push_tick` と同じ規則に従います。有効な更新はビューをダーティとしてマークし保留中の更新を数えるだけで、次のフレームはホストがスケジュールします。ローダーが `subscribe` を実装しており、読み込まれたシリーズが空でない場合、Latest のロード成功時にリアルタイム購読が自動的に開始されます。`set_loader`、`set_data`、`switch_symbol`、`switch_period`、`load_latest`、Latest の `retry_load`、ビューの破棄は現在のセッションを先に破棄します。`load_older` と Older の再試行は購読に触れません。購読の失敗や非対応は `LoadStatus` やシリーズを変更しません。購読状態の変化は他のイベント種別の後に `RealtimeStatusChanged` イベントで報告されます。

## ビューポートと座標

| メソッド | 動作 |
|---|---|
| `set_viewport(viewport, cx)` | プログラムによるビューポート更新。プロット幅が分かるときは合法的な範囲にクランプされます。自動追従を更新し、古いページの自動ロードをトリガーすることがあります。`VisibleRangeChanged` のみを発行し、`ViewportAction` は発行しません。 |
| `scroll_by_distance(pane, distance_px, cx)` | ピクセル距離で水平にスクロールします。正の値は新しいデータへ、負の値は古いデータへ移動します。 |
| `scroll_to_data_index(pane, data_index, cx)` | 連続データインデックス（小数可）を水平中央へスクロールし、ズームレベルを維持します。 |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | UTC ミリ秒のタイムスタンプ（バー間も可）を水平中央へスクロールします。 |
| `scroll_to_real_time(cx)` | 最新データに戻り、自動追従を再び有効にします。 |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | シーンローカルの論理 px の x 座標の周囲でペインをズームします。`factor > 1` は拡大。 |
| `zoom_at_data_index(pane, factor, data_index, cx)` | 連続データインデックスの周囲でズームします。`factor > 1` は拡大。 |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | UTC ミリ秒のタイムスタンプの周囲でズームします。`factor > 1` は拡大。 |
| `convert_to_pixel(pane, data_index, price)` | 最後に構築されたシーンを使って、連続データインデックスと価格をシーンローカルの論理ピクセルに変換します。 |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | UTC ミリ秒のタイムスタンプから始める同じ変換。 |
| `convert_from_pixel(pane, position)` | シーンローカルの論理ピクセルから連続データインデックスと価格への逆変換。 |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | 特定の Y 軸を使って変換します。未知の軸 id は `None` を返します（主軸へのフォールバックなし）。 |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | 特定の Y 軸でタイムスタンプによる同じ変換。 |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | 特定の Y 軸での逆変換。 |
| `visible_range(pane)` | ペインの可視データインデックス範囲。両側に描画される 1 本分のオーバースキャンを含みます。 |
| `zoom_enabled()` | ユーザーのジェスチャーとショートカットでズームできるか。既定は `true`。 |
| `scroll_enabled()` | ユーザーのジェスチャーとショートカットでパンできるか。既定は `true`。 |
| `set_zoom_enabled(enabled)` | ユーザーのホイール/キーボードズームと `ZoomIn`/`ZoomOut` アクションを有効/無効にします。同じ値なら `false` を返し、再描画やクロスヘア・選択のクリアは行いません。プログラムによる `zoom_at_*` は常に利用できます。 |
| `set_scroll_enabled(enabled)` | ユーザーのドラッグ/キーボードパンと `Scroll*` アクションを有効/無効にします。同じ値なら `false` を返し、再描画やクロスヘア・選択のクリアは行いません。プログラムによる `scroll_*` と `set_viewport` は常に利用できます。 |

各 `scroll_*` / `zoom_at_*` メソッドは、`true` を返しビューポートが実際に変わった場合、`VisibleRangeChanged` の後に `ViewportAction` を 1 つ発行します。`zoom_at_*` の kind は `Zoom`、`scroll_*` と `scroll_to_real_time` は `Scroll` です。ペインは明示的に渡されたペインで、`scroll_to_real_time` は実効レイアウトの最初の可視ペインです。`set_viewport` は `VisibleRangeChanged` のみを発行し、`ViewportAction` は発行しません。すべてのイベントと固定のディスパッチ順は[イベント](events.md)を参照してください。

ビューが `ChartLinkGroup` に属している場合（[ビューのリンク](#view-linking-gpui)を参照）、メインペインの可視時間ウィンドウまたはクロスヘアへのローカルな変更は、ジェスチャー、これらのビューポートメソッド、データ/リアルタイム更新、リサイズ、最大化/復元、コンパクト価格軸の切り替え、自動追従の再配置を含め、ローカル状態の更新とローカルイベントの後にブロードキャストされます。ピアはリンクされた状態を内部パスを通じて静かに適用し、既存の `VisibleRangeChanged`/`CrosshairChanged` イベントを自身から発行します。リンクされた適用は `ViewportAction` を発行せず、再ブロードキャストもしません。

## インジケーター

| メソッド | 動作 |
|---|---|
| `indicators()` | 現在の `IndicatorSet`（エントリ、パラメーターキー、出力、出力ごとの可視性）。 |
| `create_indicator(pane, key, cx)` | ペインの主軸に組み込みインジケーターインスタンスを作成します。不正なキーや未知のペインでは `None`。 |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | 特定の Y 軸にバインドした組み込みインスタンスを作成します。未知の軸 id は主軸に正規化されます。 |
| `remove_indicator(id, cx)` | インスタンスを削除します。インジケーターが残らなくなったメイン以外のペインも削除されます。 |
| `toggle_indicator_output(id, output_index, cx)` | 1 つの出力の可視性を反転します（凡例でクリックするのと同じ効果）。 |
| `set_indicator_key(id, key, cx)` | ダイアログ外で組み込みインスタンスのパラメーターキーを置き換えます。出力可視性を保持し、失敗時は古いインスタンスを変更しません。 |
| `open_param_dialog(id, cx)` | インスタンスのパラメーターダイアログを開きます。未知の id やパラメーターのないインジケーターでは `false`。 |
| `confirm_param_dialog(cx)` | ダイアログの値を検証して適用します。不正な入力ではダイアログを開いたままにしエラーを表示します。 |
| `cancel_param_dialog(cx)` | パラメーターを変更せずにダイアログを閉じます。 |
| `param_dialog()` | 現在のパラメーターダイアログ状態、または `None`。 |
| `register_indicator(definition)` | Rust の `IndicatorDefinition` をこのビューのレジストリに登録します。重複した id や不正なメタデータを拒否します。 |
| `indicator_registry()` | ビューのカスタムインジケーターレジストリ（組み込みは列挙されません）。 |
| `create_registered_indicator(pane, key, cx)` | 登録済み定義からペインの主軸にインスタンスを作成します。 |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | 特定の Y 軸にバインドした登録済みインスタンスを作成します（未知の軸 id は主軸にフォールバック）。 |
| `set_registered_indicator_params(id, key, cx)` | 登録済みインスタンスのパラメーターを置き換えます（同じ定義のみ）。失敗時は古いインスタンスを保持します。 |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | 共有読み取り専用カタログの設定・解除（`Arc` が変わった時だけ `true`、再構築や `notify` なし）または参照。 |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | 出力ごとの `IndicatorOutputStyle` を設定・解除・取得。不正または同値なら notify せず `false`、変更時はシーンキャッシュをクリアして notify。 |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | 追加順に `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` を副作用なし（`notify`/キャッシュ変更なし）で読み取り専用にキャプチャ（キャプチャのみ）。 |

## Y 軸

| メソッド | 動作 |
|---|---|
| `y_axes(pane)` | ペインに構成された Y 軸を描画順に返します。最初のものが主軸です。 |
| `y_axis(pane, axis_id)` | 安定した id で構成済みの Y 軸を 1 つ検索します。 |
| `y_axis_layouts(pane)` | 最新レイアウトにおけるペインの軸の解決済み矩形。 |
| `axis_scales(pane)` | 最後に構築されたシーンからの軸ごとの解決済み価格スケール。 |
| `price_scale(pane)` | 最後に構築されたシーンからのペイン主軸の解決済みスケール。 |
| `add_y_axis(pane, axis, cx)` | 実行時に Y 軸インスタンスを追加します。重複した id や未知のペインを拒否します。 |
| `update_y_axis(pane, axis, cx)` | id で既存の Y 軸構成を置き換えます。 |
| `remove_y_axis(pane, axis_id, cx)` | Y 軸を削除します。それに明示的にバインドされているインジケーターは主軸に戻されます。 |
| `set_indicator_axis(id, y_axis_id, cx)` | インジケーターインスタンスをそのペインの Y 軸にバインドします。`None` または未知の id は主軸を意味します。 |

## Overlay とツールバー

| メソッド | 動作 |
|---|---|
| `overlays()` | 描画順ですべての Overlay。 |
| `overlay(id)` | id で 1 つの Overlay を検索。 |
| `selected_overlay()` | プライマリ選択中の Overlay の id、または `None`。 |
| `selected_overlays()` | 描画順のすべての選択 id。非表示のオブジェクトは除外されます。 |
| `select_overlay(id, cx)` | 表示中の Overlay を選択します。 |
| `select_overlays(ids, primary, cx)` | 選択を、重複除去された表示中の id とプライマリ id（選択された最後の id または `None` にフォールバック）でアトミックに置き換えます。 |
| `toggle_overlay_selection(id, cx)` | 選択内の表示中の 1 オブジェクトを切り替えます。追加するとプライマリになります。 |
| `clear_overlay_selection(cx)` | すべての選択をクリアします。 |
| `select_all_overlays(cx)` | 表示中のすべての Overlay を描画順に選択します。 |
| `active_overlay_tool()` | アクティブな一度限りの描画ツール、選択モードでは `None`。 |
| `set_overlay_tool(tool, cx)` | 描画ツールを有効にするか選択モードに戻します。インタラクションの一時状態をリセットし、クロスヘアをクリアします。 |
| `delete_selected_overlay(cx)` | プライマリ選択中の Overlay をロックされていない場合に削除します（レガシーの単一対象 API）。 |
| `delete_selected_overlays(cx)` | 選択中のすべての未ロック Overlay を 1 つの履歴エントリーで削除します。ロックされた選択は残ります。 |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | 選択全体への一括ロック/可視性編集。何かが変わったとき `true` を返します。 |
| `apply_overlay_style_patch_to_selected(patch, cx)` | 選択中のすべての未ロック Overlay に `OverlayStylePatch` を適用します。指定されたフィールドだけが変わります。 |
| `remove_overlay(id, cx)` | 指定 id のロックされていない Overlay を削除します。未知の id やロックされたオブジェクトでは副作用なく `false` を返します。選択中の Overlay を削除すると選択をクリアします。アクティブな描画ツールは維持されますが、描画中の草稿は破棄され、ポインターの一時状態とクロスヘアはリセットされます。`clear_overlays` と異なりロックされたオブジェクトは削除できず、`clear_overlays` はロックされたオブジェクトも削除してアクティブなツールをクリアします。 |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | 一致 id の取得または重複排除した id の削除を行い、ロック中は `skipped_locked`（強制削除なし）、不明 id は `skipped_unknown` に入れます。削除が非空のときだけ `OverlaysChanged` 1 回と最大 1 回の `SelectionChanged` を出し、それ以外は副作用ゼロ。 |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | 検索してから削除します。ロック中を対象外にするには `locked: Some(false)` を指定。`clear_overlays` と違いロック中を強制削除しません。 |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | 選択中の未ロック Overlay に `#RRGGBB`/`#RRGGBBAA` を適用（形式誤りは `Err`、未選択/ロック/未変更は `Ok(false)`）。 |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | 読み取り専用の hex 欄 `Option<Rect>` と `Option<(&str, bool)>`（パネル非表示時は `None`）。 |
| `set_overlay_locked(id, locked, cx)` | ロック状態を設定します。 |
| `set_overlay_visible(id, visible, cx)` | 可視性を設定します。選択中のオブジェクトを隠すと選択も解除されます。 |
| `clear_overlays(cx)` | すべての Overlay（ロックされたものも含む）を削除し、選択とアクティブなツールをクリアします。 |
| `replace_overlays(overlays, cx)` | リスト全体をアトミックに置き換えます。検証失敗時は現在の状態を変更しません。 |
| `create_overlay(kind, anchors, cx)` | データアンカーで完成済みの Overlay を作成し、新しい id を返します。 |
| `set_overlay_style(id, style, cx)` | Overlay のスタイルを置き換えます。不正なスタイル、未知の id、ロックされたオブジェクトでは `false`。 |
| `set_overlay_text(id, text, cx)` | 未ロックのテキスト系 Overlay のテキストを更新します（非空の単一行、最大 160 の Unicode スカラー）。 |
| `editing_overlay_text()` | 現在ホストモーダルの書き戻しを待っているテキスト系 Overlay の id、または `None`。 |
| `begin_overlay_text_edit(id, cx)` | 既存の表示中で未ロックのテキスト系 Overlay のホストモーダル編集状態に入り、undo/redo とジェスチャーをブロックし、`OverlayTextEditRequested` を発行します。 |
| `commit_overlay_text_edit(id, text, cx)` | ホストのテキストを `ChartState::set_overlay_text` で検証して書き込み（1 つの履歴エントリー）、編集状態をクリアし、`OverlaysChanged`、その後 `OverlayTextEditClosed { committed: true }` を発行します。無効/未変更/非表示/ロックのケースは Overlay ガイドに従います。 |
| `cancel_overlay_text_edit(cx)` | 書き込まずに編集状態をクリアし、`OverlayTextEditClosed { committed: false }` を発行します。 |
| `copy_selected_overlays()` | 現在の選択（ロック済み/非表示のオブジェクトを含む）の `Option<OverlayClipboard>` を返します。履歴は変更しません。 |
| `cut_selected_overlays(cx)` | 選択中のすべてのオブジェクトが未ロックの場合に限り、選択をコピーしてアトミックに削除します。それ以外は副作用なく `None`。 |
| `paste_overlays(clipboard, offset, cx)` | バッチを検証し、新しい id を割り当て、相対ジオメトリ/スタイル/テキスト/可視性を保持し、コピーをロック解除して選択し、1 つの履歴エントリーを記録します。新しい id または `OverlayClipboardError` を返します。 |
| `duplicate_selected_overlays(cx)` | クロスヘアとは無関係に、固定の 10 バー相当の時間オフセットでコピーして貼り付けます。 |
| `overlay_hit_at(position)` | シーンローカルの論理点をハンドルと Overlay 本体に対してヒットテストします。 |
| `overlay_handle_rects()` | 選択中の可視 Overlay のハンドル矩形（シーンローカルの論理 px）。 |
| `overlay_toolbar_layout()` | フラットな Overlay ツールバーの読み取り専用レイアウト（ウィンドウローカルの論理 px）。無効、またはまだ描画されていない場合は `None`。 |
| `overlay_toolbar_button_rect(action)` | 最新レイアウトにおける 1 つのツールバーボタンの矩形。 |
| `expanded_overlay_tool_group()` | グループモードが有効でメニューが開いているとき、現在展開中のツールバーグループ。 |
| `toggle_overlay_tool_group(group, cx)` | グループ化ツールバーのメニューを開く、閉じる、または切り替えます。 |
| `close_overlay_tool_group(cx)` | 開いているグループ化ツールバーのメニューを閉じます。 |
| `overlay_grouped_toolbar_layout()` | グループ化ツールバーと開いているメニューの読み取り専用レイアウト。 |
| `overlay_style_editor_layout()` | 選択オーバーレイのスタイルパネルが表示されているときの読み取り専用レイアウト。 |
| `overlay_style_editor_control_rect(action)` | スタイルパネルの 1 つのコントロールの矩形。 |
| `apply_overlay_style_editor_action(action, cx)` | `set_overlay_style` を通じてスタイルパネルのアクションを適用します。 |
| `apply_overlay_toolbar_action(action, cx)` | ツールバーのアクション（選択、ツール、削除、ロック切り替え、テーマ切り替え）を公開 Overlay API を通じて適用します。 |

## 履歴とトランザクション

| メソッド | 動作 |
|---|---|
| `history_depth()` | `(undo_depth, redo_depth)` を返します。 |
| `can_undo()` / `can_redo()` | undo または redo エントリーが 1 つ利用可能かどうか。 |
| `undo(cx)` / `redo(cx)` | 前/次の Overlay と選択のスナップショットを復元します。パラメーターダイアログ、ホストモーダルのテキスト編集、アクティブなポインターセッション、ジェスチャートランザクション、仕切りバーのドラッグの進行中は `false` を返し何もしません。 |
| `clear_edit_history(cx)` | 両方のスタックを破棄します。履歴がない場合は `false` を返します。 |
| `begin_edit_transaction()` | ホストの複数ステップ編集トランザクションを開きます。すでにアクティブな場合や履歴が無効な場合は `false` を返します。 |
| `commit_edit_transaction(cx)` | トランザクション開始以降のすべての編集を 1 つの undo エントリーとしてコミットします。 |
| `cancel_edit_transaction(cx)` | 履歴を記録せずにトランザクション前のスナップショットに復元します。 |

`ChartConfig::history_capacity` は既定で `DEFAULT_HISTORY_CAPACITY`（100）で、`0` は履歴記録を無効にします。ポインタードラッグ、描画、マーキーのジェスチャーは同じトランザクション機構を使用し、選択と履歴の変更は文書化された順序で `SelectionChanged`/`OverlaysChanged`/`HistoryChanged` を発行します。

## ワークスペーススナップショット

ワークスペースの永続化は、ビューのメソッドではなく、クレートルートで再エクスポートされる自由関数（`klinegp::workspace_store`）が提供します：

| 関数 | 動作 |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | Overlays（ネストされた v2 形式）、インジケーター、ペインレイアウトと Y 軸、`chart_style`、`display`、`time_zone`、`theme_overrides` をキャプチャします。データ、ビューポート、選択、アクティブツール、マーカー操作、ロケール、ホットキー、ウィンドウ構造は含みません。固定ゾーンは `WorkspaceTimeZone::Fixed`、IANA 識別子を持つリゾルバーは `WorkspaceTimeZone::Iana` として保存され、その他のカスタムリゾルバーは `WorkspaceError::UnsupportedTimeZone` を返します。 |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | `WorkspaceError` を使った厳密な JSON ラウンドトリップ。`WORKSPACE_FORMAT_VERSION = 2`。v2 文書は `time_zone` を `{"kind":"fixed","offset_minutes":480}` または `{"kind":"iana","identifier":"Asia/Shanghai"}` として保存し、`display` から `timezone_minutes` を除きます。v1 文書（`display.timezone_minutes`）は引き続き読み込め、固定ゾーンへ対応付けて `show_timezone_suffix` を保持し、v2 として書き出されます。v2 の IANA ゾーンを読むには `iana-timezone` feature が必要です。 |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | `RestoreReport` を返すアトミックな復元。すべての検証に合格した後にのみ、キャプチャしたチャートのタイムゾーンと表示オプションを設定します。`RestoreStrategy::Strict` はすべての不整合を拒否し、`SkipUnknown` は未登録のカスタムインジケーターだけをスキップして `skipped_indicators` に報告します。`UnsupportedTimeZone`（カスタムリゾルバー、feature 無効、空または未知の IANA 識別子）や `InvalidDisplay { field, reason }`（v1 の `timezone_minutes`、v2 の `time_zone.offset_minutes`）などの失敗はビューを変更しません。 |

成功した復元は選択、アクティブなツール、パラメーターダイアログ、スタイル入力、マーカーのホバー/ピン、クロスヘア、インタラクションの一時状態、編集履歴をクリアし、保留中のテキスト編集を `OverlayTextEditClosed { committed: false }` でキャンセルし、シリーズデータ、ビューポート、自動追従、ベーステーマ、ロケール、ホットキー、ホストのマーカーを保持します。

## イベントマーカー

| メソッド | 動作 |
|---|---|
| `markers()` | 現在のイベントマーカーをホストの順序で返します。 |
| `replace_markers(markers, cx)` | マーカーリスト全体をトランザクション的に検証して置き換えます。同一のリストは何もしません。失敗時は古いリストとインタラクション状態を変更しません。 |
| `clear_markers(cx)` | マーカーとホバーおよび固定詳細の状態をクリアします。 |
| `marker_layout_stats()` | 最後に成功したシーン構築からのフレームごとの `MarkerLayoutStats`（シーン前は既定値）。フィールドの意味論と不変条件は[イベントマーカー](markers.md)を参照してください。 |
| `hovered_marker()` | 現在ホバー概要を表示しているマーカーの id（あれば）。 |
| `active_marker()` | 詳細カードが固定されているマーカーの id（あれば）。 |
| `dismiss_marker_detail(cx)` | 固定された詳細カードだけを閉じ、マーカーリストは保持します。 |

マーカーは純粋な表示データであり、Overlay およびワークスペーススナップショットとは分離されています。0.8.0 から `ChartMarker.pane` は実効レイアウト内の任意のペインを対象とし（既定 `PaneId(0)`）、形状は `Bubble`/`Dot`/`Flag`、色は `OverlayColor` を使用し、キーボードアクション `PreviousMarker`/`NextMarker`（既定 `[`/`]`）はペイン全体にわたって detail 付きの配置済みマーカーをナビゲートします。固定カードとキーボードナビゲーションは GPUI 専用です。永続化は `klinegp::marker_store` によるホスト側です。意味論と制限は[イベントマーカー](markers.md)を参照してください。

## ビューのリンク（GPUI）

| メソッド | 動作 |
|---|---|
| `link_group()` | 現在の `Option<&ChartLinkGroup>` を返します。ビューがグループに属していない場合は `None` を返します。 |
| `set_link_group(group, cx) -> bool` | グループへの参加、切り替え、離脱を行います。`Some(group)` は（あれば）旧グループから登録解除し、新しいグループにビューの弱参照エンティティを登録し、現在の時間ウィンドウを基準として保存します。`None` は現在のグループから離脱します。ビューがすでに同じ共有グループにいる場合、または `None` を渡したがすでにグループ外の場合は `false` を返します。参加/切り替え/離脱はビューポートやクロスヘアを即座に同期せず、通知も行わず、`ChartState`、シーンキャッシュ、イベントも変更しません。 |

`ChartLinkGroup::new()` は空のグループを作成します。クローンは 1 つのメンバーシップテーブルを共有します（使用できるのはメインスレッドのみ）。`member_count()` は有効なメンバーを報告し、解放されたビューを削除します。メンバーは弱参照エンティティとして保持されるため、グループがビューの寿命を延ばすことはなく、解放されたビューはグループから遅延的に削除されます。グループはホストが作成しホストが保持します（グローバルレジストリはありません）。シリアライズされず、`workspace_store` にも入らず、`ChartEvent` のペイロードの一部になることもありません。同期の契約は[操作とショートカット](interaction.md)を参照してください。

## テーマ、ロケール、表示

| メソッド | 動作 |
|---|---|
| `theme()` | 現在有効なテーマ（ベーステーマと上書きを合成したもの）。 |
| `base_theme()` | 上書きなしのベーステーマ。 |
| `theme_overrides()` | 現在の部分的な上書きレイヤー。 |
| `set_theme(theme, cx)` | ベーステーマを置き換えます。既存の上書きは保持され上部に適用されます。 |
| `toggle_theme(cx)` | ダーク/ライトを切り替えます（ダークからライトへ、それ以外のベーステーマはダークへ）。 |
| `is_light_theme()` | ベーステーマがライトプリセットかどうか（上書きは影響しません）。 |
| `set_theme_overrides(overrides, cx)` | 部分的なトークン上書きを置き換えます。同じ値なら `false` を返します。 |
| `clear_theme_overrides(cx)` | すべての上書きをクリアしベーステーマを復元します。 |
| `locale()` | 現在の UI 言語。 |
| `set_locale(locale, cx)` | UI 言語を切り替え、開いているパラメーターダイアログを再翻訳し、テキスト/シーンキャッシュをクリアします。 |
| `display_options()` | グローバルの表示オプション：価格精度、出来高精度、桁区切り、末尾ゼロの折り畳み、tooltip 接尾辞。銘柄ごとの上書きは `symbol_meta()` で取得します。 |
| `set_display_options(options, cx)` | 表示オプションを置き換えます。同じ値なら `false` を返します。0.9.0 以降タイムゾーンは表示オプションに含まれないため `set_time_zone` を使用してください。 |
| `time_zone()` | 現在のチャート単位の `ChartTimeZone`（既定は `Fixed(TimeZoneOffset::UTC)`）。 |
| `set_time_zone(zone, cx)` | チャート単位のタイムゾーンを置き換えます。同じ値なら `false`（固定オフセットは値で、リゾルバーは `Arc::ptr_eq` で比較）。実際に変わると Scene キャッシュを無効化し、`ui_revision` を増やして通知します。Entity を再構築せず、データ、インジケーター、Overlay、選択、ビューポート、数値フォーマットも変えません。 |
| `symbol_meta()` | 現在の銘柄固有の表示メタデータ。未設定なら `None`。 |
| `set_symbol_meta(meta, cx)` | 銘柄固有のメタデータを置換または解除します。両方の精度フィールドは `0..=MAX_PRICE_PRECISION` にクランプされ、正規化後の値が等しければ `false` を返し、シーンキャッシュの無効化、`ui_revision` の加算、通知を行いません。変更時はキャッシュを無効化し、`ui_revision` を加算して通知し、`true` を返します。シリーズ、インジケーター、ビューポート、オーバーレイは変更しません。 |
| `chart_style()` | 現在のメインチャートスタイル。 |
| `set_chart_style(style, cx)` | メインチャートスタイル（ローソク足、OHLC、エリア、...）を切り替えます。同じ値なら `false` を返します。 |
| `tick_formatters()` | 現在の価格軸/時間軸の目盛りフォーマッター。 |
| `set_tick_formatters(formatters, cx)` | 軸目盛りフォーマッターを置き換えます。未設定の軸は組み込みラベルを維持します。 |
| `tooltip_formatter()` | 現在の OHLC ツールチップフォーマッター。 |
| `set_tooltip_formatter(formatter, cx)` | OHLC ツールチップフォーマッターを置き換えます。未設定なら組み込みの 7 行を維持します。 |
| `hotkeys()` | 現在のホットキーバインディング。 |
| `set_hotkeys(hotkeys)` | ホットキーバインディングを置き換えます。同じバインディングなら `false` を返します。 |

`set_data` と成功した `switch_symbol` は `symbol_meta` をクリアします。`switch_period` は保持し、ローダーがないために拒否された銘柄切り替えでは変更されません。シーンは `DisplayOptions::with_symbol_meta` を使って銘柄精度とグローバルオプションを結合します。`SymbolMeta::display_name` は `accessibility_summary()` にのみ使われ、軸ラベルと tooltip は引き続き数値書式を使用します。

## イベント購読

| メソッド | 動作 |
|---|---|
| `event_listener()` | 現在のホストイベントリスナー。 |
| `set_event_listener(listener)` | リスナーを設定、置換、または解除します。新しくインストールされたリスナーは現在の状態を基準として開始します。 |
| `subscribe_chart_events(handler)` | コールバックを 1 つ追加し、購読 id を返します。コールバックは同期的に実行され、ビューを変更してはなりません。 |
| `unsubscribe_chart_events(id)` | 1 つの購読を削除します。未知の id では `false` を返します。 |
| `clear_chart_event_subscriptions()` | すべてのコールバックを削除し、削除された数を返します。 |
| `chart_event_subscription_count()` | ビューに現在登録されているコールバックの数。 |

## 入力とエクスポート

| メソッド | 動作 |
|---|---|
| `handle_input_event(event, cx)` | 1 つのコア `InputEvent` をマルチペインのインタラクションステートマシンに渡します。イベントが消費されたかどうかを返します。 |
| `export_svg(options)` | 最後に構築されたシーンを単体の SVG 文字列としてエクスポートします。まだシーンが描画されていない場合は `NotRendered` を返します。 |

## 制限

- このページは `KLineChartView` のみを扱います。`klinegp-core` クレートの型とメソッド（データ、インジケーター、オーバーレイ、レイアウト、シーン）は [docs.rs/klinegp-core](https://docs.rs/klinegp-core) および下記のガイドで文書化されています。
- テスト専用の `*_for_tests` ヘルパーはテスト機能の背後でコンパイルされ、ここでは意図的に省略しています。
- シグネチャはインラインで展開していません。パラメーター型が不明な場合は、docs.rs で現在のリリースの正確なシグネチャを確認してください。
- 構成は通常、構築時に `ChartConfig` で行います。実行時のセッター（`set_theme_overrides`、`set_locale`、`set_display_options`、`set_chart_style`、`set_hotkeys`、...）は値が実際に変わらない場合 `false` を返します。
- `push_tick`、`push_bar`、`set_hotkeys` は自ら再描画を要求しません。リアルタイムのティックや完全なバーの次のフレームはホストがスケジュールし、ホットキーのキーマッチングはホストが構成します。
- `link_group()` / `set_link_group()` は GPUI の `KLineChartView` にのみ存在し、TUI にリンクはありません。`marker_store` の関数はビューメソッドではなくフリー関数です。
- ワークスペース永続化は GPUI 専用です。TUI は対称の `time_zone()` / `set_time_zone(zone) -> bool` ホスト API を提供し（次に描画されるフレームで新しいゾーンのシーンを再構築します）、ワークスペースストアもインタラクティブなタイムゾーン選択 UI も持ちません。どちらのレンダラーもタイムゾーン選択ピッカーを追加しません。

## 関連リンク

- [データ連携](data-integration.md) — データメソッドの背後にあるローダー、ティック、切り替えの動作。
- [インジケーター](indicators.md) — 組み込みカタログ、凡例、パラメーターダイアログ。
- [描画とオーバーレイ](overlays.md) — Overlay ツール、スタイル、`overlay_store` の永続化。
- [機能](capabilities.md) — 完全な機能インターフェースと既知の境界。
- [操作とショートカット](interaction.md) — `ChartLinkGroup` の同期規則と既定の `[`/`]` マーカーバインディング。
- [イベントマーカー](markers.md) — マーカーのペイン、形状、統計、`marker_store`。
