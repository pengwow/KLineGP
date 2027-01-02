---
title: Tipos de dados principais
description: Referência em nível de campo para os tipos de dados, indicador, Overlay, marcador, layout, escala, tema, exibição, evento e workspace exportados por klinegp-core.
---

# Tipos de dados principais

Esta página é uma referência rápida em nível de campo para os tipos-chave exportados por `klinegp-core` e reexportados pela fachada `klinegp`. Tipos de dados, indicador, Overlay, marcador, layout, escala, tema, exibição e evento são agrupados em tabelas com seus campos e semânticas centrais. As assinaturas completas e cada método ficam em [docs.rs/klinegp-core](https://docs.rs/klinegp-core) e [docs.rs/klinegp](https://docs.rs/klinegp).

## Fachada e organização dos módulos

- `klinegp::core` reexporta o crate `klinegp-core`, incluindo seus módulos e tipos de nível superior.
- `klinegp::gpui_adapter` expõe a camada adaptadora do GPUI 0.3 (`KLineChartView`, o elemento de gráfico, o painter e o cache de texto).
- Tipos centrais e do GPUI comuns são reexportados diretamente da raiz do crate `klinegp`, então o código do host normalmente depende apenas de `klinegp`.
- A fachada `overlay_store` fornece persistência versionada de Overlays em JSON: `serialize_overlays`, `deserialize_overlays`, `OVERLAY_FORMAT_VERSION` e `OverlayEnvelope`.
- A fachada `marker_store` (nova na 0.8.0) fornece persistência versionada de marcadores de eventos em JSON: `serialize_markers`, `deserialize_markers`, `MARKER_FORMAT_VERSION` (1) e `MarkerEnvelope`; é um codec puro e não grava arquivos nem toca em uma visualização. `ChartLinkGroup` é definido no adaptador GPUI e reexportado por `klinegp`. Os contratos de fuso horário `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` e, com a feature `iana-timezone`, `IanaTimeZone`/`IanaTimeZoneError` são exportados por `klinegp-core` e pela raiz do crate `klinegp`; `WorkspaceTimeZone` é definido em `workspace_store` e reexportado por `klinegp`.

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## Tipos de dados e carregamento

| Tipo | Campos e semântica |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`. `ts` está em milissegundos UTC. A validação exige valores finitos, `volume >= 0`, `high >= max(open, close)` e `low <= min(open, close)`. O layout em memória tem 48 bytes. |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`. `ts` é o timestamp de início do bucket alinhado pelo feed a montante; `volume_delta` deve ser finito e não negativo. |
| `Period` | Enum `#[non_exhaustive]`: `{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`. `PeriodSpec` é `{ unit: PeriodUnit, span: u32 }`; `PeriodUnit` é `{ Second, Minute, Hour, Day, Week, Month, Year }`. `nominal_ms()` retorna `Some(ms)` para períodos de comprimento fixo (`Second*`, `Min*`, `Hour*`, `Day1` e intervalos personalizados com unidades fixas) e `None` para `Week1` / `Month1` / `Year1`, unidades personalizadas de calendário, span 0 e overflow. `is_intraday()` é verdadeiro para períodos de segundos, minutos e horas e para intervalos personalizados com essas unidades quando `span >= 1`; `label()` retorna rótulos curtos como `1m`, `15s`, `1Y` e `2m`. O JSON personalizado usa a forma externa com tag padrão `{"Custom":{"unit":"Minute","span":2}}`; valores JSON antigos como `"Min1"` continuam legíveis. |
| `SymbolId` | Identificador de instrumento armazenado por uma `Series`. |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`. Substituições de exibição por símbolo para precisão de preço, precisão de volume e nome acessível. Precisões não definidas usam `DisplayOptions` como fallback; `display_name` afeta apenas o resumo de acessibilidade. Não é serializado como parte de `Series` nem consumido pelos loaders. |
| `Series` | Barras em ordem ascendente de tempo com no máximo uma barra em formação opcional e um volume financeiro opcional. Construa com `new`, `from_closed` ou `from_closed_with_turnover`; leia com `len`, `get`, `last`, `closed`, `forming` e `turnover_at`. |
| `TickOutcome` | Resultado de um push de tick: `UpdatedForming`, `RolledForming`, `StartedForming` ou `Dropped(DropReason)`. |
| `DropReason` | Por que um tick foi descartado: `StaleLowerTs` ou `AlreadyClosed` (ambos carregam os timestamps comparados). |
| `DataLoader` | Trait implementado pelo host: `load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`. |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`. `before_ts` é `None` para a página mais recente. |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`. `turnover`, quando presente, deve ter o mesmo comprimento que `bars` e conter valores finitos não negativos. |
| `LoadError` | `{ message: String, retryable: bool }`. |
| `LoadKind` | `{ Latest, Older }`: substituição da página mais recente ou prefixação de histórico mais antigo. |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`. |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }` usado para devolver um resultado assíncrono ao controlador. |
| `LoadApply` | `Stale` e `Ignored` não carregam campos; `Replaced { has_more_older: bool }`, `Prepended { count: usize, has_more_older: bool }` e `Failed { retryable: bool }` carregam os detalhes do resultado. |
| `DEFAULT_LOAD_LIMIT` | `500`: número padrão de barras solicitadas por página. |

## Tipos de indicadores

| Tipo | Campos e semântica |
|---|---|
| `IndicatorKind` | Enumeração dos 27 indicadores integrados; `IndicatorKind::ALL` os lista na ordem da tabela. |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`, atribuído pela visualização ou `IndicatorSet`. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. `default_for` constrói os parâmetros padrão; construtores abreviados criam chaves comuns; `validate()` verifica contagem, finitude, inteiros, intervalos e relações. |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`, consumido na construção da visualização. |
| `IndicatorSpec` | Identidade da instância: `Builtin(IndicatorKey)` ou `Custom(CustomIndicatorKey)`. |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`, construído com `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorDefinition` | Trait para indicadores personalizados em tempo de compilação: `id`, `name`, `parameters` e `build`. |
| `Indicator` | Trait para definições de cálculo: `outputs`, `warmup`, `create_state` e um `recompute_all` padrão. |
| `IndicatorState` | Trait de estado incremental: `step`, um `step_with_turnover` opcional e um `snapshot` de tamanho constante. |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }`; construa com `new`, `integer` ou `decimal`. |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }`; `Step` desenha degraus e `Band` preenche entre seu limite e o de `other` (`Line`/`Step`). |
| `OutputColor` | Semânticas de cor de tema `{ Palette(u8), Volume, Sign, Midpoint, Rising }`. |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | Diretório de definições compartilhado somente leitura (`register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` em `&mut self`, `build()`, `get`, `len`, `is_empty`, `ids`, `catalog.build(&CustomIndicatorKey)`); montado na view via `set_indicator_catalog`. |
| `IndicatorOutputStyle` | Sobrescrita de estilo por saída `{ color: Option<Color>, line_width: Option<f64> }` (`Default` tudo `None`; `validate()` limita `line_width` a `0.5..=8.0`); gerenciado por `set_indicator_output_style`, `clear_indicator_output_style`, `indicator_output_style`. |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | Snapshot só de captura `{ spec, pane, y_axis_id, outputs }` de `view.indicator_snapshots()` / `IndicatorSet::snapshots()`; `spec` com tag `"type"` = `"builtin"` (`kind`, `params`) ou `"custom"` (`definition`, `params`), saída `{ visible: bool (default true), style: Option<IndicatorOutputStyle> }` (estilo padrão omitido); auxiliares `to_indicator_spec()`, `builtin_key()`. |
| `OutputId` | `pub struct OutputId(pub usize)`, o índice de saída baseado em zero. |

