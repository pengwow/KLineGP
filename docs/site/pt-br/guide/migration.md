---
title: Versões e compatibilidade
description: Política de versões e guia de atualização do host cobrindo as mudanças de 0.9.0, 0.8.0, 0.7.0, 0.4.0, 0.3.0 e 0.2.0, notas de compatibilidade e etapas de migração.
---

# Versões e compatibilidade

O KLineGP segue o versionamento semântico. A versão atual é `0.9.0`; a primeira versão pública foi `0.1.0` (2026-12-22). Como a versão ainda está abaixo de 1.0, uma versão menor pode incluir mudanças incompatíveis de API. Esta página explica a política de versões e as mudanças em nível de código-fonte introduzidas pelas versões menores recentes.

Os pins de instalação da versão atual estão em [Primeiros passos](getting-started.md) e permanecem alinhados com o manifesto Cargo do workspace. As seções abaixo são mantidas como notas de versão permanentes para que os hosts possam atualizar a partir da versão menor anterior ou de versões mais antigas.

## Política de versões

- As versões seguem `SemVer`. Antes de `1.0.0`, versões menores podem incluir mudanças incompatíveis de API, e versões de correção são reservadas para fixes.
- A versão atual é `0.9.0`; a primeira versão pública é `0.1.0` (lançada em 2026-12-22).
- A versão `0.2.0` (2026-12-25) adicionou a camada de marcadores de eventos somente leitura; suas mudanças estão documentadas abaixo para hosts que atualizam de versões anteriores.
- O histórico de versões e as notas por versão ficam no [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) do repositório.
- As assinaturas de API da versão lançada são publicadas em [docs.rs/klinegp](https://docs.rs/klinegp) e [docs.rs/klinegp-core](https://docs.rs/klinegp-core).
- As versões dos crates seguem SemVer de forma independente da versão do formato JSON de `overlay_store`; uma versão de formato inalterada significa que os Overlays armazenados não precisam de migração.
- O GPUI é fixado de forma exata; ao atualizar o KLineGP, use o pin de GPUI correspondente listado em Primeiros passos em vez de misturar versões do GPUI.

Cada seção de versão abaixo é um registro permanente agrupado pela versão que introduziu uma mudança. As notas de atualização publicadas não são reescritas quando novas versões são lançadas.

Quando você pular uma ou mais versões menores durante uma atualização, leia todas as seções intermediárias em ordem para não perder nenhuma etapa de migração de dependência, enum ou struct.

## Adições em 0.10.0

A 0.10.0 adiciona o crate opcional `klinegp-agg` para agregação de ticks de negociação em barras OHLCV de múltiplos períodos. É um crate independente publicado junto com os existentes; os crates existentes mantêm suas APIs públicas e comportamento, portanto atualizar de `0.9.0` não exige mudanças no código-fonte. Para agregar ticks, adicione `klinegp-agg = "0.9.0"` e leia [Agregação de ticks](aggregation.md); os pins de instalação da versão atual estão em [Primeiros passos](getting-started.md). A versão do workspace passa de `0.9.0` para `0.10.0` pelo fluxo de lançamento, e não por edições manuais.

## Mudanças incompatíveis e adições em 0.9.0

A 0.9.0 é a versão de horário de mercado: os fusos horários saem de `DisplayOptions` para uma `ChartTimeZone` no nível do gráfico, resolvida por carimbo de tempo, com suporte opcional a IANA/DST. Como versão menor anterior a 1.0, traz mudanças no código-fonte e no formato de rede; atualizar de `0.8.0` exige estas alterações:

1. **`DisplayOptions` não carrega mais o fuso horário:** o campo `timezone: TimeZoneOffset` e o método `format_tooltip_time(ts_ms)` foram removidos. `DisplayOptions` continua `Copy`; `show_timezone_suffix` permanece. Atualize literais completos de estrutura e defina o fuso no nível do gráfico (`ChartConfig.time_zone`, `view.set_time_zone`, `TuiApp::set_time_zone` ou `ChartSceneInput.time_zone`). Formate horas de tooltip com `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)`.
2. **Novo contrato de fuso horário:** `ChartTimeZone` (`Fixed(TimeZoneOffset)` ou `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone`, mas não `Copy`; padrão `Fixed(UTC)`; `fixed`, `resolver`, `offset_at`, `label_at`, `format_tooltip_time`, `fixed_offset`, `identifier`; `iana` controlado por feature) e `TimeZoneResolver` (`offset_at`, `label_at` e `identifier` padrão) são exportados por `klinegp-core` e pela fachada `klinegp`. `TimeZoneOffset`, `format_time_label_in_zone`, `format_tooltip_time_in_zone` e `time_ticks` mantêm assinatura e saída com deslocamento fixo. Marcas do eixo, balões do cursor, horas do tooltip, sufixos e `TimeLabelContext.timezone` são resolvidos por carimbo de tempo; `TimeLabelContext.timezone` agora significa o deslocamento resolvido naquela marca.
3. **`time_ticks_with_options` foi removida:** use `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`. O parâmetro `options` permanece para compatibilidade das chamadas; o fuso horário vem apenas de `ChartTimeZone`.
4. **Entradas de cena e construtores:** `ChartSceneInput` ganha o campo emprestado obrigatório `time_zone: &ChartTimeZone`. `build_pane_crosshair_with_options_and_tooltip_formatter_and_style` e `build_crosshair_with_options_and_tooltip_formatter` ganham um parâmetro `time_zone: &ChartTimeZone` logo após `options`. As variantes simples mantêm a assinatura e formatam em UTC fixo. Atualize literais de estrutura externos e chamadores.
5. **APIs de host GPUI e TUI:** `ChartConfig` ganha `time_zone: ChartTimeZone` (padrão `Fixed(UTC)`; `ChartConfig` continua `Clone`). `KLineChartView::time_zone()` e `set_time_zone(zone, cx) -> bool`; uma mudança invalida o cache de cena, incrementa `ui_revision` e notifica, enquanto um valor igual retorna `false` (deslocamentos fixos são comparados por valor, resolvedores por `Arc::ptr_eq`). `set_display_options` não mexe mais em fusos horários. `TuiApp::time_zone()` / `set_time_zone(zone) -> bool` espelham isso e reconstroem a cena no próximo quadro. Nenhum dos renderizadores adiciona um seletor interativo de fuso horário.
6. **Feature opcional `iana-timezone`:** desligada por padrão em `klinegp-core`, `klinegp-gpui`, `klinegp-tui` e `klinegp`; adiciona `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>` e encaminha a feature aos outros crates, apoiada em `jiff 0.2.46` com tzdb embutida. Builds padrão mantêm o conjunto de dependências. `klinegp` encaminha a feature para core e gpui para permitir leitura/gravação IANA no workspace.
7. **Formato de workspace v2:** `WORKSPACE_FORMAT_VERSION` é `2`; `WorkspaceEnvelope` ganha `time_zone: WorkspaceTimeZone` e `display` perde `timezone_minutes` (mantendo `show_timezone_suffix`). `capture_workspace(&view)` agora retorna `Result<WorkspaceEnvelope, WorkspaceError>`; resolvedores personalizados retornam `WorkspaceError::UnsupportedTimeZone`. O formato de rede v2 usa `"time_zone":{"kind":"fixed","offset_minutes":480}` ou `{"kind":"iana","identifier":"Asia/Shanghai"}`. Documentos v1 continuam legíveis (`display.timezone_minutes` é mapeado para um fuso fixo, `show_timezone_suffix` é preservado) e são regravados como v2. Ler ou aplicar um workspace IANA requer a feature `iana-timezone`; identificador vazio ou desconhecido, deslocamento inválido e `kind` desconhecido falham explicitamente, e `apply_workspace` deixa a visualização inalterada em caso de falha. `WorkspaceError` ganha `UnsupportedTimeZone { reason }`; deslocamentos inválidos usam `InvalidDisplay` com campo `timezone_minutes` (v1) ou `time_zone.offset_minutes` (v2).
8. **Inalterado:** `ChartEvent` continua com 16 variantes, os formatos `overlay_store` e `marker_store` não mudam, `TimeZoneOffset` e a saída da formatação com deslocamento fixo permanecem iguais, e não é adicionada UI nem flag de CLI para fuso horário. `Bar.ts` continua em milissegundos UTC; fusos horários só alteram o texto exibido e `TimeLabelContext.timezone`.

Exemplos de migração:

```rust
use klinegp_core::{ChartTimeZone, DisplayOptions, TimeZoneOffset, time_ticks_with_zone};

// 0.8: the fixed offset lived in DisplayOptions.
let old_display = DisplayOptions {
    timezone: TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC),
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let old_tooltip = old_display.format_tooltip_time(bar.ts);

// 0.9: the zone is chart-level; DisplayOptions stays Copy without a zone.
let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC));
let display = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let ticks = time_ticks_with_zone(&series, &viewport, plot, 80.0, &display, &zone);
let tooltip = zone.format_tooltip_time(bar.ts, display.show_timezone_suffix);

// GPUI: set ChartConfig.time_zone at construction or call view.set_time_zone(zone, cx).
// TUI: app.set_time_zone(zone); workspace: capture_workspace(&view)? now returns a Result.
```

## Mudanças incompatíveis e adições em 0.8.0

A 0.8.0 é a versão de marcadores de eventos multi-painel e vinculação de gráficos. Como versão menor pré-1.0, ela contém mudanças em nível de código-fonte; atualizar de `0.7.1` exige estas atualizações:

1. **`ChartMarker` ganha um painel:** `ChartMarker` agora tem `pub pane: PaneId` depois de `id`. `ChartMarker::new` define `PaneId(0)` (o painel de preços principal) e `with_pane(pane)` altera isso. Adicione `pane: PaneId(0)` aos literais completos de struct (ou construa com `ChartMarker::new(...).with_pane(...)`), e inclua o campo na desestruturação exaustiva ou use `..`. `pane` não é validado por `MarkerError`; o layout ignora painéis que não estão no layout efetivo.
2. **`MarkerStyle` muda seus campos:** `{ color: OverlayColor, shape: MarkerShape }` substitui `{ color_index: u8 }`. `MarkerStyle::default()` é `OverlayColor::Palette(0)` mais `MarkerShape::Bubble`, então o antigo `MarkerStyle { color_index: n }` se torna `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }` (ou `MarkerStyle::default()` onde paleta 0 e Bubble são desejados). Índices de paleta fora do intervalo ainda retornam `MarkerError::InvalidColorIndex { color_index }`, e `OverlayColor::Custom(Color)` agora é aceito. `MarkerShape::{Bubble, Dot, Flag}` é serializado como snake_case `bubble`/`dot`/`flag`.
3. **Structs de layout mudam:** `MarkerBubbleLayout` substitui `color_index` por `color: OverlayColor` e acrescenta `pane: PaneId` e `shape: MarkerShape`; `MarkerCardLayout.color_index` se torna `color: OverlayColor`; `MarkerFrameLayout` acrescenta `stats: MarkerLayoutStats` (um novo tipo público exportado de `klinegp-core` e `klinegp`). Atualize literais e desestruturações externas de struct (incluindo mocks de layout). Nova entrada multi-painel `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)`; `layout_marker_frame`/`layout_marker_bubbles` continuam sendo invólucros de painel único para `PaneId(0)`, e `layout_marker_card` mantém sua assinatura.
4. **`HotkeyAction` acrescenta ações de marcador:** `PreviousMarker` e `NextMarker` são novas variantes. O enum é `#[non_exhaustive]`, então correspondências externas precisam de novos braços ou do braço curinga. As vinculações padrão não modificadas de `[`/`]` fazem parte de `HotkeyBindings::default_bindings()` e `default_action_for`, condicionadas por `builtin_enabled` como os outros padrões; um `with_binding` explícito as substitui. A navegação emite apenas o `MarkerInteractionChanged` existente e não consome a tecla quando não existe alvo.
5. **Nova fachada `marker_store`:** `klinegp::marker_store` (funções e tipos reexportados na raiz do crate) acrescenta `MARKER_FORMAT_VERSION = 1`, `MarkerEnvelope`, `MarkerEnvelopeError`, `serialize_markers` e `deserialize_markers`. O formato v1 é novo e não tem versão anterior para ler; `overlay_store` v1/v2 e `workspace_store` v1 permanecem inalterados e marcadores não são acrescentados aos instantâneos do workspace.
6. **Nova API GPUI `ChartLinkGroup`:** `ChartLinkGroup` (definido em `klinegp-gpui`, reexportado por `klinegp`), `KLineChartView::link_group()` e `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. É opt-in por visualização, criado pelo host e mantido por handles clonados, armazena apenas membros fracos e sincroniza apenas a janela de tempo e o cursor em cruz do painel principal. A TUI não o suporta.
7. **Estabilidade de eventos e formatos:** `ChartEvent` permanece com 16 variantes — nenhuma variante é acrescentada para navegação de marcadores ou vinculação. `MarkersChanged` carrega os novos campos de `ChartMarker`; `ChartConfig` não muda; nenhuma nova dependência de tempo de execução é acrescentada.

Exemplos de migração: `let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };` substitui `let style = MarkerStyle { color_index: 3 };`; um literal de marcador se torna `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }` ou, de preferência, `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)`; `view.replace_markers(markers, cx)` não muda. Acessar `bubble.color_index` se torna `bubble.color`, e `bubble.shape` / `bubble.pane` estão recém-disponíveis para inspeção.

## Mudanças incompatíveis e adições em 0.7.0

A 0.7.0 é a versão do workspace criativo. Atualizar de `0.6.0` introduz estas mudanças e adições em nível de código-fonte:

1. **Carga e variantes de `ChartEvent`:** `SelectionChanged` agora carrega `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` (a seleção completa na ordem de desenho). Três variantes foram acrescentadas: `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `OverlayTextEditRequested { overlay, current_text }` e `OverlayTextEditClosed { overlay, committed }` (16 variantes no total). Atualize a desestruturação exaustiva de `SelectionChanged` e mantenha braços de fallback `_` para o enum `#[non_exhaustive]`.
2. **Campos de `ChartSceneInput`:** adiciona `selected_overlays: &[OverlayId]` e `marquee: Option<Rect>` emprestados; atualize os literais externos da struct.
3. **Campo de `ChartConfig`:** adiciona `history_capacity: usize` (padrão `DEFAULT_HISTORY_CAPACITY = 100`; `0` desativa o registro de histórico). Atualize literais completos da struct ou use `..Default::default()` / `..ChartConfig::single_pane()`.
4. **`HotkeyAction` e padrões:** adiciona `CopySelectedOverlays`, `CutSelectedOverlays`, `PasteOverlays`, `DuplicateSelectedOverlays`, `SelectAllOverlays` e `DeleteSelectedOverlays`; correspondências exaustivas externas precisam de novos braços. Delete/Backspace agora disparam por padrão `DeleteSelectedOverlays` (todos os Overlays selecionados desbloqueados, uma entrada de histórico) em vez do legado `DeleteSelectedOverlay` (apenas o primário). A variante legada permanece disponível para vinculações do host, mas não tem vinculação padrão. Os padrões de edição primário da plataforma+C/X/V/D/A são resolvidos como uma camada implícita (não devolvidos por `bindings()`), depois de `with_binding` explícito e vinculações personalizadas e antes da navegação integrada; `default_action_for` os consulta, e `HotkeyBindings::with_builtin_enabled(false)` os desativa (aplique as vinculações por `set_hotkeys` ou `ChartConfig.hotkeys`).
5. **Persistência do workspace:** o novo `klinegp::workspace_store` (`WORKSPACE_FORMAT_VERSION = 1`, documento de overlay aninhado v2) adiciona `WorkspaceEnvelope`, `WorkspaceOverlays`, `WorkspacePane`, `WorkspaceIndicator`, `RestoreOptions`, `RestoreStrategy::{Strict, SkipUnknown}`, `RestoreReport`, `SkippedIndicator`, `WorkspaceError`, `capture_workspace`, `serialize_workspace`, `deserialize_workspace` e `apply_workspace`. Capture Overlays, indicadores, painéis/eixos Y, estilo de gráfico, opções de exibição e sobrescritas de tema; não persiste dados, viewport, seleção, locale, hotkeys nem estrutura de janela. `overlay_store` continua no formato versão 2, então o JSON de Overlays existente não precisa de migração.
6. **Clipboard e duplicação de Overlays:** adiciona `OverlayClipboard` (`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`), `OverlayClipboardError`, `PasteOffset::{Auto, None, Data}`, as fachadas `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` com `ClipboardEnvelopeError`, e os métodos de View `copy_selected_overlays`, `cut_selected_overlays`, `paste_overlays`, `duplicate_selected_overlays`.
7. **Edição de texto (fallback modal do host):** o spike de IME da 0.7.0 não concluiu a verificação real de IME CJK, então o portão de IME falhou e nenhum editor embutido na tela ou editor apenas ASCII é entregue. Adiciona `validate_overlay_text`, `editing_overlay_text`, `begin_overlay_text_edit`, `commit_overlay_text_edit`, `cancel_overlay_text_edit` e os eventos `OverlayTextEditRequested`/`OverlayTextEditClosed`. Hosts editam o texto em seu próprio controle de entrada modal (incluindo IME) e chamam commit/cancel; as regras de texto não mudaram (não vazio, linha única, sem caracteres de controle, no máximo 160 escalares Unicode).
8. **APIs aditivas de seleção e histórico:** `selected_overlays`, `select_overlays`, `toggle_overlay_selection`, `clear_overlay_selection`, `select_all_overlays`, `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`, `history_depth`, `can_undo`, `can_redo`, `undo`, `redo`, `clear_edit_history`, `begin_edit_transaction`, `commit_edit_transaction` e `cancel_edit_transaction`. O clique com o primário da plataforma alterna a seleção; Shift+arrastar na área de plotagem vazia inicia a seleção por marquee; arrastar um objeto selecionado desbloqueado move o grupo inteiro.

