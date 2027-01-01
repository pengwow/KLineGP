---
title: Eventos
description: As dezesseis variantes de ChartEvent (dez eventos do lote de estado, eventos de gesto/ação, CustomHotkey e os dois eventos modais de edição de texto do host), ordem fixa de despacho, ChartEventListener e semântica de linha de base das assinaturas dinâmicas.
---

# Eventos

O KLineGP notifica o código do host por meio de 16 variantes de `ChartEvent`. Dez variantes informam mudanças de estado público e formam o lote de estado de ordem fixa, despachado de forma síncrona após a visualização aplicar uma mudança para que callbacks observem um instantâneo consistente. `ViewportAction`, `CandleBarClicked` e `PaneDividerDragged` são eventos de gesto/ação acrescentados depois dos eventos de estado; `CustomHotkey` é despachado separadamente quando uma vinculação de atalho personalizado corresponde; `OverlayTextEditRequested` e `OverlayTextEditClosed` fecham o ciclo de edição de texto modal do host. Eventos carregam apenas valores públicos, nunca uma entidade ou referência mutável. `ChartEvent` é `#[non_exhaustive]`, então um `match` fora do seu crate definidor precisa de um braço de fallback `_`.

## Modelo de eventos

- A carga de um `ChartEvent` contém apenas valores públicos: valores de estado alterados nos eventos de estado, ou o `id` da ação vinculada (`SmolStr`, reexportado por `klinegp` e `klinegp-gpui`) em `CustomHotkey`. Nunca contém um `KLineChartView`, handle de entidade ou referência mutável.
- Uma operação pode produzir vários eventos (por exemplo, adicionar um Overlay pode alterar tanto a lista quanto a seleção). Eles são despachados em ordem fixa.
- Quando nenhum callback de listener está registrado, a visualização não faz instantâneo nem comparação, então não há sobrecarga no caminho ocioso.
- Eventos do lote de estado só são emitidos após uma mudança real: definir um valor igual ou fazer uma requisição sem mudança não produz eventos. Eventos de ação (`CustomHotkey`, `OverlayTextEditRequested`, `OverlayTextEditClosed`) são notificações e são emitidos na operação que os dispara sem comparar instantâneos de estado.

## Eventos

