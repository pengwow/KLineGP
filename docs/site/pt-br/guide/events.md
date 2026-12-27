---
title: Eventos
description: As oito variantes de ChartEvent, ordem fixa de despacho, ChartEventListener e semântica de estado de referência das assinaturas dinâmicas.
---

# Eventos

O KLineGP notifica o código do host sobre mudanças de estado público por meio de oito variantes de `ChartEvent`. Os eventos carregam apenas os valores de estado alterados, nunca uma entidade ou referência mutável. O despacho é síncrono e ocorre depois que a visualização aplicou a mudança, então os callbacks observam um instantâneo consistente do estado público.

## Modelo de eventos

- A carga útil de um `ChartEvent` contém apenas valores de estado público. Ela não carrega entidade do GPUI, referência mutável nem handle de closure.
- Uma operação pode produzir vários eventos (por exemplo, adicionar um Overlay pode alterar tanto a lista quanto a seleção). Eles são despachados em ordem fixa.
- Quando nenhum callback de listener está registrado, a visualização não faz instantâneo nem comparação, então não há sobrecarga no caminho ocioso.
- Os eventos só são emitidos após uma mudança real; definir um valor igual não faz nada e não despacha nada.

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

## Ordem de despacho e regras

- A ordem fixa é `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`.
- A ordem relativa dos cinco eventos originais não muda. Os dois eventos de marcadores são acrescentados depois de `OverlayToolChanged`, primeiro `MarkersChanged` e depois `MarkerInteractionChanged`.
- `RealtimeStatusChanged` é acrescentado após os sete tipos de evento existentes e só é emitido quando `RealtimeStatus` realmente muda (incluindo falhas e fechamento do canal). Um lote de atualizações em tempo real drenado de uma assinatura é aplicado na ordem de chegada e emite seus eventos uma única vez no fim do lote, não uma vez por atualização.
- O despacho é uma transmissão síncrona na ordem de registro. Os handlers são coletados em um instantâneo no início do despacho, então callbacks adicionados ou removidos durante um callback não afetam a rodada atual.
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
use klinegp::ChartEvent;

let subscription = chart.update(cx, |view, _cx| {
    view.subscribe_chart_events(|event| {
        if let ChartEvent::VisibleRangeChanged {
            bar_count,
            auto_follow,
            ..
        } = event
        {
            println!("visible bars: {bar_count}, auto-follow: {auto_follow}");
        }
    })
});

// Later, remove only that callback again; removing the last one drops the baseline.
chart.update(cx, |view, _cx| {
    view.unsubscribe_chart_events(subscription)
});
```

## Limites

- Existem apenas oito tipos de eventos de estado. Não há domínio separado para interações mais finas, mudanças de tema ou atualizações de indicadores.
- Prioridades, filtros condicionais, debounce e filas assíncronas não são suportados; os callbacks são executados de forma síncrona na chamada emissora.
- Não há assinatura curinga: um callback recebe todos os eventos e deve corresponder às variantes de seu interesse.
- As cargas úteis dos eventos contêm apenas valores de estado público; não expõem a visualização, a cena nem handles mutáveis.
- Os callbacks não devem modificar a visualização nem provocar atualizações reentrantes de forma síncrona; agende esse trabalho para um quadro posterior.

## Relacionado

- [Incorporação](embedding.md) — montar uma visualização, conectar um listener de eventos e ligar o estado do host.
- [Marcadores de eventos](markers.md) — dados de marcadores, interação e as duas variantes de evento de marcadores.
- [Desenho e Overlays](overlays.md) — operações de Overlay que disparam `OverlaysChanged`, `SelectionChanged` e `OverlayToolChanged`.
- [Referência da API View](api-view.md) — os métodos de assinatura de eventos na referência agrupada da visualização.