## Mudanças incompatíveis e novidades em 0.4.0

A versão 0.4.0 foi lançada em 2026-12-29; atualizar de `0.3.0` para `0.4.0` traz estas mudanças de código-fonte e serialização:

1. **Campo de cor de `OverlayStyle`:** `color_index: u8` é substituído por `color: OverlayColor` (`OverlayColor::Palette(i)` para `0..8` ou `OverlayColor::Custom(color)` para RGBA arbitrário; o antigo `color_index: 0` equivale a `OverlayColor::Palette(0)`). O `color_index` do JSON antigo ainda desserializa mapeando para `Palette`.
2. **`OverlayLineStyle`:** passa a ser `#[non_exhaustive]` e adiciona `Dotted`, então `match` fora do crate precisa de braço `_`. O JSON passa a escrever snake_case `"solid"`/`"dashed"` (e `"dotted"`) em vez de `"Solid"`/`"Dashed"`; a leitura aceita ambas as formas por aliases.
3. **Versão de `overlay_store`:** `OVERLAY_FORMAT_VERSION` e o `"version"` gravado viram `2` (estilos gravam `"color"` e `line_style` em snake_case). `deserialize_overlays` continua lendo `1` e `2` (`1..=2`), e o próximo `serialize_overlays` grava v2 automaticamente.
4. **Variantes de `OutputDraw`:** esse enum que já era `#[non_exhaustive]` ganha `Step` e `Band { other: OutputId }`; braços `_` existentes continuam funcionando.
5. **`ChartEvent::CustomHotkey`:** anexado após `PaneDividerDragged` em `ChartEvent`, que já era `#[non_exhaustive]` (13 variantes no total). Mantenha braços `_` em `match` externos. Como descrito em [Eventos](events.md), `CustomHotkey` é despachado separadamente e não entra no lote de snapshots dos 12 eventos de estado.
6. **Estrutura de layout do painel:** `OverlayStyleEditorLayout` adiciona `hex_input_rect` (literais/desestruturações completos: incluir campo ou `..`) e altura fixa `132`→`166` (área mínima `332×148`→`332×182`). `controls` passa de 17 para 18 com índices deslocados: estilos `8..11`, larguras `11..14`, preenchimento/rótulos/redefinir/fechar `14..18`. Prefira `layout.control(...)` a índices fixos.
7. **Enum de ações do painel:** `OverlayStyleEditorAction` não é `#[non_exhaustive]` e adiciona `SetCustomColor(Color)`; `match` exaustivos externos precisam de um braço novo ou `_`. `SetLineWidth` agora aceita qualquer valor finito `0.5..=8.0` (presets continuam `1.5`/`3.0`/`6.0`).