| Variante | Carga útil | Quando dispara |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | O viewport, a marcação de acompanhamento automático, o intervalo visível principal ou o comprimento da série mudaram. `range` é o intervalo visível de `PaneId(0)` incluindo overscan e é `None` antes do layout; `bar_count` inclui uma barra em formação. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | O estado ajustado do cursor em cruz mudou, incluindo quando ele é limpo para `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | A lista de Overlays, âncoras, estilo, texto, bloqueio ou visibilidade mudou. A carga útil é uma cópia de todos os Overlays, incluindo ocultos e bloqueados, na ordem de desenho. Mudanças apenas de seleção ou apenas da ferramenta ativa não o disparam. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | A seleção primária ou múltipla mudou, incluindo a desmarcação. `selected_overlays` é ordenada pela ordem de desenho; `selected_overlay` é o id primário. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | A ferramenta de desenho ativa mudou, incluindo o retorno ao modo de seleção (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | A lista de marcadores mudou de fato via `replace_markers` ou `clear_markers`. A carga útil é uma cópia de todos os marcadores na ordem do host. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | O estado de prévia de hover ou de detalhe fixado mudou, incluindo quando é limpo e quando a navegação por teclado `PreviousMarker`/`NextMarker` seleciona um marcador ativo. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | O status de assinatura em tempo real realmente mudou: início ou parada, sucesso ou falha da assinatura, fechamento do canal ou limpeza automática por carregamento, troca ou substituição de dados. É emitido uma única vez por mudança real de status. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | O layout configurado de painéis mudou de fato. Compara a quantidade e a ordem dos painéis, `id`, `kind` e `height_ratio` de cada painel, e o painel maximizado; mudar apenas `y_axes` ou `indicators` não o dispara. `panes` é o layout configurado completo mesmo enquanto um painel está maximizado, e `maximized` informa o painel maximizado temporário separadamente. |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | A disponibilidade ou a profundidade das pilhas do histórico de edição de Overlays mudou após uma edição, desfazer, refazer, limpeza ou restauração do workspace. Os bits de capacidade informam apenas pilhas não vazias e não incluem portões transitórios como diálogo de parâmetros, edição de texto ou gesto de ponteiro. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Uma ação de zoom ou rolagem mudou de fato o viewport horizontal. Despachado após os eventos de estado (após `VisibleRangeChanged`), um evento por ação. `ViewportActionKind` é `{ Zoom, Scroll }`. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | O usuário clica com o botão esquerdo em um candle do painel principal: o pressionamento e a soltura devem atingir o mesmo slot de candle principal e o mesmo painel dentro de `DRAG_START_THRESHOLD_PX` (3 px lógicos). `data_index` inclui uma barra em formação e `bar` corresponde à `Series` atual no momento do evento. Áreas vazias, eixos, outros painéis, acertos de legenda/Overlay/marcador/barra de ferramentas/diálogo/popup, um separador e uma ferramenta ou sessão de Overlay ativa não emitem nada. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | O usuário terminou de arrastar um separador de painel (soltar o mouse, sair do mouse que termina o arraste ou perder o foco). Emitido exatamente uma vez por arraste; `divider_index` corresponde a `resizing_divider()` e `left` / `right` são os ids dos painéis adjacentes no início do arraste. Nenhum `PanesChanged` é emitido durante o arraste; ao final, `PanesChanged` vem primeiro somente se uma proporção mudou de fato, depois `PaneDividerDragged`. |
| `CustomHotkey` | `{ id: SmolStr }` | A combinação de `CustomHotkeyBinding` (`with_custom_binding`) correspondeu, fora do consumo modal/`with_binding`. Despachado separadamente; não faz parte do lote de instantâneos de estado. |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | O caminho de recuperação de edição de texto modal do host entrou em edição para um Overlay textual existente, visível e desbloqueado (`begin_overlay_text_edit` ou clique duplo). A visualização aguarda o host chamar `commit_overlay_text_edit` ou `cancel_overlay_text_edit` e não cria um editor embutido. |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | Uma sessão de edição de texto terminou. `committed: true` somente após um commit bem-sucedido que alterou o texto; cancelar, commit inalterado, Escape, clique fora, exclusão/ocultação/bloqueio do objeto e restauração do workspace emitem `committed: false`. Sempre emitido exatamente uma vez por sessão, após quaisquer eventos de estado da mesma operação. |

## Ordem de despacho e regras

- A ordem fixa do lote de estado é `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged`.
- `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `OverlayTextEditRequested` e `OverlayTextEditClosed` são eventos de ação acrescentados após os eventos de estado da mesma operação (para um commit: `HistoryChanged` e `OverlaysChanged`, depois `OverlayTextEditClosed { committed: true }`). `CustomHotkey` é emitido separadamente quando um atalho `with_custom_binding` corresponde.
- Um arraste de separador não emite nenhum `PanesChanged` durante o arraste. Ao soltar pelo usuário, sair do mouse que termina o arraste ou perder o foco, emite primeiro `PanesChanged` somente se uma proporção mudou de fato e depois exatamente um `PaneDividerDragged`; soltar sem movimento emite somente `PaneDividerDragged`. Um término ou cancelamento programático termina o arraste sem `PaneDividerDragged`.
- Enquanto uma edição de texto aguarda o host, Escape/clique fora cancelam e emitem um `OverlayTextEditClosed { committed: false }`; a perda de foco mantém o estado de edição para que o modal do host possa confirmar ou cancelar, e outros gestos são bloqueados. Excluir, ocultar ou bloquear um objeto cancela a edição no mesmo lote que o resultante `OverlaysChanged`/`SelectionChanged`. Uma restauração bem-sucedida do workspace limpa o histórico de edição e emite `HistoryChanged`, `OverlaysChanged`/`SelectionChanged` conforme aplicável, e depois `OverlayTextEditClosed { committed: false }` se uma edição estava pendente. Uma restauração com falha não muda nem emite nada.
- O despacho é síncrono e transmite na ordem de registro dos listeners tanto para assinaturas `subscribe_chart_events` quanto para handlers de `ChartEventListener`, incluindo `CustomHotkey`.
- Os callbacks devem retornar rapidamente e não devem modificar de forma síncrona a visualização atual nem provocar uma atualização reentrante da mesma entidade.
- O instantâneo de eventos armazena apenas a revisão dos marcadores e os ids do marcador em hover/ativo, então um host que nunca chamou `replace_markers` não recebe eventos de marcadores.