## Tipos de Overlay e marcadores

| Tipo | Campos e semântica |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`. |
| `OverlayId` | `pub struct OverlayId(pub u32)`; novos ids são alocados a partir de 1. |
| `OverlayKind` | 18 ferramentas integradas: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`. |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }` (campo `color_index` removido; usar `OverlayColor::Palette(i)`). |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`; JSON snake_case `"solid"`/`"dashed"`/`"dotted"` (aliases `"Solid"`/`"Dashed"`/`"Dotted"` também lidos); `Dotted` usa `Dash { on: 1.5, off: 3.0 }`. |
| `OverlayColor` | `Palette(u8)` (`0..8` índice de paleta, `index >= 8` faz `validate()` falhar com `OverlayError::InvalidColorIndex`) ou `Custom(Color)` (qualquer RGBA); serde `{"palette":3}` ou `{"custom":{"r":1,"g":2,"b":3,"a":128}}`; `resolve(theme)`. |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>` lê `#RRGGBB`/`#RRGGBBAA` aparado ou devolve `HexColorError::InvalidFormat`; `format_hex_color(Color) -> String` devolve `#RRGGBB` maiúsculo sem alfa. |
| `OverlayFilter` / `OverlayRemoval` | Filtro `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` (`Default` tudo `None`, `matches(&Overlay)`); resultado `{ removed, skipped_locked, skipped_unknown }` de `remove_overlays` / `remove_overlays_matching` (ids via `overlay_ids`). |
| `DataPoint` | `{ time_ms: f64, price: f64 }`: tempo contínuo em milissegundos UTC e preço bruto. |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }` com uma tolerância padrão de 8 px lógicos. |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_FORMAT_VERSION` é `2` na escrita e `deserialize_overlays` aceita `1..=2` (`1` e `2`). |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new(overlays)` valida lista não vazia, cada Overlay e ids únicos, preservando os ids originais no conteúdo. |
| `OverlayClipboardError` | Falha de colar/duplicar no GPUI: `InvalidClipboard`, `InvalidOffset`, `InsufficientBarSpacing`, `Overlay(OverlayError)` ou `IdExhausted`; todo caminho de falha tem zero efeitos colaterais. |
| `ClipboardEnvelopeError` | Erro JSON da fachada: `Json`, `UnsupportedVersion { found, expected }`, `Empty`, `InvalidOverlay { index, source }` ou `DuplicateId { index, id }`; `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` expõem o envelope v1. |
| `PasteOffset` | `{ Auto, None, Data { time_ms, price } }` para `paste_overlays`; `Auto` mapeia o centro da caixa delimitadora do clipboard para o cursor em cruz ou recorre a um deslocamento de tempo equivalente a dez barras, `None` mantém as âncoras, `Data` adiciona um delta finito uniforme. |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>`; regra textual compartilhada usada por `Overlay::validate` e commits modais do host (não vazio, sem caracteres de controle/quebras de linha, no máximo `OVERLAY_TEXT_MAX_CHARS = 160` escalares Unicode; tipos não textuais retornam `UnexpectedText`). |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }`; dados de marcador somente leitura de propriedade do host. `ChartMarker::new` usa `PaneId(0)` (painel de preços principal) como padrão de `pane`, com os construtores `with_pane`, `with_style` e `with_detail`; `pane` não é validado por `validate_markers` e o layout ignora painéis ausentes do layout efetivo. |
| `MarkerId` | `pub struct MarkerId(pub u64)`, atribuído pelo host e único dentro de uma lista de marcadores. |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` ou `Point { time_ms: f64, price: f64, side: MarkerSide }`. |
| `MarkerSide` | `{ Above, Below }`. |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }`; o `Default` é `OverlayColor::Palette(0)` + `MarkerShape::Bubble`. `validate()` aceita índices de paleta `0..8` e qualquer RGBA `Custom`, mapeando um índice de paleta fora do intervalo para `MarkerError::InvalidColorIndex { color_index }`. O antigo campo `color_index: u8` foi removido (0.8.0). |
| `MarkerShape` | `{ Bubble, Dot, Flag }` (`Clone, Copy, Debug, Default, PartialEq, Eq, Hash`; JSON snake_case `bubble`/`dot`/`flag`). `Bubble` é o rótulo em cápsula padrão, `Dot` um ponto de âncora 8×8 sem texto/linha de chamada/desvio, `Flag` um rótulo compacto com preenchimento que participa do desvio. |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }`; pelo menos um item de texto é obrigatório. |
| `MarkerError` | Falha de validação: `DuplicateId`, `InvalidLabel`, `InvalidDetail`, `TextTooLong`, `InvalidColorIndex` ou `NonFiniteAnchor`. |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }`; uma forma posicionada no layout final. `bubble_rect` também é o retângulo de hit (a caixa delimitadora do ponto para Dot); `leader_end` é igual à âncora para Dot. |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }`; `MarkerCardKind` é `{ Hover, Active }`. |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }`; `bubbles` contém todas as formas posicionadas ordenadas pela ordem efetiva dos painéis e depois pela ordem da lista do host. |
| `MarkerLayoutStats` | Estatísticas de layout por quadro: `total`, `placed`, `skipped`, `bubbles`, `dots`, `flags`, `skipped_unknown_pane`, `skipped_missing_bar`, `skipped_non_finite_anchor`, `skipped_outside_plot`, `skipped_too_wide`, `skipped_no_slot` e `max_stack_depth` (maior contagem de formas de rótulo posicionadas em um `(pane, side)`, 0 sem nenhuma). Invariantes: `total == placed + skipped`, `skipped == sum(skipped_*)`, `placed == bubbles + dots + flags`. |
| `layout_marker_frame_panes` | Entrada de layout multi-painel: `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`. `layout_marker_frame` / `layout_marker_bubbles` permanecem invólucros de painel único para `PaneId(0)`; `layout_marker_card` mantém sua assinatura. |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` com `new` e `validate`; `MARKER_FORMAT_VERSION = 1`. Variantes de erro: `Json(serde_json::Error)`, `UnsupportedVersion { found, expected }`, `InvalidMarker { index, source }` e `DuplicateId { index, id }` (índices baseados em zero). Funções da fachada `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` e `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`. JSON estrito: apenas a versão 1 (`0`/`2+` não suportadas), campos desconhecidos rejeitados em todos os lugares, e uma única passagem de validação (versão primeiro, depois validação do marcador por índice seguida da verificação de id duplicado contra entradas anteriores), sem saída parcial. |