```rust
use klinegp_core::{Color, OverlayColor, OverlayLineStyle, OverlayStyle};

let style = OverlayStyle {
    color: OverlayColor::Palette(3), // or OverlayColor::Custom(Color { r: 51, g: 102, b: 204, a: 255 })
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
let name = match style.line_style {
    OverlayLineStyle::Solid => "solid",
    OverlayLineStyle::Dashed => "dashed",
    OverlayLineStyle::Dotted => "dotted",
    _ => "other", // required outside crate: OverlayLineStyle is now #[non_exhaustive]
};
let _ = name;
```

Novidades na `0.4.0` (veja [Indicadores personalizados](custom-indicators.md), [Desenho e Overlays](overlays.md), [Interação](interaction.md) e [Eixos e formatação](axes-and-formatting.md)):
- Indicadores personalizados: `IndicatorCatalog` compartilhado somente leitura, saídas `Step`/`Band`, sobrescritas `IndicatorOutputStyle` por saída e captura de `IndicatorSnapshot` via `view.indicator_snapshots()` (só captura; restauração em lote e persistência em `workspace_store` adiadas para 0.5).
- Overlays e atalhos: RGBA `OverlayColor::Custom`, linhas `Dotted`, entrada hex (`parse_hex_color`, `set_selected_overlay_hex_color`), consulta e remoção em lote (`OverlayFilter`, `overlay_ids`, `remove_overlays`, `remove_overlays_matching`), atalhos personalizados (`CustomHotkeyBinding`, `with_custom_binding` emitindo `ChartEvent::CustomHotkey`) e `format_big_number` com `BigNumberStyle`.