## Marcadores, navegação por teclado e visualizações vinculadas

- A 0.8.0 mantém as mesmas 16 variantes de `ChartEvent`. `MarkersChanged` carrega os valores `ChartMarker` completos, então sua carga inclui o novo campo `pane` e `style` `{ color, shape }`; não existe novo tipo de evento de marcador.
- A navegação de marcadores por teclado (`HotkeyAction::PreviousMarker` / `NextMarker`, padrão `[`/`]`) seleciona um marcador ativo, limpa o hover e emite exatamente um `MarkerInteractionChanged` pelo caminho normal do lote de estado. Nunca emite `MarkersChanged`, `SelectionChanged`, `ViewportAction` nem `HistoryChanged`; sem alvo navegável a tecla não é consumida e nada é emitido. Marcadores sem `MarkerDetail` nunca são alvos de navegação.
- Um `ChartLinkGroup` não adiciona variante de evento. Após uma mudança local de viewport ou cursor em cruz, a visualização de origem conclui sua própria atualização de estado e emite primeiro seus próprios eventos; os pares do grupo então aplicam o estado vinculado pelo caminho interno normal e cada um emite seus próprios eventos `VisibleRangeChanged` / `CrosshairChanged` existentes exatamente como em uma mudança local (mudanças de viewport e cursor em cruz de uma rodada vinculada se fundem em um lote de estado, com `VisibleRangeChanged` antes de `CrosshairChanged`). A aplicação vinculada nunca emite `ViewportAction`, nunca retransmite para a origem e nunca provoca laço de realimentação.
- O estado vinculado não é carregado nas cargas de eventos: `ChartLinkGroup` é um handle do lado do host (não serializado, não está em `workspace_store`, não faz parte de `ChartEvent`). Eventos de um par são despachados de forma síncrona durante a operação da origem, então a regra existente se aplica: um callback não deve modificar a visualização de forma síncrona nem provocar uma atualização reentrante da mesma entidade.
- A TUI não tem navegação de marcadores por `HotkeyAction` nem `ChartLinkGroup`; nenhum dos mecanismos altera o conjunto de eventos no renderizador de terminal.

## Listeners e assinaturas

`ChartEventListener` é uma tabela de callbacks clonável. Os clones compartilham a mesma tabela, então adicionar ou remover handlers em um clone afeta a cópia instalada em uma visualização. A exceção é `with_handler`: ele constrói um novo listener contendo apenas aquele handler e deixa o listener original e seus clones intactos.

| Método | Comportamento |
|---|---|
| `ChartEventListener::new()` | Cria um listener vazio que não recebe eventos. |
| `with_handler(handler)` | Retorna um novo listener contendo apenas este handler; o listener original e seus clones não são modificados. |
| `add_handler(handler)` | Acrescenta um callback `Fn(&ChartEvent) + Send + Sync` e retorna seu `ChartEventSubscriptionId`. Registrar o mesmo callback duas vezes gera ids diferentes e o chama duas vezes. |
| `remove_handler(id)` | Remove um callback; retorna `false` para um id desconhecido ou já removido. |
| `clear_handlers()` | Remove todos os callbacks e retorna quantos foram removidos. Os ids de assinatura permanecem monotônicos e nunca são reutilizados. |
| `handler_count()` | Número de callbacks registrados atualmente. |
| `has_handler()` | Se pelo menos um callback está registrado. |
| `dispatch(&ChartEvent)` | Despacha um evento de forma síncrona para o instantâneo de callbacks; não faz nada para um listener vazio. |