## Tipos de layout e escala

| Tipo | Campos e semântica |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`. `right` é o índice contínuo na borda direita da área de plotagem. |
| `PaneId` | `pub struct PaneId(pub u32)`, baseado em zero. Layouts iniciais atribuem ids em ordem; um painel criado em tempo de execução assume o id máximo atual mais um (verificado para overflow), e excluir um painel não renumera os restantes. |
| `PaneInsert` | `{ After(PaneId), End }`; onde um novo painel de indicador em tempo de execução é inserido: após o painel informado ou anexado ao fim do layout completo. |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`. |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }`; `analysis_default()` e `single_main()` constroem os layouts padrão. |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`. |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`. |
| `YAxisId` | `pub struct YAxisId(pub u32)`; `YAxisId::PRIMARY` é `YAxisId(0)`. |
| `YAxisSide` | `{ Left, Right }`. |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`. |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }` em px lógicos. |
| `PriceScaleMode` | `{ Linear, Log, Percent }`. |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`. |
| `ChartSceneInput` | Entrada pública de composição de cena; inclui `time_zone: &ChartTimeZone` (obrigatória desde 0.9.0), `selected_overlays: &[OverlayId]` (seleção múltipla na ordem de desenho) e `marquee: Option<Rect>` (retângulo de seleção ativo). Atualize os literais de struct externos; esses campos são referências emprestadas. |