## Mudanças incompatíveis e adições em 0.3.0

0.3.0 foi lançada em 2026-12-28; a atualização a partir de 0.2.0 introduz as seguintes mudanças em nível de código-fonte.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` e `Period` agora são `#[non_exhaustive]`. Correspondências exaustivas no código downstream devem adicionar um braço curinga (`_`).
- `Period` adiciona `Second1`, `Second5`, `Second15`, `Second30`, `Year1` e `Custom(PeriodSpec)`, junto com os novos tipos públicos `PeriodSpec { unit: PeriodUnit, span: u32 }` e `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Valores JSON de período existentes como `"Min1"` continuam legíveis; períodos personalizados usam o formato externo com tag `{"Custom":{"unit":"Minute","span":2}}`. Como `Custom(PeriodSpec)` carrega dados, `Period` deixou de ser um enum sem campos: conversões inteiras como `period as u8` não compilam mais. Substitua-as por um `match` explícito (como o mapeamento `tag` abaixo), `label()` ou serde.
- `DisplayOptions` ganha `volume_precision: Option<u8>` entre `price_precision` e `group_thousands`. Qualquer literal de estrutura completo deve adicionar o campo ou usar `..Default::default()`. O mesmo vale para padrões de desestruturação exaustivos: adicione o campo ou use `..`.
- `SymbolMeta` é exportado do crate core e da fachada, e a visualização adiciona `set_symbol_meta(meta, cx)` e `symbol_meta()`. `set_symbol_meta` limita ambos os campos de precisão a `0..=12`; um valor normalizado igual retorna `false` sem invalidar o cache de cena, incrementar `ui_revision` ou notificar. Uma alteração invalida o cache, incrementa `ui_revision` e notifica. `set_data` e um `switch_symbol` bem-sucedido limpam os metadados, `switch_period` os preserva, e uma troca de símbolo que falha por falta de loader os mantém inalterados. `SymbolMeta::display_name` afeta apenas o resumo de acessibilidade. `DisplayOptions::with_symbol_meta` é o único ponto de mesclagem: a precisão do símbolo tem prioridade e as opções globais servem de fallback.
- `ChartConfig` ganha dois campos `bool` no final: `zoom_enabled` e `scroll_enabled`, ambos com padrão `true`. Literais de estrutura completos devem adicionar ambos os campos ou usar `..Default::default()` (ou outra base como `ChartConfig::single_pane()`); padrões de desestruturação exaustivos devem adicioná-los ou usar `..`. Ambos podem ser alternados em tempo de execução pelos getters e setters da visualização sem repintar. `PaneInsert` e os novos métodos de painel, Overlay e viewport são APIs aditivas; a versão JSON de `overlay_store` não muda.
- `ChartEvent` (já `#[non_exhaustive]`) acrescenta quatro variantes após `RealtimeStatusChanged`: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` e `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, com o novo tipo público `ViewportActionKind { Zoom, Scroll }`. Correspondências existentes com um braço curinga continuam compilando, e os sete tipos de evento existentes mais `RealtimeStatusChanged` mantêm sua semântica e ordem relativa. `set_pane_height_ratio` agora emite `PanesChanged` em caso de sucesso. Chamadas programáticas `zoom_at_*` e `scroll_*` (incluindo `scroll_to_real_time`) agora emitem `ViewportAction` após `VisibleRangeChanged` quando o viewport muda de fato; `set_viewport` continua emitindo apenas `VisibleRangeChanged`. Sem mudanças em Cargo, versão ou `overlay_store`.