A visualização envolve essas primitivas com APIs de assinatura que também mantêm a linha de base dos eventos:

| Método da visualização | Comportamento |
|---|---|
| `event_listener()` | Retorna uma referência ao listener atual. |
| `set_event_listener(listener)` | Instala, substitui ou limpa o listener. Retorna `false` quando a mesma tabela compartilhada ou um listener igualmente vazio já está instalado. Um listener não vazio recém-instalado começa com o estado atual como linha de base. |
| `subscribe_chart_events(handler)` | Acrescenta um callback ao listener da visualização e retorna seu `ChartEventSubscriptionId`. O primeiro callback instala a linha de base naquele momento. |
| `unsubscribe_chart_events(id)` | Remove uma assinatura; retorna `false` para um id desconhecido. Remover o último callback descarta a linha de base. |
| `clear_chart_event_subscriptions()` | Remove todos os callbacks da visualização e retorna quantos foram removidos. A linha de base é descartada. |
| `chart_event_subscription_count()` | Número de callbacks registrados atualmente na visualização. |

- Instalar um listener ou adicionar a primeira assinatura usa o estado atual como linha de base. Mudanças históricas não são reproduzidas.
- Remover o último callback descarta a linha de base. A próxima assinatura parte do estado daquele momento e não emite mudanças ocorridas durante a lacuna.
- Para adicionar/remover dinamicamente, prefira as APIs de assinatura da visualização em vez de mutar o listener compartilhado retornado por `event_listener()`, porque este último ignora a redefinição da linha de base.
- Os ids de assinatura são alocados monotonicamente pelo listener, nunca são reutilizados após a remoção e só têm significado para o listener que os emitiu.

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged { .. } => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::HistoryChanged { can_undo, .. } => {
            println!("can undo: {can_undo}");
        }
        ChartEvent::OverlayTextEditRequested { overlay, current_text } => {
            // Open the host modal with current_text and later call commit/cancel.
            println!("edit {overlay:?}: {current_text}");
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

- `ChartEvent` tem 16 variantes, inalteradas na 0.8.0: dez tipos de evento do lote de estado, três eventos de gesto/ação (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), `CustomHotkey` e os dois eventos modais de edição de texto do host. Não há domínio separado para interações mais finas, mudanças de tema, atualizações de indicadores, navegação de marcadores, estado de visualização vinculada ou membresia de grupo de vinculação.
- Prioridades, filtros condicionais, debounce e filas assíncronas não são suportados; os callbacks são executados de forma síncrona na chamada emissora.
- Não há assinatura curinga: um callback recebe todos os eventos e deve corresponder às variantes de seu interesse.
- As cargas úteis dos eventos contêm apenas valores de estado público; não expõem a visualização, a cena nem handles mutáveis.
- Os callbacks não devem modificar a visualização nem provocar atualizações reentrantes de forma síncrona; agende esse trabalho para um quadro posterior.

## Relacionado

- [Incorporação](embedding.md) — montar uma visualização, conectar um listener de eventos e ligar o estado do host.
- [Marcadores de eventos](markers.md) — dados de marcadores, painéis, formas, navegação por teclado e as duas variantes de evento de marcadores.
- [Desenho e Overlays](overlays.md) — operações de Overlay que disparam `OverlaysChanged`, `SelectionChanged`, `HistoryChanged`, `OverlayTextEditRequested` e `OverlayTextEditClosed`.
- [Referência da API View](api-view.md) — os métodos de assinatura de eventos na referência agrupada da visualização.