## Tipos de tema, exibição e formatação

| Tipo | Campos e semântica |
|---|---|
| `Theme` | Doze tokens: `bg`, `grid`, `axis_line`, `axis_text`, `up`, `down`, `volume_up`, `volume_down`, `crosshair`, `tooltip_bg`, `tooltip_text` e `series_palette: [Color; 8]`. |
| `ThemeOverrides` | Os mesmos doze tokens como campos `Option`; tokens não definidos seguem o tema base. |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }` em sRGB com alfa direto (não pré-multiplicado). |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }` (`Clone, Copy, Debug, PartialEq`; na 0.9.0 o campo `timezone` e o método `format_tooltip_time` foram removidos). `volume_precision` é `None` por padrão e mantém duas casas decimais de volume. `with_symbol_meta(Option<&SymbolMeta>)` é o único ponto de mesclagem: valores do símbolo têm prioridade sobre os globais. |
| `TimeZoneOffset` | Deslocamento UTC fixo em minutos (`-840..=840`, leste positivo) com `UTC`, `new(minutes) -> Option<Self>` e `label()` retornando rótulos no estilo `UTC` / `UTC+8` / `UTC+5:30`; usado pelos valores fixos de `ChartTimeZone`. |
| `ChartTimeZone` | Fuso horário no nível do gráfico: `Fixed(TimeZoneOffset)` ou `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone`, mas não `Copy`, `Default` = `Fixed(TimeZoneOffset::UTC)`. `fixed(offset)`, `resolver(Arc<dyn TimeZoneResolver>)`, `offset_at(utc_ms) -> TimeZoneOffset`, `label_at(utc_ms) -> String`, `format_tooltip_time(ts_ms, show_suffix) -> String`, `fixed_offset() -> Option<TimeZoneOffset>` e `identifier() -> Option<&str>`; a igualdade compara deslocamentos fixos por valor e resolvedores por `Arc::ptr_eq`. O `iana(identifier) -> Result<Self, IanaTimeZoneError>`, condicionado à feature, requer `iana-timezone`. |
| `TimeZoneResolver` | Trait do host (`Send + Sync + 'static`): `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` é obrigatório, `label_at(&self, utc_ms: i64) -> String` (o rótulo do deslocamento) e `identifier(&self) -> Option<&str>` (`None`) têm implementação padrão. É chamado uma vez por timestamp exibido; deve ser determinístico e não pode ler o fuso horário do sistema nem a hora atual. |
| `IanaTimeZone` / `IanaTimeZoneError` | Somente com a feature `iana-timezone`: `IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>` resolve regras IANA do tzdb embutido no `jiff 0.2.46`; `UnknownIdentifier(String)` cobre nomes vazios e desconhecidos; `identifier()` retorna o nome salvo; os rótulos são deslocamentos numéricos como `UTC-5`; timestamps fora do intervalo do jiff recorrem a UTC. |
| `Locale` | `{ ZhCn, EnUs }`; `Locale::ALL` lista ambos e `ZhCn` é o padrão. |
| `AxisTickFormatters` | Callbacks opcionais de rótulos de ticks de preço e tempo, construídos com `new`, `with_price` e `with_time`. |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }`; `value` é sempre o preço bruto. |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`; `timezone` é o deslocamento local resolvido no `timestamp_ms` deste tick conforme o fuso horário do gráfico. |
| `TooltipFormatter` | Callback opcional de linhas do tooltip OHLC, construído com `new` e `with_lines`. |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`. |
| `MAX_TOOLTIP_LINES` | `32`: número máximo de linhas personalizadas do tooltip. |
| `BigNumberStyle` | `{ International, Chinese }` (`Clone, Copy, Debug, PartialEq, Eq`) para `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String`: sufixos `K`/`M`/`B`/`T` ou `万`/`亿`/`万亿`, promoção pelo valor arredondado, `decimals` limitado a `MAX_PRICE_PRECISION` (12). |

## Tipos de eventos

| Tipo | Campos e semântica |
|---|---|
| `ChartEvent` | Dezesseis variantes: `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged { selected_overlay, selected_overlays }`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `CustomHotkey`, `OverlayTextEditRequested { overlay, current_text }` e `OverlayTextEditClosed { overlay, committed }`. |
| `ChartLinkGroup` | Handle de vinculação de visualizações do GPUI (`klinegp_gpui::ChartLinkGroup`, reexportado por `klinegp`): `#[derive(Clone)]`, tabela de membresia compartilhada em `Rc<RefCell<...>>` (não é `Send`/`Sync`; apenas na thread principal do GPUI), `new()` e `member_count()` (membros fracos vivos; poda visualizações liberadas de forma preguiçosa). Membros são apenas `WeakEntity<KLineChartView>`. As visualizações entram com `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool`; o mesmo grupo retorna `false`, anexar não sincroniza imediatamente, trocar desregistra o grupo antigo e `None` sai. Vincula apenas a janela de tempo visível e o cursor em cruz do painel principal; não está em `ChartEvent`, não é serializado e não está em `workspace_store`; a TUI não o suporta. |
| `HotkeyAction` (ações de marcador) | A 0.8.0 acrescenta `PreviousMarker` e `NextMarker` ao enum `#[non_exhaustive]`; as vinculações padrão não modificadas são `[` (anterior) e `]` (próximo), parte de `HotkeyBindings::default_bindings()` e consultadas por `default_action_for` enquanto `builtin_enabled` estiver ativo. A navegação cobre marcadores posicionados com detalhe em todos os painéis, ordenados por tempo de âncora e depois por ordem do host, com envoltura. |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }`; `RestoreStrategy` é `{ Strict, SkipUnknown }` (padrão `Strict`). `SkipUnknown` ignora apenas definições de indicadores personalizados não registradas e registra `SkippedIndicator { index, id, definition, reason }` em `RestoreReport`. |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }`; `WORKSPACE_FORMAT_VERSION = 2`, versão do overlay aninhado `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`. `WorkspacePane` contém `{ pane, kind, height_ratio, y_axes }`. |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`. O wire v2 é `{"kind":"fixed","offset_minutes":480}` ou `{"kind":"iana","identifier":"Asia/Shanghai"}`; documentos v1 (`display.timezone_minutes`) são mapeados para `Fixed` na leitura e sempre gravados como v2; resolvedores personalizados não são serializáveis. |
| `WorkspaceError` | Variantes de falha estrita de codec/restauração, incluindo `Json`, `UnsupportedVersion`, `UnsupportedOverlayVersion`, `UnsupportedTimeZone { reason }` (captura de resolvedor personalizado, leitura IANA sem feature, identificadores vazios ou desconhecidos), `InvalidDisplay { field, reason }` (por exemplo `timezone_minutes` na v1 ou `time_zone.offset_minutes` na v2), `InvalidOverlay`, `DuplicateOverlayId`, `DuplicateIndicatorId`, `DuplicatePaneId`, `UnknownPane`, `UnknownIndicatorInPane`, `UnknownIndicator` e erros de parâmetro/intervalo; qualquer falha deixa a visualização inalterada. |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`; `new` rejeita id em branco (`EmptyId`) ou `> 128` bytes (`IdTooLong`). Associado via `HotkeyBindings::with_custom_binding` (diferente do `with_binding` integrado); emite `ChartEvent::CustomHotkey { id: SmolStr }`. |
| `ViewportActionKind` | `{ Zoom, Scroll }`; o tipo de uma `ViewportAction`. |
| `ChartEventListener` | Tabela de callbacks clonável com `new`, `with_handler`, `add_handler`, `remove_handler`, `clear_handlers`, `handler_count`, `has_handler` e `dispatch`. |
| `ChartEventSubscriptionId` | ID de assinatura monotônico alocado por um `ChartEventListener`; nunca reutilizado após a remoção. |