Exemplo de migração:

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

## Mudanças incompatíveis em 0.2.0

A versão `0.2.0` acrescenta a camada de marcadores de eventos somente leitura, o que introduz duas mudanças incompatíveis em nível de código-fonte para o código a jusante que faz correspondência exaustiva:

- `ChartEvent` ganha duas novas variantes, `MarkersChanged` e `MarkerInteractionChanged`. Um `match` exaustivo a jusante sobre `ChartEvent` deve acrescentar ramos para ambas as variantes ou um ramo curinga.
- `Layer` ganha uma nova variante `Marker`. Um `match` exaustivo a jusante sobre `Layer` deve acrescentar um ramo `Layer::Marker`. Os balões de marcador são desenhados em `Layer::Marker`, enquanto as linhas líder permanecem em `Layer::Overlay` e os cartões de detalhe em `Layer::Tooltip`.
- A ordem de despacho dos eventos é estendida, não reordenada: os cinco tipos de evento originais mantêm sua ordem relativa, e os dois eventos de marcadores são acrescentados depois de `OverlayToolChanged`, primeiro `MarkersChanged` e depois `MarkerInteractionChanged`. O instantâneo de eventos armazena apenas a revisão dos marcadores e os IDs de interação de marcadores.

## Adicionado em 0.2.0

