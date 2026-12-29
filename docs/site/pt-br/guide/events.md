---
title: Eventos
description: As 13 variantes de ChartEvent (doze eventos do lote de estado mais CustomHotkey), ordem fixa de despacho, ChartEventListener e semântica de estado de referência das assinaturas dinâmicas.
---

# Eventos

O KLineGP notifica o código do host por meio de 13 variantes de `ChartEvent`. Doze informam mudanças de estado público e formam o lote de estado de ordem fixa, despachado de forma síncrona após o view aplicar a mudança para que callbacks vejam um snapshot consistente. A 13.ª, `CustomHotkey { id: SmolStr }`, é um evento de ação despachado separadamente quando um atalho personalizado corresponde. Eventos carregam apenas valores públicos, nunca uma entidade ou referência mutável. `ChartEvent` é `#[non_exhaustive]`, então todo `match` fora do seu crate precisa de um braço `_`.

## Modelo de eventos

- A carga de um `ChartEvent` contém apenas valores públicos: valores de estado alterados nos eventos de estado, ou o `id` da ação vinculada (`SmolStr`, reexportado por `klinegp` e `klinegp-gpui`) em `CustomHotkey`. Nunca contém um `KLineChartView`, handle de entidade ou referência mutável.
- Uma operação pode produzir vários eventos (por exemplo, adicionar um Overlay pode alterar tanto a lista quanto a seleção). Eles são despachados em ordem fixa.
- Quando nenhum callback de listener está registrado, a visualização não faz instantâneo nem comparação, então não há sobrecarga no caminho ocioso.
- Eventos do lote de estado só são emitidos após uma mudança real: definir valor igual ou fazer uma requisição sem mudança (`ToggleFullscreen` dentro de janela desktop, `RedrawCanvas` em build não web) não produz eventos. `CustomHotkey` é uma notificação pura de ação e é emitido a cada pressão correspondente sem comparação de snapshots.

## Eventos

