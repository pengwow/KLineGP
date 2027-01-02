---
title: 機能
description: KLineGP の機能マップ。データ、チャート、インジケーター、描画、軸、イベント、テーマ、エクスポート、パフォーマンス、全体的な制限をまとめます。
---

# 機能

このページは KLineGP の機能を領域ごとに整理し、各領域を詳しく扱うガイドを示します。あわせて、ホストとライブラリの責務、すべての組み込みに共通する全体的な制限も説明します。

## 機能マップ

| 領域 | できること | ガイド |
| --- | --- | --- |
| データと読み込み | `Series` に確定済みバーと形成中のバーを保持し、固定・秒/年・カスタムの `Period` バリアントに対応します。`push_tick` と `Tick` でリアルタイム更新を統合し、`push_bar` で完全なバーを適用し、`DataLoader::subscribe` を通じてリアルタイムの `Tick`/`Bar` 更新を自動購読します。`DataLoader` のリクエスト世代番号と再試行状態で履歴を非同期にページングします。 | [データ連携](data-integration.md)、[コアデータ型](api-types.md) |
| ティック集約 | 個別の `TradeTick` 取引を、独立した `klinegp-agg` クレートで複数期間の OHLCV `Bar` 値に変換します。固定の公称期間バケットは UTC エポックに揃い、暦期間は `ChartTimeZone`（既定は固定 UTC オフセット、オプションの `iana-timezone` feature で IANA/DST）に従います。不正、非取引時間、重複、順序外のティックは副作用なしで決定的に報告されます。組み込みの取引暦、休日テーブル、ネットワークフィード、永続化はありません。 | [ティック集約](aggregation.md) |
| チャートとペイン | 4 ペインの分析レイアウトまたは単一ペインを使用し、`ChartStyle` で 6 種類のメインチャート形状を切り替え、実行時にインジケーターペインを作成・削除し、ペインの高さ比率を設定して最大化/復元し、最新価格の線を表示し、クロスヘアのツールチップをホバー表示し、`zoom_enabled` / `scroll_enabled` でユーザーのズームとスクロールを制御します。`LOD` と `64-bar` ブロック要約で応答性を保ちます。 | [設定とレイアウト](api-config.md)、[View API リファレンス](api-view.md)、[パフォーマンス](performance.md) |
| ターミナル TUI | 公開 `klinegp-tui` crate で同じ core シーンを端末に描画し、truecolor・256 色・16 色・単色パレット、点字サブセル幾何、CJK 対応テキストを利用します。または `klinegp` CLI を CSV または合成データで実行します。キーボードの十字カーソル、ツールチップと凡例の値、クリックまたはキーボードで選択されるホスト提供の読み取り専用 Overlay と Marker、再生/速度/テーマ/期間/リセット操作、ホスト駆動の `apply_tick`/`apply_bar` 更新は[ターミナル TUI](terminal.md)で説明します。`--play`、`--speed`、`--theme` は CLI フラグで、`--once`/`--ansi` のスナップショットは安定しています。0.8.0 から TUI はすべてのペインで Bubble/Dot/Flag 形状とパレットまたはカスタム RGBA 色（端末のカラーモードで量子化されます）のマーカーをレイアウトし、ホバー用にヒットテストします。固定のマーカー詳細カード、キーボードマーカーナビゲーション、`ChartLinkGroup` リンクは GPUI 専用で、`marker_store` は CLI/TUI に配線されていないホスト側の永続化ファサードです。TUI は編集、パラメーターダイアログ、リアルタイムフィードを持たない読み取り専用の分析レンダラーのままです。TUI はチャート単位のタイムゾーン用に `time_zone()` / `set_time_zone(zone)` のホスト API を公開しますが、インタラクティブなタイムゾーン選択 UI や CLI フラグはありません。 | [ターミナル TUI](terminal.md)、[はじめに](getting-started.md)、[Web デモ](web-demo.md) |
| インジケーター | 27 種類の組み込みインジケーター、またはコンパイル時 Rust カスタム指標（共有読み取り専用 `IndicatorCatalog` による View 間共有も可）を使い、Step/Band 出力、出力ごとのスタイル上書き、スナップショットのキャプチャ、凡例トグル、パラメーターダイアログ、Y 軸バインドを利用できます。 | [インジケーター](indicators.md)、[カスタムインジケーター](custom-indicators.md) |
| 描画とオーバーレイ | 18 種類の組み込みツールで描画し、スナップ付きでアンカーを編集し、プラットフォーム修飾キーのクリックによる複数選択、Shift+ドラッグのマーキー選択、グループドラッグ、一括のロック/可視性/スタイル/削除、トランザクション付き undo/redo（`history_capacity`）、`PasteOffset::{Auto, None, Data}` を使ったバージョン付きクリップボードのコピー/カット/ペーストと複製、ホストモーダルのテキスト編集（`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`。0.7.0 では IME ゲートが失敗したためインラインエディターは出荷されません）、ツールバーのグループ化、`overlay_store` v2 JSON としての保存に対応します。 | [描画とオーバーレイ](overlays.md)、[View API リファレンス](api-view.md) |
| ワークスペーススナップショット | Overlays、インジケーター、ペインレイアウト/Y 軸、チャートスタイル、表示オプション、チャートタイムゾーン、テーマ上書きをバージョン付き `workspace_store` v2 JSON（v1 も引き続き読み込み）でキャプチャしアトミックに復元します。`RestoreStrategy::Strict` または `SkipUnknown` を選べ、検証失敗はビューを変更しません。 | [描画とオーバーレイ](overlays.md)、[View API リファレンス](api-view.md) |
| 軸と表示 | 1 ペインに Linear / Log / Percent の複数 Y 軸を配置し、`AxisLayoutOptions` と `DisplayOptions` を調整し、`AxisTickFormatters` と `TooltipFormatter` でラベルを整形し、`format_big_number`（`BigNumberStyle`）で大きな数を整形します。 | [軸とフォーマット](axes-and-formatting.md) |
| タイムゾーンと DST | 既定では固定 UTC オフセットを使い、チャート単位の `ChartTimeZone` を固定オフセットまたはホストの `TimeZoneResolver` に設定できます。省略可能な `iana-timezone` feature を有効にすると、同梱の jiff tzdb で IANA ゾーンと DST を利用できます。時間軸ラベル、十字カーソルのバブル、tooltip の時刻と接尾辞はタイムスタンプごとに独立して解決されるため、春の切り替えと秋の戻りは bar ごとに表示されます。GPUI は `ChartConfig.time_zone` / `set_time_zone`、TUI は `TuiApp::time_zone()` / `set_time_zone` を提供します。 | [軸とフォーマット](axes-and-formatting.md) |
| イベントとマーカー | 16 個の `ChartEvent` バリアント（状態バッチ、`HistoryChanged`、ジェスチャー/アクションイベント、`CustomHotkey`、2 つのホストモーダルテキスト編集イベント）を `ChartEventListener` で購読し、ホスト所有の読み取り専用 `ChartMarker` アノテーションを実効レイアウト内の任意のペインに Bubble/Dot/Flag 形状、パレットまたはカスタム RGBA 色、ホバー概要と固定詳細カード（GPUI）、`[`/`]` キーボードナビゲーション（GPUI）、フレームごとの `MarkerLayoutStats`、厳密な `marker_store` v1 JSON で表示できます。GPUI ビューのグループをリンクすると、メインペインの時間ウィンドウとクロスヘアがミラーされます。 | [イベント](events.md)、[イベントマーカー](markers.md)、[操作とショートカット](interaction.md) |
| ビューのリンク（GPUI） | 複数の `KLineChartView` エンティティを 1 つの `ChartLinkGroup` に入れ、ビューと期間をまたいでメインペインの可視時間ウィンドウとクロスヘアを時刻ベースでミラーします。アタッチはパッシブで、ピアは通常の状態パスを通じて静かに適用し、リンクされるのはメインペイン/時間軸のみで、グループは弱参照メンバーのみを保持します。 | [操作とショートカット](interaction.md)、[View API リファレンス](api-view.md) |
| テーマとロケール | ダーク/ライトの `Theme` プリセットを切り替え、`ThemeOverrides` で個別のトークンを上書きし、`Locale` を選び、`ChartStyle` にフォントファミリーを組み合わせます。 | [テーマと外観](theming.md) |
| エクスポートとアクセシビリティ | `export_svg` で解決済みシーンをエクスポートし、`accessibility_summary` を読み取り、ホットキーでキーボードからチャートを操作します。 | [View API リファレンス](api-view.md) |
| パフォーマンスと規模 | 4 段階の `LOD`、`64-bar` ブロック要約、インジケーターの増分同期、`P95` 予算を持つ P7/P8/P10 回帰ゲートにより、100k から 1M 本のバーに対応します。 | [パフォーマンス](performance.md) |