- Tipos e auxiliares de marcadores somente leitura exportados tanto de `klinegp-core` quanto da fachada `klinegp`: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` e `Point`), `MarkerSide` (`Above` e `Below`), `MarkerStyle` (índice de paleta do tema 0..8), `MarkerDetail` e `MarkerError`, além de `validate_markers` e dos auxiliares de layout e teste de acerto para balões, cartões e quadros.
- Novas APIs de marcadores da visualização:

| Método da visualização | Comportamento |
|---|---|
| `markers` | Retorna os marcadores atuais na ordem do host; vazio até o host enviar uma lista. |
| `replace_markers` | Valida e substitui de forma transacional a lista completa de marcadores; uma lista idêntica não faz nada. |
| `clear_markers` | Limpa os marcadores mais o estado de hover e de detalhe fixado. |
| `hovered_marker` | ID do marcador exibindo um resumo de hover no momento, se houver. |
| `active_marker` | ID do marcador cujo cartão de detalhes está fixado, se houver. |
| `dismiss_marker_detail` | Fecha apenas o cartão de detalhes fixado sem alterar a lista de marcadores. |

- A bancada de gráfico único do `preview-web` mostra marcadores de exemplo sintéticos de propriedade do host, rotulados como "Example markers · not strategy signals" / "示例标记，非策略信号". A visualização em matriz e a prévia de desktop permanecem inalteradas.
- `0.2.0` também acrescenta itens públicos do eixo de preços para viewports estreitos, incluindo `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` e auxiliares de construção de cena com o sufixo `_with_style`. A lista completa está no CHANGELOG e em docs.rs.

## Etapas de atualização

1. Atualize as versões das dependências. Use `klinegp = "0.9.0"` e fixe `gpui = "=0.3.0"`; um host que só precisa do núcleo de cálculo pode depender apenas de `klinegp-core = "0.9.0"`.
2. Para a atualização 0.9.0, remova `timezone` dos literais de `DisplayOptions` e troque as chamadas de `DisplayOptions::format_tooltip_time` por `ChartTimeZone::format_tooltip_time`, adicione `time_zone` a `ChartSceneInput` e aos dois construtores completos de retículo, substitua `time_ticks_with_options` por `time_ticks_with_zone`, trate o `Result` de `capture_workspace` e mova o fuso horário para `ChartConfig.time_zone` / `set_time_zone`. O JSON v1 do workspace continua legível e é regravado como v2; ative `iana-timezone` apenas se fusos IANA forem necessários.
3. Para a atualização 0.8.0, adicione `pane` aos literais de struct `ChartMarker`, reescreva os valores de `MarkerStyle` para `{ color, shape }` (no código de exemplo `MarkerStyle { color_index: n }` se torna `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`), atualize literais e desestruturações de `MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout`, e cubra `PreviousMarker`/`NextMarker` em correspondências exaustivas de `HotkeyAction` (o enum é `#[non_exhaustive]`). `marker_store` e `ChartLinkGroup` são opcionais de adotar.
4. Adicione braços curingas (`_`) às correspondências exaustivas no código downstream sobre os enums `#[non_exhaustive]`: `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` e `Period`.
5. Substitua conversões inteiras em `Period` como `period as u8` por um `match` explícito, `label()` ou serde. Períodos personalizados usam `PeriodSpec` (`unit: PeriodUnit, span`) e a forma JSON com tag externa `{"Custom": ...}`, enquanto valores existentes como `"Min1"` continuam legíveis.
6. Atualize literais de estrutura completos e desestruturação exaustiva: adicione `volume_precision` em `DisplayOptions`, `zoom_enabled`, `scroll_enabled`, `history_capacity` em `ChartConfig` e `selected_overlays`/`marquee` em `ChartSceneInput`, ou use `..Default::default()` (ou uma base como `ChartConfig::single_pane()`) e `..` nos padrões quando aplicável. Para a atualização 0.7.0, atualize também a desestruturação de `SelectionChanged` e correspondências exaustivas de `HotkeyAction`/`ChartEvent`. O novo `SymbolMeta` e os métodos da visualização são opcionais de adotar.
7. Verifique a mudança de comportamento de Delete/Backspace da 0.7.0: a exclusão em lote padrão substitui a exclusão apenas do primário. Se um host precisar do comportamento antigo de alvo único, vincule `HotkeyAction::DeleteSelectedOverlay` explicitamente ou chame `delete_selected_overlay`; a ação legada não tem vinculação padrão.
8. Se estiver atualizando de uma versão anterior a `0.2.0` (como `0.1.0`), aplique também a seção `0.2.0` acima: trate `Layer::Marker` em correspondências explícitas de `Layer` e cubra `MarkersChanged` e `MarkerInteractionChanged` em `ChartEvent` (ramos explícitos ou braço curinga). Veja [Marcadores de eventos](markers.md) para `replace_markers` e o modelo de marcadores somente leitura.
9. Hosts que não chamam as novas APIs não precisam de mudanças de comportamento; o JSON v1 de `overlay_store` continua legível e é atualizado para v2 na próxima gravação. Verifique o CHANGELOG e o docs.rs para a lista completa de adições, incluindo as novas variantes de `ChartEvent` e as APIs de painéis, Overlays e viewport.