| Variante | Carga útil | Quando dispara |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | O viewport, a marcação de acompanhamento automático, o intervalo visível principal ou o comprimento da série mudaram. `range` é o intervalo visível de `PaneId(0)` incluindo overscan e é `None` antes do layout; `bar_count` inclui uma barra em formação. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | O estado ajustado do cursor em cruz mudou, incluindo quando ele é limpo para `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | A lista de Overlays, âncoras, estilo, bloqueio ou visibilidade mudou. A carga útil é uma cópia de todos os Overlays, incluindo ocultos e bloqueados, na ordem do host. Mudanças apenas de seleção ou apenas da ferramenta ativa não o disparam. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | O Overlay selecionado mudou, incluindo a desmarcação. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | A ferramenta de desenho ativa mudou, incluindo o retorno ao modo de seleção (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | A lista de marcadores mudou de fato via `replace_markers` ou `clear_markers`. A carga útil é uma cópia de todos os marcadores na ordem do host. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | O estado de prévia de hover ou de detalhe fixado mudou, incluindo quando é limpo. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | O status de assinatura em tempo real realmente mudou: início ou parada, sucesso ou falha da assinatura, fechamento do canal de atualizações ou limpeza automática por carregamento, troca ou substituição de dados. É emitido uma única vez por mudança real de status. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | O layout configurado de painéis mudou de fato. Compara a quantidade e a ordem dos painéis, `id`, `kind` e `height_ratio` de cada painel, e o painel maximizado; mudanças apenas em `y_axes` ou `indicators` não o disparam. `panes` é o layout configurado completo mesmo enquanto um painel está maximizado, e `maximized` informa o painel maximizado temporário separadamente. Disparado por `create_indicator_pane` / `create_registered_indicator_pane`, `set_pane_height_ratio` com sucesso, `remove_indicator` (incluindo a remoção automática de um painel de indicador), `remove_pane`, `set_pane_maximized`, e ao final de um arraste de divisória quando uma proporção mudou de fato. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Uma ação de zoom ou rolagem mudou de fato o viewport horizontal. Despachado após os eventos de estado (após `VisibleRangeChanged`), um evento por ação. `ViewportActionKind` é `{ Zoom, Scroll }`: o zoom pela roda é `Zoom` no painel visível atingido pelo ponteiro; o teclado `Plus`/`Minus` é `Zoom` e as setas esquerda/direita / `PageUp` / `PageDown` / `Home` / `End` são `Scroll` no primeiro painel visível do layout efetivo; o arraste esquerdo para deslocar é `Scroll` no painel onde o botão foi pressionado, mesmo que o ponteiro atravesse painéis (recorre ao painel atingido se ausente); o programático `zoom_at_*` é `Zoom` e `scroll_*` / `scroll_to_real_time` é `Scroll` no painel informado ou no primeiro painel visível do layout efetivo. `set_viewport` nunca o dispara; no-ops, alvos inválidos, interruptores desativados e entradas fora do plot não disparam nada; uma mudança apenas de `auto_follow` não é uma ação de viewport. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | O usuário clica com o botão esquerdo em um candle do painel principal: o painel de preço principal deve estar visível, o pressionamento e a soltura devem atingir o mesmo slot de candle principal e o mesmo painel, e o ponteiro deve se mover no máximo `DRAG_START_THRESHOLD_PX` (3 px lógicos). `data_index` é o índice de slot de candle arredondado em `[0, len)` sem limitar e inclui uma barra em formação; `bar` é lido da `Series` atual no momento do evento e corresponde a `Series::get(data_index)`. Áreas vazias, preenchimento à direita, eixo de preços, outros painéis, acertos de legenda, acertos de Overlay, ferramenta ou sessão de Overlay ativa, bolhas de marcador, barra de ferramentas de Overlay, diálogo de parâmetros de indicador, menu agrupado, painel de estilo e seus popups, banner de nova tentativa, divisórias, marcador ativo e painel principal oculto não disparam nada. Zoom ou rolagem desativados não suprimem a notificação de clique. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | O usuário terminou de arrastar uma divisória de painel (soltar o mouse, sair do mouse que termina o arraste ou perder o foco). Emitido exatamente uma vez por arraste; `divider_index` corresponde a `resizing_divider()` e `left` / `right` são os ids dos painéis adjacentes no início do arraste. Nenhum `PanesChanged` é emitido durante o arraste; ao final, `PanesChanged` vem primeiro somente se uma proporção mudou de fato, depois `PaneDividerDragged`. Soltar sem movimento emite somente `PaneDividerDragged`; um término ou cancelamento programático não o emite. |
| `CustomHotkey` | `{ id: SmolStr }` | Combinação `CustomHotkeyBinding` (`with_custom_binding`) correspondeu (não consumida pela UI modal nem `with_binding`). Despachado à parte; fora do lote de snapshots. |

## Ordem de despacho e regras

- A ordem fixa do lote de estado é `VisibleRangeChanged` → `CrosshairChanged` → `PriceScaleChanged` → `VisibleBarsChanged` → `OverlaysChanged` → `MarkersChanged` → `IndicatorReplaced` → `IndicatorRemoved` → `PaneDividerDragged` → `SelectionChanged` → `CrosshairClickChanged` (inalterada para o lote). Na declaração do enum, `CustomHotkey` vem logo após `PaneDividerDragged` como 13.ª variante; é despachado separadamente e nunca entra nessa ordem de snapshots.
- A ordem relativa dos cinco eventos originais não muda. Os dois eventos de marcadores são acrescentados depois de `OverlayToolChanged`, primeiro `MarkersChanged` e depois `MarkerInteractionChanged`.
- `RealtimeStatusChanged` é acrescentado após os sete tipos de evento existentes e só é emitido quando `RealtimeStatus` realmente muda (incluindo falhas e fechamento do canal). Um lote de atualizações em tempo real drenado de uma assinatura é aplicado na ordem de chegada e emite seus eventos uma única vez no fim do lote, não uma vez por atualização.
- `PanesChanged` é acrescentado após `RealtimeStatusChanged`. Compara a quantidade e a ordem dos painéis do layout completo, o id, kind e `height_ratio` de cada painel, e o painel maximizado, ignorando mudanças apenas em `y_axes` e `indicators`. Sua carga útil é o layout configurado completo, mesmo em modo maximizado, e `maximized` é informado separadamente.
`ViewportAction`, `CandleBarClicked` e `PaneDividerDragged` são eventos de ação colocados após todos os eventos de estado no lote de snapshots. `CustomHotkey` também é notificação de ação e não diff de estado: é emitido imediatamente quando um atalho `with_custom_binding` corresponde (após checagens integradas/modais e `with_binding`).
- Um arraste de divisória não emite nenhum `PanesChanged` durante o arraste. Ao soltar, sair do mouse que termina o arraste ou perder o foco, emite primeiro `PanesChanged` se uma proporção mudou de fato e depois exatamente um `PaneDividerDragged`; soltar sem movimento emite somente `PaneDividerDragged`. Um término ou cancelamento programático termina o arraste sem `PaneDividerDragged`.
- `CandleBarClicked` só é emitido após um clique esquerdo que passa nas verificações de limite e mesmo slot e atinge o painel de preço principal visível; `data_index` inclui a barra em formação e `bar` corresponde à série atual no momento do evento. Nenhuma nova API pública é adicionada para notificações de clique e viewport.
O despacho é síncrono e transmite na ordem de registro dos listeners tanto para assinaturas `subscribe_chart_events` quanto para `ChartEventListener::on_chart_event` (via `set_config_view_callback`), incluindo `CustomHotkey`.
- Os callbacks devem retornar rapidamente e não devem modificar a visualização atual de forma síncrona nem provocar uma atualização reentrante da mesma entidade.
- O instantâneo de eventos armazena apenas a revisão dos marcadores e os IDs de marcador em hover/ativo, então um host que nunca chamou `replace_markers` não recebe eventos de marcadores.

## Listeners e assinaturas

`ChartEventListener` é uma tabela de callbacks clonável. Os clones compartilham a mesma tabela, então adicionar ou remover handlers em um clone afeta a cópia instalada em uma visualização. A exceção é `with_handler`: ele constrói um novo listener contendo apenas aquele handler e deixa o listener original e seus clones intactos.

| Método | Comportamento |
|---|---|
| `ChartEventListener::new()` | Cria um listener vazio que não recebe eventos. |
| `with_handler(handler)` | Retorna um novo listener contendo apenas este handler; o listener original e seus clones não são modificados. |
| `add_handler(handler)` | Acrescenta um callback `Fn(&ChartEvent) + Send + Sync` e retorna seu `ChartEventSubscriptionId`. Registrar o mesmo callback duas vezes gera IDs diferentes e o chama duas vezes. |
| `remove_handler(id)` | Remove um callback; retorna `false` para um ID desconhecido ou já removido. |
| `clear_handlers()` | Remove todos os callbacks e retorna quantos foram removidos. Os IDs de assinatura permanecem monotônicos e nunca são reutilizados. |
| `handler_count()` | Número de callbacks registrados atualmente. |
| `has_handler()` | Se pelo menos um callback está registrado. |
| `dispatch(&ChartEvent)` | Despacha um evento de forma síncrona para o instantâneo de callbacks; não faz nada para um listener vazio. |

A visualização envolve essas primitivas com APIs de assinatura que também mantêm o estado de referência dos eventos:

| Método da visualização | Comportamento |
|---|---|
| `event_listener()` | Retorna uma referência ao listener atual. |
| `set_event_listener(listener)` | Instala, substitui ou limpa o listener. Retorna `false` quando a mesma tabela compartilhada ou um listener igualmente vazio já está instalado. Um listener não vazio recém-instalado começa com o estado atual como estado de referência. |
| `subscribe_chart_events(handler)` | Acrescenta um callback ao listener da visualização e retorna seu `ChartEventSubscriptionId`. O primeiro callback instala o estado de referência naquele momento. |
| `unsubscribe_chart_events(id)` | Remove uma assinatura; retorna `false` para um ID desconhecido. Remover o último callback descarta o estado de referência. |
| `clear_chart_event_subscriptions()` | Remove todos os callbacks da visualização e retorna quantos foram removidos. O estado de referência é descartado. |
| `chart_event_subscription_count()` | Número de callbacks registrados atualmente na visualização. |

- Instalar um listener ou adicionar a primeira assinatura usa o estado atual como estado de referência. Mudanças históricas não são reproduzidas.
- Remover o último callback descarta o estado de referência. A próxima assinatura parte do estado daquele momento e não emite mudanças ocorridas durante a lacuna.
- Para adicionar/remover dinamicamente, prefira as APIs de assinatura da visualização em vez de mutar o listener compartilhado retornado por `event_listener()`, porque este último ignora a redefinição do estado de referência.
- Os IDs de assinatura são alocados monotonicamente pelo listener, nunca são reutilizados após a remoção e só têm significado para o listener que os emitiu.

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::PaneDividerDragged { pane_id, split_ratio } => {
            println!("pane {pane_id} split -> {split_ratio:.3}");
        }
        ChartEvent::CustomHotkey { id } => {
            // Standalone application hotkey event; id is a SmolStr.
            println!("custom hotkey: {id}");
        }
        _ => {} // ChartEvent is #[non_exhaustive]; keep a wildcard arm outside its crate.
    }
});

view.unsubscribe_chart_events(subscription);
```

## Limites

- `ChartEvent` tem 13 variantes: doze tipos do lote de estado mais `CustomHotkey` para atalhos da aplicação. Não há domínio separado para interações mais finas, mudanças de tema ou atualizações de indicadores.
- Prioridades, filtros condicionais, debounce e filas assíncronas não são suportados; os callbacks são executados de forma síncrona na chamada emissora.
- Não há assinatura curinga: um callback recebe todos os eventos e deve corresponder às variantes de seu interesse.
- As cargas úteis dos eventos contêm apenas valores de estado público; não expõem a visualização, a cena nem handles mutáveis.
- Os callbacks não devem modificar a visualização nem provocar atualizações reentrantes de forma síncrona; agende esse trabalho para um quadro posterior.

## Relacionado

- [Incorporação](embedding.md) — montar uma visualização, conectar um listener de eventos e ligar o estado do host.
- [Marcadores de eventos](markers.md) — dados de marcadores, interação e as duas variantes de evento de marcadores.
- [Desenho e Overlays](overlays.md) — operações de Overlay que disparam `OverlaysChanged`, `SelectionChanged` e `OverlayToolChanged`.
- [Referência da API View](api-view.md) — os métodos de assinatura de eventos na referência agrupada da visualização.