## Limites

- Esta página é uma referência rápida de campos e semântica, não uma referência completa da API. Assinaturas detalhadas, limites de traits e cada cadeia de métodos ficam em docs.rs.
- Alguns tipos expõem métodos auxiliares adicionais omitidos aqui de propósito; consulte os guias para comportamento e docs.rs para assinaturas.
- As reexportações entre crates são definidas em `klinegp/src/lib.rs`; a fachada promove módulos centrais e tipos GPUI não ambíguos à raiz do crate, enquanto os módulos GPUI permanecem em `gpui_adapter`.
- Os campos documentados aqui descrevem a versão atual; verifique o CHANGELOG para adições em versões posteriores.

## Relacionado

- [Referência da API View](api-view.md) — métodos agrupados em `KLineChartView`.
- [Configuração e layout](api-config.md) — campos de `ChartConfig` e layouts padrão.
- [Integração de dados](data-integration.md) — uso prático de `Series`, `DataLoader` e `Tick`.
- [Indicadores](indicators.md) — catálogo de indicadores integrados e regras de parâmetros.
- [Desenho e Overlays](overlays.md) — ferramentas de Overlay, estilos e persistência de `overlay_store`.
- [Marcadores de eventos](markers.md) — validação, layout e interação de marcadores.
- [Eventos](events.md) — cargas úteis de `ChartEvent` e ordem de despacho.
- [Primeiros passos](getting-started.md) — instalar os crates e executar os exemplos.