Para tratar explicitamente os eventos de marcadores do 0.2.0 e ao mesmo tempo tolerar variantes adicionais de `ChartEvent`, mantenha um braço curinga assim:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilidade e plataforma

- Conjunto de ferramentas: Rust 1.101.0 com edition 2024. O GPUI está fixado em `gpui = "=0.3.0"`.
- Verificação do ambiente de lançamento: as verificações de lançamento e a publicação são executadas em Linux x86_64 (`ubuntu-latest`); a CI executa builds do workspace e testes headless de `klinegp-core` e GPUI em Linux x86_64 e Windows x86_64; a verificação de janelas reais e as linhas de base de orçamento de desempenho continuam limitadas ao macOS arm64.
- Licença: Apache-2.0.
- Persistência: o JSON v1 de `overlay_store` continua legível e é atualizado para v2 na próxima gravação; a versão 0.4 grava o formato `2`. O `workspace_store` grava a versão de formato `2` e continua lendo a v1 (`display.timezone_minutes` é mapeado para um fuso fixo); o `marker_store` é um novo formato v1 separado para marcadores de eventos e não faz parte dos instantâneos do workspace.

## Antes de 0.1.0

Não existia API pública anterior, então não há compromisso de migração para versões anteriores a `0.1.0`.

## Relacionado

- [Primeiros passos](getting-started.md) — instalar a versão atual e corresponder ao conjunto de ferramentas fixado.
- [Capacidades](capabilities.md) — a superfície completa de recursos e os limites conhecidos.
- [Marcadores de eventos](markers.md) — modelo de dados, validação, interação e limites dos marcadores.
- [Eventos](events.md) — cargas úteis de `ChartEvent`, ordem de despacho e assinaturas.