## ホストの責務

- ホストはウィンドウ、GPUI エンティティ、レイアウト、すべての市場データを所有します。`Entity<KLineChartView>` を作成して自身の状態に保持し、チャートを配置する場所を決めます。
- KLineGP はチャートビュー、シーン構築、入力処理、描画を受け取った境界内で提供します。ウィンドウを開いたりホストのレイアウトを組んだりはしません。
- 市場データフィードやネットワーククライアントは組み込まれていません。ホストが `Series`、`DataLoader`、`Tick` でデータを注入し、リアルタイム更新には `push_tick` または `push_bar` を呼び出します。必要に応じて `DataLoader::subscribe` を実装すると、ビューがリアルタイム購読セッションを自動的に駆動できます。
- このリポジトリの Web プレビューとデスクトッププレビューは合成データのみを使用します。

## 全体的な制限

- **タイムゾーン：** 時間ラベルはタイムスタンプごとに解決されるチャート単位の `ChartTimeZone` を使います。固定オフセットは既定で動作し、IANA/DST 規則には既定無効の `iana-timezone` feature またはホストの `TimeZoneResolver` が必要です。インタラクティブなタイムゾーン選択 UI、tzdb のオンライン更新、取引セッションやローカル時刻でのバケット整列はありません。`Bar.ts` は UTC ミリ秒のままで、DST の終了時はローカルラベルが繰り返されることがあります。[軸とフォーマット](axes-and-formatting.md)を参照してください。
- **データ：** 実際の市場データソースやネットワーククライアントはありません。ホストがフィードを統合し、リアルタイム更新のために `DataLoader::subscribe` を実装します。ビューは購読ライフサイクルを自動的に駆動できます。[データ連携](data-integration.md)を参照してください。
- **拡張性：** カスタムインジケーターはコンパイル時のみです。スクリプト/DSL/Python、動的ライブラリ、ホットリロード、カスタムグラフィックはなく、カスタムの Overlay/グラフィック登録も利用できません。`indicator_snapshots()` はインジケーター状態をキャプチャし、`workspace_store` は一括のワークスペース復元（インジケーター、Overlays、ペインを含む）を担当します。ファイル I/O とストレージはホストコードのままです。[カスタムインジケーター](custom-indicators.md)と[描画とオーバーレイ](overlays.md)を参照してください。
- **エクスポート：** `export_svg` はシーンレベルの SVG 文字列のみを返します。PNG/JPEG/BMP のビットマップエクスポートはありません。[View API リファレンス](api-view.md)を参照してください。
- **イベント：** `ChartEvent` は 16 バリアントです：10 種類の状態バッチイベント、3 種類のジェスチャー/アクションイベント（`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`）、単独の `CustomHotkey`、2 種類のホストモーダルテキスト編集イベント（`OverlayTextEditRequested`/`OverlayTextEditClosed`）。優先度、フィルタリング、非同期キューはなく、リスナーは登録順に同期的にブロードキャストします。[イベント](events.md)を参照してください。
- **イベントマーカー：** マーカー層は読み取り専用で、実効レイアウトに存在する任意のペインを対象とします（既定 `PaneId(0)`）。形状は `Bubble`（既定）、`Dot`、`Flag` で、色は `OverlayColor::Palette` または `Custom` RGBA です。高密度のマーカーはプロットの端でスキップされることがあります。`[`/`]` キーボードナビゲーションと固定詳細カードは GPUI 専用です（Tab フォーカスやマーカー単位のアクセシビリティ意味論はありません）。TUI は固定カードやキーボードマーカーナビゲーションなしでマルチペインマーカーを描画・ヒットテストし、`marker_store` v1 はホスト側の永続化で、マーカーは `overlay_store` にもワークスペーススナップショットにも入りません。[イベントマーカー](markers.md)を参照してください。
- **ビューのリンク：** `ChartLinkGroup` は GPUI アダプターにのみ存在し（`klinegp` が再エクスポート）、TUI ではサポートされず、メインペインの可視時間ウィンドウとクロスヘアのみを同期します。ペイン、Overlay、マーカー、選択、アクティブツール、テーマ、インジケーター、履歴、ビューポートアクション、ホストイベントはリンクされません。ウィンドウ間/プロセス間の同期もグローバルレジストリもなく、グループはシリアライズされず、`ChartEvent` ペイロードの一部にもなりません。[操作とショートカット](interaction.md)を参照してください。
- **テキスト編集：** 0.7.0 は IME ゲートに合格しなかったため、ホストモーダルの書き戻しパスのみを出荷します。インラインエディター、IME 合成、複数行、リッチテキストはありません。テキストは最大 160 の Unicode スカラーです。[描画とオーバーレイ](overlays.md)を参照してください。
- **プラットフォーム：** リリースチェックと公開は Linux x86_64（`ubuntu-latest`）で実行されます。CI は Linux x86_64 と Windows x86_64 でワークスペースのビルドと `klinegp-core`・GPUI のヘッドレステストを実行します。実ウィンドウ検証とパフォーマンス予算のベースラインは引き続き `macOS arm64` のみです。

## 次のステップ

- [はじめに](getting-started.md)：crate をインストールし、最初のウィンドウを開きます。
- [組み込み](embedding.md)：チャートエンティティをマウントし、データを注入し、イベントを購読します。
- [View API リファレンス](api-view.md)：このマップの各機能に対応する実行時メソッド。
- [パフォーマンス](performance.md)：ワークロード、計測方法、回帰ゲート。
