---
title: Referência da API View
description: Referência rápida agrupada dos métodos de KLineChartView, do carregamento de dados e do controle de viewport até indicadores, Overlays, marcadores, histórico, instantâneos do workspace, eventos e exportação.
---

# Referência da API View

Esta página é uma referência rápida agrupada dos métodos públicos de `KLineChartView` na versão atual. Cada tabela lista um nome de método com uma nota de comportamento em uma linha; tipos completos de parâmetros, tipos de retorno e comentários de documentação ficam em [docs.rs/klinegp](https://docs.rs/klinegp). Os métodos são agrupados por área funcional em vez da ordem do código-fonte, e todo método listado aqui pode ser chamado a partir do código do host. Para passo a passo, consulte [Integração de dados](data-integration.md), [Indicadores](indicators.md), [Desenho e Overlays](overlays.md) e [Capacidades](capabilities.md).

Uma sequência típica do host percorre vários grupos em seguida:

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

Métodos que retornam `bool` informam se o estado realmente mudou (um valor igual, um ID desconhecido ou uma ação indisponível retorna `false`); métodos que alocam uma instância ou aceitam uma lista inteira retornam `Option`, `Result` ou um novo ID. Métodos mutadores que precisam de um redesenho recebem o contexto `cx` do GPUI e notificam a visualização por conta própria, exceto `push_tick` e `push_bar`, que apenas marcam a visualização como suja e dependem do host para disparar o redesenho.

## Construtores e consultas de estado

| Método | Comportamento |
|---|---|
| `new(series, config, theme, cx)` | Cria a entidade da visualização a partir de uma série inicial, `ChartConfig` e tema base; não cria janela nem raiz. |
| `layout()` | Configuração atual dos painéis (arrastar divisórias atualiza imediatamente as proporções de altura dos painéis). |
| `solved_layout()` | Layout resolvido a partir do quadro mais recente; `None` antes da primeira pintura. |
| `maximized_pane()` | Painel maximizado no momento, ou `None` quando o layout completo está sendo exibido. |
| `axis_layout_options()` | Altura atual do eixo de tempo, larguras de eixos externos e espaçamento entre painéis em px lógicos. |
| `set_axis_layout_options(options, cx)` | Substitui essas opções de layout de eixo atomicamente; retorna se algo mudou. |
| `state()` | Estado atual do núcleo do gráfico: viewport, acompanhamento automático, cursor em cruz e revisão. |
| `viewport()` | Instantâneo atual do viewport em px lógicos. |
| `interaction()` | Estado atual de interação do núcleo (pan pendente, em pan, cursor em cruz, desenho, ...). |
| `resizing_divider()` | Índice da divisória de painel que está sendo arrastada; 0 está entre os painéis 0 e 1. |
| `frame_stats()` | Estatísticas da última pintura concluída (tempos de quadro, consumo da marca de suja, atualizações em tempo real). |
| `marker_layout_stats()` | `MarkerLayoutStats` da cena construída mais recentemente; valores padrão antes de existir qualquer cache de cena. Mudanças de marcador/viewport o atualizam após a próxima pré-pintura bem-sucedida, e limpar o cache de cena retorna valores padrão até a cena ser reconstruída. |
| `text_cache_stats()` | Estatísticas acumuladas do cache de texto. |
| `accessibility_summary()` | Resumo de acessibilidade localizado: símbolo, período, contagem de barras, contagem de Overlays, seleção, ferramenta ativa e tema. |

## Painéis

| Método | Comportamento |
|---|---|
| `create_indicator_pane(key, insert, cx)` | Cria atomicamente um novo painel de indicador e sua instância integrada; `insert: PaneInsert` é `After(PaneId)` ou `End`. Retorna `None` para chave inválida, alvo `After` desconhecido ou IDs de painel/indicador esgotados, sem alterar o layout nem o estado. |
| `create_registered_indicator_pane(key, insert, cx)` | Mesma criação atômica a partir de uma definição personalizada registrada; retorna `Result<(PaneId, IndicatorId), IndicatorBuildError>`, com `Invalid` para alvo desconhecido ou IDs esgotados. |
| `remove_pane(pane, cx)` | Remove um painel não principal e seus indicadores; `false` para o painel principal ou um ID desconhecido. Os IDs restantes não são renumerados; remover o painel maximizado restaura primeiro o layout completo. |
| `set_pane_height_ratio(pane, ratio, cx)` | Grava apenas o peso de altura configurado; exige um ratio finito `> 0`, retorna se algo mudou, emite `PanesChanged` em caso de sucesso e não resulta geometria nem reinicia a interação. |
| `set_pane_maximized(pane, cx)` | Maximiza um painel (`Some`) ou restaura o layout completo (`None`); apenas um layout temporário de painel único é resolvido, então `layout()` mantém a configuração completa. Retorna `false` quando não muda ou para um painel desconhecido. |

`maximized_pane()` informa o painel maximizado ativo, ou `None`.

## Dados e carregamento

| Método | Comportamento |
|---|---|
| `set_data(series, cx)` | Substitui a série: redefine o carregador para `Idle`, reconstrói os indicadores, limpa caches e cursor em cruz, e notifica. O acompanhamento automático decide se o viewport volta à borda direita. |
| `set_turnover(turnover, cx)` | Define ou limpa a coluna de volume financeiro da série atual e reconstrói os indicadores; retorna `Result<(), SeriesError>`. |
| `push_tick(tick)` | Aplica um tick alinhado ao intervalo à barra em formação; atualizações válidas apenas marcam a visualização como suja e nunca notificam. |
| `push_bar(bar, turnover)` | Aplica uma barra completa em tempo real via `Series::apply_bar`; atualizações válidas apenas marcam a visualização como suja e nunca notificam. Retorna `Result<BarOutcome, SeriesError>`. |
| `realtime_status()` | `RealtimeStatus` atual: `Idle`, `Unsupported`, `Subscribing`, `Subscribed` ou `Error`. |
| `restart_realtime(cx)` | Desmonta a sessão atual e inicia uma assinatura para o símbolo e o período atuais; retorna se o carregador a aceitou. Sem carregador ou com série vazia termina em `Idle` e retorna `false`; um carregador sem suporte passa a `Unsupported` e retorna `false`. |
| `stop_realtime(cx)` | Interrompe a sessão de assinatura atual e retorna se estado ou recursos foram realmente liberados; o status volta a `Idle`. |
| `series()` | Referência à `Series` atual. |
| `set_loader(loader)` | Instala o `DataLoader` assíncrono usado pelas APIs de carregamento. |
| `load_latest(cx)` | Solicita a página mais recente; retorna `false` sem carregador. |
| `load_older(cx)` | Solicita uma página mais antiga; retorna `true` apenas quando está carregada, existe histórico mais antigo, a série não está vazia (tem uma primeira barra) e nenhuma requisição antiga está em andamento. |
| `retry_load(cx)` | Repete a última falha repetível; retorna `false` sem carregador ou quando o erro não é repetível. |
| `switch_symbol(symbol, cx)` | Troca o símbolo: limpa a série, reconstrói os indicadores, redefine o viewport e inicia uma requisição Latest; retorna `false` sem carregador. |
| `switch_period(period, cx)` | Troca o período com a mesma sequência de redefinição; retorna `false` sem carregador. |
| `apply_load_result(ticket, result, cx)` | Aplica um resultado do carregador contra seu `RequestTicket` e retorna o resultado `LoadApply` (`Stale`, `Ignored`, `Replaced`, `Prepended` ou `Failed`). |
| `load_status()` | `LoadStatus` atual (`Idle`, `Loading`, `Loaded` ou `Error`). |
| `loader_generation()` | Geração de carregamento atual; avança ao atualizar, trocar e na nova tentativa Latest. |
| `has_more_older()` | Se existe histórico mais antigo disponível para paginação. |
| `is_loading_latest()` | Se uma requisição Latest está em andamento. |
| `is_loading_older()` | Se uma requisição de página mais antiga está em andamento. |
| `is_realtime_dirty()` | Se atualizações de ticks ou barras em tempo real estão esperando o próximo prepaint. |
| `load_retry_rect()` | Área de acerto da nova tentativa em cache do banner de carregamento, se o banner estiver válido no momento. |
| `load_banner_layout()` | Layout em cache do banner de carregamento, ou `None` se ainda não foi desenhado ou está obsoleto. |

`push_bar` segue a mesma regra de `push_tick`: atualizações válidas apenas marcam a visualização como suja e contam uma atualização pendente; o host agenda o próximo quadro. Um carregamento Latest bem-sucedido inicia automaticamente uma assinatura em tempo real quando o carregador implementa `subscribe` e a série carregada não está vazia: `set_loader`, `set_data`, `switch_symbol`, `switch_period`, `load_latest`, um `retry_load` Latest e descartar a visualização desmontam primeiro a sessão atual; `load_older` e uma nova tentativa Older a deixam intacta. Uma assinatura com falha ou sem suporte nunca altera `LoadStatus` nem a série. Mudanças de assinatura são relatadas pelo evento `RealtimeStatusChanged` após os outros tipos de evento.

## Viewport e coordenadas

| Método | Comportamento |
|---|---|
| `set_viewport(viewport, cx)` | Atualização programática do viewport, limitada aos limites legais quando a largura da área de plotagem é conhecida; atualiza o acompanhamento automático e pode disparar o carregamento automático de uma página mais antiga. Emite apenas `VisibleRangeChanged`, nunca `ViewportAction`. |
| `scroll_by_distance(pane, distance_px, cx)` | Rola horizontalmente por uma distância em pixels; valores positivos vão para dados mais recentes, negativos para dados mais antigos. |
| `scroll_to_data_index(pane, data_index, cx)` | Rola um índice de dados contínuo (frações permitidas) até o centro horizontal, mantendo o nível de zoom. |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | Rola um horário em milissegundos UTC (entre barras permitido) até o centro horizontal. |
| `scroll_to_real_time(cx)` | Volta aos dados mais recentes e reativa o acompanhamento automático. |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | Aproxima ou afasta o painel em torno de uma coordenada x em px lógicos local à cena; `factor > 1` aproxima. |
| `zoom_at_data_index(pane, factor, data_index, cx)` | Aproxima ou afasta em torno de um índice de dados contínuo; `factor > 1` aproxima. |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | Aproxima ou afasta em torno de um horário em milissegundos UTC; `factor > 1` aproxima. |
| `convert_to_pixel(pane, data_index, price)` | Converte um índice de dados contínuo e um preço em pixels lógicos locais à cena usando a última cena construída. |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | Mesma conversão partindo de um horário em milissegundos UTC. |
| `convert_from_pixel(pane, position)` | Conversão inversa de pixels lógicos locais à cena para um índice de dados contínuo e um preço. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Converte usando um eixo Y específico; IDs de eixo desconhecidos retornam `None` (sem fallback para o eixo principal). |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Mesma conversão por horário em um eixo Y específico. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Conversão inversa em um eixo Y específico. |
| `visible_range(pane)` | Intervalo de índices de dados visíveis do painel, incluindo uma barra extra desenhada de cada lado. |
| `zoom_enabled()` | Se gestos e atalhos do usuário podem aplicar zoom; padrão `true`. |
| `scroll_enabled()` | Se gestos e atalhos do usuário podem rolar; padrão `true`. |
| `set_zoom_enabled(enabled)` | Ativa ou desativa o zoom do usuário por roda/teclado e as ações `ZoomIn`/`ZoomOut`; valor igual retorna `false`, e não repinta nem limpa o cursor em cruz ou a seleção. O `zoom_at_*` programático permanece disponível. |
| `set_scroll_enabled(enabled)` | Ativa ou desativa a rolagem do usuário por arraste/teclado e as ações `Scroll*`; valor igual retorna `false`, e não repinta nem limpa o cursor em cruz ou a seleção. O `scroll_*` programático e `set_viewport` permanecem disponíveis. |

Cada método `scroll_*` / `zoom_at_*` emite uma `ViewportAction` após `VisibleRangeChanged` quando retorna `true` e o viewport mudou de fato: `zoom_at_*` usa o kind `Zoom`, enquanto `scroll_*` e `scroll_to_real_time` usam `Scroll`; o painel é o informado explicitamente, ou o primeiro painel visível do layout efetivo para `scroll_to_real_time`. `set_viewport` emite apenas `VisibleRangeChanged`, nunca `ViewportAction`. Veja [Eventos](events.md) para todos os eventos e a ordem fixa de despacho.

Quando a visualização pertence a um `ChartLinkGroup` (veja [Vinculação de visualizações (GPUI)](#vinculacao-de-visualizacoes-gpui)), qualquer mudança local na janela de tempo visível ou no cursor em cruz do painel principal — incluindo gestos, estes métodos de viewport, atualizações de dados/tempo real, redimensionamento, maximização/restauração, alternância de eixo de preços compacto e realocação de acompanhamento automático — é transmitida após a atualização de estado local e os eventos locais. Os pares aplicam o estado vinculado silenciosamente por um caminho interno e emitem seus próprios eventos `VisibleRangeChanged`/`CrosshairChanged` existentes; uma aplicação vinculada nunca emite `ViewportAction` nem retransmite.

## Indicadores

| Método | Comportamento |
|---|---|
| `indicators()` | `IndicatorSet` atual (entradas, chaves de parâmetros, saídas e visibilidade por saída). |
| `create_indicator(pane, key, cx)` | Cria uma instância de indicador integrado no eixo principal do painel; `None` para chave inválida ou painel desconhecido. |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | Cria uma instância integrada vinculada a um eixo Y específico; um ID de eixo desconhecido é normalizado para o eixo principal. |
| `remove_indicator(id, cx)` | Remove a instância; um painel não principal que fica sem indicadores também é removido. |
| `toggle_indicator_output(id, output_index, cx)` | Inverte a visibilidade de uma saída (mesmo efeito de clicar nela na legenda). |
| `set_indicator_key(id, key, cx)` | Substitui a chave de parâmetros de uma instância integrada fora do diálogo; preserva a visibilidade das saídas e deixa a instância antiga intacta em caso de falha. |
| `open_param_dialog(id, cx)` | Abre o diálogo de parâmetros de uma instância; `false` para ID desconhecido ou indicador sem parâmetros. |
| `confirm_param_dialog(cx)` | Valida e aplica os valores do diálogo; entrada inválida mantém o diálogo aberto com um erro. |
| `cancel_param_dialog(cx)` | Fecha o diálogo sem alterar parâmetros. |
| `param_dialog()` | Estado atual do diálogo de parâmetros, ou `None`. |
| `register_indicator(definition)` | Registra uma `IndicatorDefinition` Rust no registro desta visualização; rejeita IDs duplicados e metadados inválidos. |
| `indicator_registry()` | Registro de indicadores personalizados da visualização (os integrados não são listados). |
| `create_registered_indicator(pane, key, cx)` | Cria uma instância a partir de uma definição registrada no eixo principal do painel. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | Cria uma instância registrada vinculada a um eixo Y específico (ID de eixo desconhecido volta ao eixo principal). |
| `set_registered_indicator_params(id, key, cx)` | Substitui os parâmetros de uma instância registrada (apenas a mesma definição); uma falha mantém a instância antiga. |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | Monta/desmonta catálogo compartilhado somente leitura (`true` só se o `Arc` mudou, sem rebuild nem `notify`) ou o consulta. |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | Define/limpa/lê `IndicatorOutputStyle` por saída; valor inválido ou igual devolve `false` sem notify e mudança limpa cache de cena e notifica. |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | Captura somente leitura na ordem de inserção dos `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` (sem efeitos em `notify`/cache; só captura). |

## Eixos Y

| Método | Comportamento |
|---|---|
| `y_axes(pane)` | Eixos Y configurados no painel na ordem de desenho; o primeiro é o eixo principal. |
| `y_axis(pane, axis_id)` | Busca um eixo Y configurado pelo seu ID estável. |
| `y_axis_layouts(pane)` | Retângulos resolvidos dos eixos do painel no layout mais recente. |
| `axis_scales(pane)` | Escalas de preço resolvidas por eixo a partir da última cena construída. |
| `price_scale(pane)` | Escala resolvida do eixo principal do painel a partir da última cena construída. |
| `add_y_axis(pane, axis, cx)` | Adiciona uma instância de eixo Y em tempo de execução; rejeita IDs duplicados e painéis desconhecidos. |
| `update_y_axis(pane, axis, cx)` | Substitui uma configuração de eixo Y existente por ID. |
| `remove_y_axis(pane, axis_id, cx)` | Remove um eixo Y; indicadores explicitamente vinculados a ele voltam ao eixo principal. |
| `set_indicator_axis(id, y_axis_id, cx)` | Vincula uma instância de indicador a um eixo Y do seu painel; `None` ou ID desconhecido significa o eixo principal. |

## Overlays e barras de ferramentas

| Método | Comportamento |
|---|---|
| `overlays()` | Todos os Overlays na ordem de desenho. |
| `overlay(id)` | Busca um Overlay por ID. |
| `selected_overlay()` | ID do Overlay selecionado primário, ou `None`. |
| `selected_overlays()` | Todos os ids selecionados na ordem de desenho; objetos ocultos são excluídos. |
| `select_overlay(id, cx)` | Seleciona um Overlay visível. |
| `select_overlays(ids, primary, cx)` | Substitui atomicamente a seleção por ids visíveis deduplicados e um id primário (recorre ao último selecionado ou `None`). |
| `toggle_overlay_selection(id, cx)` | Alterna um objeto visível na seleção; adicioná-lo o torna primário. |
| `clear_overlay_selection(cx)` | Limpa toda a seleção. |
| `select_all_overlays(cx)` | Seleciona todos os Overlays visíveis na ordem de desenho. |
| `active_overlay_tool()` | Ferramenta de desenho de uso único ativa, ou `None` no modo de seleção. |
| `set_overlay_tool(tool, cx)` | Ativa uma ferramenta de desenho ou volta ao modo de seleção; redefine o estado transitório de interação e limpa o cursor em cruz. |
| `delete_selected_overlay(cx)` | Exclui o Overlay selecionado primário, a menos que esteja bloqueado (API legada de alvo único). |
| `delete_selected_overlays(cx)` | Exclui todos os Overlays selecionados desbloqueados em uma única entrada de histórico; seleções bloqueadas permanecem. |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | Edição em massa de bloqueio ou visibilidade na seleção; retorna `true` quando algo mudou. |
| `apply_overlay_style_patch_to_selected(patch, cx)` | Aplica um `OverlayStylePatch` a todo Overlay selecionado desbloqueado; apenas os campos fornecidos mudam. |
| `remove_overlay(id, cx)` | Exclui o Overlay com esse ID se não estiver bloqueado; um ID desconhecido ou objeto bloqueado retorna `false` sem efeitos colaterais. Excluir o Overlay selecionado limpa a seleção; a ferramenta de desenho ativa é mantida, qualquer rascunho de desenho é descartado e os estados transitórios do ponteiro e o cursor em cruz são redefinidos. Diferente deste método, `clear_overlays` ainda exclui objetos bloqueados e limpa a ferramenta ativa. |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | Lista ids correspondentes ou remove ids deduplicados, pulando bloqueados (`skipped_locked`, nunca forçados) e desconhecidos (`skipped_unknown`). Só a remoção não vazia emite um `OverlaysChanged` e depois no máximo um `SelectionChanged`; caso contrário, zero efeitos. |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | Consulta e depois remove; passe `locked: Some(false)` para evitar objetos bloqueados correspondentes. Diferente de `clear_overlays`, nunca força a remoção de bloqueados. |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | Aplica `#RRGGBB`/`#RRGGBBAA` ao Overlay selecionado desbloqueado (`Err` em formato inválido; `Ok(false)` sem seleção/bloqueado/inalterado). |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | Leituras `Option<Rect>` e `Option<(&str, bool)>` da caixa hex (`None` com painel oculto). |
| `set_overlay_locked(id, locked, cx)` | Define o estado de bloqueio. |
| `set_overlay_visible(id, visible, cx)` | Define a visibilidade; ocultar o objeto selecionado também limpa a seleção. |
| `clear_overlays(cx)` | Remove todos os Overlays (incluindo os bloqueados) e limpa a seleção e a ferramenta ativa. |
| `replace_overlays(overlays, cx)` | Substitui toda a lista atomicamente; uma falha de validação deixa o estado atual inalterado. |
| `create_overlay(kind, anchors, cx)` | Cria um Overlay concluído com âncoras de dados e retorna seu novo ID. |
| `set_overlay_style(id, style, cx)` | Substitui o estilo de um Overlay; `false` para estilos inválidos, IDs desconhecidos ou objetos bloqueados. |
| `set_overlay_text(id, text, cx)` | Atualiza o texto de um Overlay textual desbloqueado (linha única não vazia, no máximo 160 escalares Unicode). |
| `editing_overlay_text()` | ID do Overlay textual aguardando writeback modal do host no momento, ou `None`. |
| `begin_overlay_text_edit(id, cx)` | Entra no estado de edição modal do host para um Overlay textual existente visível e desbloqueado, bloqueia desfazer/refazer e gestos, emite `OverlayTextEditRequested`. |
| `commit_overlay_text_edit(id, text, cx)` | Valida e grava o texto do host via `ChartState::set_overlay_text` (uma entrada de histórico), limpa o estado de edição e emite `OverlaysChanged` e depois `OverlayTextEditClosed { committed: true }`; casos inválidos/inalterados/ocultos/bloqueados seguem o guia de Overlays. |
| `cancel_overlay_text_edit(cx)` | Limpa o estado de edição sem gravar e emite `OverlayTextEditClosed { committed: false }`. |
| `copy_selected_overlays()` | Retorna `Option<OverlayClipboard>` para a seleção atual (incluindo objetos bloqueados/ocultos); sem mudança de histórico. |
| `cut_selected_overlays(cx)` | Copia e exclui atomicamente a seleção apenas quando todos os objetos selecionados estão desbloqueados; caso contrário, `None` com zero efeitos. |
| `paste_overlays(clipboard, offset, cx)` | Valida o lote, aloca ids novos, preserva geometria relativa/estilo/texto/visibilidade, desbloqueia e seleciona as cópias, registra uma entrada de histórico; retorna os novos ids ou `OverlayClipboardError`. |
| `duplicate_selected_overlays(cx)` | Copia e cola com o deslocamento de tempo fixo equivalente a dez barras, independente do cursor em cruz. |
| `overlay_hit_at(position)` | Testa um ponto lógico local à cena contra alças e corpos de Overlays. |
| `overlay_handle_rects()` | Retângulos das alças do Overlay visível selecionado em px lógicos locais à cena. |
| `overlay_toolbar_layout()` | Layout somente leitura da barra de ferramentas Overlay plana em px lógicos locais à janela; `None` quando desativada ou ainda não desenhada. |
| `overlay_toolbar_button_rect(action)` | Retângulo de um botão da barra de ferramentas no layout mais recente. |
| `expanded_overlay_tool_group()` | Grupo da barra de ferramentas expandido no momento, se o modo agrupado estiver ativado e um menu estiver aberto. |
| `toggle_overlay_tool_group(group, cx)` | Abre, fecha ou alterna o menu da barra de ferramentas agrupada. |
| `close_overlay_tool_group(cx)` | Fecha o menu aberto da barra de ferramentas agrupada. |
| `overlay_grouped_toolbar_layout()` | Layout somente leitura da barra de ferramentas agrupada e do seu menu aberto. |
| `overlay_style_editor_layout()` | Layout somente leitura do painel de estilo do Overlay selecionado quando visível. |
| `overlay_style_editor_control_rect(action)` | Retângulo de um controle do painel de estilo. |
| `apply_overlay_style_editor_action(action, cx)` | Aplica uma ação do painel de estilo por `set_overlay_style`. |
| `apply_overlay_toolbar_action(action, cx)` | Aplica uma ação da barra de ferramentas (Selecionar, Ferramenta, Excluir, alternar Bloqueio, alternar Tema) pelas APIs públicas de Overlay. |

## Histórico e transações

| Método | Comportamento |
|---|---|
| `history_depth()` | Retorna `(undo_depth, redo_depth)`. |
| `can_undo()` / `can_redo()` | Se uma entrada de desfazer ou refazer está disponível. |
| `undo(cx)` / `redo(cx)` | Restaura o instantâneo anterior/seguinte de Overlays e seleção; retorna `false` e não faz nada enquanto um diálogo de parâmetros, uma edição de texto modal do host, uma sessão de ponteiro ativa, uma transação de gesto ou um arraste de separador está em andamento. |
| `clear_edit_history(cx)` | Descarta ambas as pilhas; retorna `false` quando não há histórico. |
| `begin_edit_transaction()` | Abre uma transação de edição de vários passos do host; retorna `false` se já houver uma ativa ou o histórico estiver desativado. |
| `commit_edit_transaction(cx)` | Confirma todas as edições desde o início da transação como uma única entrada de desfazer. |
| `cancel_edit_transaction(cx)` | Restaura o instantâneo anterior à transação sem registrar histórico. |

`ChartConfig::history_capacity` tem padrão `DEFAULT_HISTORY_CAPACITY` (100); `0` desativa o registro de histórico. Arrastes de ponteiro, desenho e gestos de marquee usam o mesmo mecanismo de transação; mudanças de seleção e histórico emitem `SelectionChanged`/`OverlaysChanged`/`HistoryChanged` na ordem documentada.

## Instantâneos do workspace

A persistência do workspace é fornecida por funções livres reexportadas na raiz do crate (`klinegp::workspace_store`), não por métodos na visualização:

| Função | Comportamento |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | Captura Overlays (formato aninhado v2), indicadores, layout de painéis e eixos Y, `chart_style`, `display`, `time_zone` e `theme_overrides`. Exclui dados, viewport, seleção, ferramenta ativa, interação de marcadores, locale, atalhos e estrutura da janela. Uma zona fixa é salva como `WorkspaceTimeZone::Fixed`; um resolvedor com identificador IANA como `WorkspaceTimeZone::Iana`; qualquer outro resolvedor personalizado retorna `WorkspaceError::UnsupportedTimeZone`. |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | Ida e volta JSON estrita com `WorkspaceError`; `WORKSPACE_FORMAT_VERSION = 2`. Um documento v2 grava `time_zone` como `{"kind":"fixed","offset_minutes":480}` ou `{"kind":"iana","identifier":"Asia/Shanghai"}` e omite `timezone_minutes` de `display`; documentos v1 (`display.timezone_minutes`) continuam sendo lidos, são mapeados para uma zona fixa preservando `show_timezone_suffix` e são regravados como v2. Ler uma zona IANA v2 exige a feature `iana-timezone`. |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | Restauração atômica retornando `RestoreReport`; aplica o fuso horário e as opções de exibição capturados somente depois que todas as verificações passam. `RestoreStrategy::Strict` rejeita toda inconsistência, `SkipUnknown` só ignora indicadores personalizados não registrados e os informa em `skipped_indicators`. Falhas como `UnsupportedTimeZone` (resolvedor personalizado, feature desativada, identificador IANA vazio ou desconhecido) ou `InvalidDisplay { field, reason }` (`timezone_minutes` na v1, `time_zone.offset_minutes` na v2) deixam a visualização inalterada. |

Uma restauração bem-sucedida limpa seleção, ferramenta ativa, diálogo de parâmetros, entrada de estilo, hover/fixar de marcador, cursor em cruz, transitórios de interação e histórico de edição; cancela uma edição de texto pendente com `OverlayTextEditClosed { committed: false }` e mantém dados de série, viewport, auto-follow, tema base, locale, hotkeys e marcadores do host.

## Marcadores de eventos

| Método | Comportamento |
|---|---|
| `markers()` | Marcadores de eventos atuais na ordem do host. |
| `replace_markers(markers, cx)` | Valida e substitui transacionalmente a lista completa de marcadores; uma lista idêntica não faz nada, e falhas deixam a lista antiga e o estado de interação intactos. |
| `clear_markers(cx)` | Limpa os marcadores e o estado de hover e de detalhe fixado. |
| `marker_layout_stats()` | `MarkerLayoutStats` por quadro da última construção de cena bem-sucedida (padrão antes de qualquer cena). Veja [Marcadores de eventos](markers.md) para a semântica dos campos e invariantes. |
| `hovered_marker()` | ID do marcador exibindo um resumo de hover, se houver. |
| `active_marker()` | ID do marcador cujo cartão de detalhes está fixado, se houver. |
| `dismiss_marker_detail(cx)` | Fecha apenas o cartão de detalhes fixado, mantendo a lista de marcadores. |

Os marcadores são apenas dados de exibição e ficam separados dos Overlays e dos instantâneos do workspace. Desde a 0.8.0 `ChartMarker.pane` tem como alvo qualquer painel no layout efetivo (padrão `PaneId(0)`), as formas são `Bubble`/`Dot`/`Flag`, as cores usam `OverlayColor`, e as ações de teclado `PreviousMarker`/`NextMarker` (padrão `[`/`]`) navegam por marcadores posicionados com detalhe em todos os painéis; cartões fixados e navegação por teclado existem apenas no GPUI. A persistência fica no lado do host por meio de `klinegp::marker_store`. Veja [Marcadores de eventos](markers.md) para a semântica e os limites.

## Vinculação de visualizações (GPUI)

| Método | Comportamento |
|---|---|
| `link_group()` | Retorna o `Option<&ChartLinkGroup>` atual, ou `None` quando a visualização não está em um grupo. |
| `set_link_group(group, cx) -> bool` | Entra, troca ou sai de um grupo: `Some(group)` desregistra do grupo antigo (se houver), registra a entidade fraca da visualização no novo grupo e armazena a janela de tempo atual como sua linha de base; `None` sai do grupo atual. Retorna `false` quando a visualização já está nesse mesmo grupo compartilhado ou já está fora quando `None` é passado. Entrar/trocar/sair não sincroniza viewport ou cursor em cruz imediatamente, não notifica e não altera `ChartState`, o cache de cena nem eventos. |

`ChartLinkGroup::new()` cria um grupo vazio; clones compartilham uma tabela de membresia (somente a thread principal pode usá-la). `member_count()` informa membros vivos e poda visualizações liberadas. Os membros são mantidos como referências fracas de entidade, então um grupo nunca estende o tempo de vida de uma visualização; uma visualização liberada é descartada do grupo de forma preguiçosa. O grupo é criado e mantido pelo host (sem registro global), não é serializado, não entra em `workspace_store` e nunca faz parte de uma carga de `ChartEvent`. Veja [Interação e atalhos](interaction.md) para o contrato de sincronização.

## Tema, idioma e exibição

| Método | Comportamento |
|---|---|
| `theme()` | Tema efetivo atual (tema base mais sobrescritas). |
| `base_theme()` | Tema base sem sobrescritas. |
| `theme_overrides()` | Camada atual de sobrescritas parciais. |
| `set_theme(theme, cx)` | Substitui o tema base; sobrescritas existentes são mantidas e aplicadas por cima. |
| `toggle_theme(cx)` | Alterna escuro/claro (escuro passa a claro, qualquer outro tema base passa a escuro). |
| `is_light_theme()` | Se o tema base é a predefinição clara (sobrescritas não afetam isso). |
| `set_theme_overrides(overrides, cx)` | Substitui as sobrescritas parciais de tokens; retorna `false` para um valor igual. |
| `clear_theme_overrides(cx)` | Limpa todas as sobrescritas e restaura o tema base. |
| `locale()` | Idioma atual da interface. |
| `set_locale(locale, cx)` | Troca o idioma da interface, retraduz um diálogo de parâmetros aberto e limpa os caches de texto/cena. |
| `display_options()` | Opções globais de exibição: precisão de preço, precisão de volume, agrupamento de milhares, dobra de zeros finais e sufixo do tooltip. As substituições por símbolo são expostas por `symbol_meta()`. |
| `set_display_options(options, cx)` | Substitui as opções de exibição; retorna `false` para um valor igual. Desde a 0.9.0 os fusos horários não fazem parte das opções de exibição; use `set_time_zone`. |
| `time_zone()` | `ChartTimeZone` no nível do gráfico (padrão `Fixed(TimeZoneOffset::UTC)`). |
| `set_time_zone(zone, cx)` | Substitui o fuso horário no nível do gráfico; retorna `false` se igual (deslocamentos fixos comparados por valor, resolvedores por `Arc::ptr_eq`). Uma mudança real invalida o cache de cena, incrementa `ui_revision` e notifica; não reconstrói a entidade nem altera dados, indicadores, Overlays, seleção, viewport ou formatação numérica. |
| `symbol_meta()` | Metadados atuais de exibição por símbolo, ou `None`. |
| `set_symbol_meta(meta, cx)` | Substitui ou limpa os metadados por símbolo. Os dois campos de precisão são limitados a `0..=MAX_PRICE_PRECISION`; um valor normalizado igual retorna `false` sem invalidar o cache de cena, incrementar `ui_revision` ou notificar. Uma alteração invalida o cache, incrementa `ui_revision`, notifica e retorna `true` sem alterar a série, os indicadores, o viewport ou os overlays. |
| `chart_style()` | Estilo atual do gráfico principal. |
| `set_chart_style(style, cx)` | Troca o estilo do gráfico principal (velas, OHLC, área, ...); retorna `false` para um valor igual. |
| `tick_formatters()` | Formatadores atuais de ticks dos eixos de preço e tempo. |
| `set_tick_formatters(formatters, cx)` | Substitui os formatadores de ticks dos eixos; eixos não definidos mantêm os rótulos integrados. |
| `tooltip_formatter()` | Formatador atual do tooltip de OHLC. |
| `set_tooltip_formatter(formatter, cx)` | Substitui o formatador do tooltip de OHLC; não definido mantém as sete linhas integradas. |
| `hotkeys()` | Vinculações atuais de teclas de atalho. |
| `set_hotkeys(hotkeys)` | Substitui as vinculações de teclas de atalho; retorna `false` para vinculações iguais. |

`set_data` e um `switch_symbol` bem-sucedido limpam `symbol_meta`; `switch_period` preserva os metadados, e uma troca de símbolo recusada por falta de loader os mantém inalterados. A cena usa `DisplayOptions::with_symbol_meta` para mesclar a precisão do símbolo às opções globais. `SymbolMeta::display_name` alimenta apenas `accessibility_summary()`; rótulos de eixo e tooltips continuam usando a formatação numérica.

## Assinaturas de eventos

| Método | Comportamento |
|---|---|
| `event_listener()` | Listener de eventos do host atual. |
| `set_event_listener(listener)` | Define, substitui ou limpa o listener; um listener recém-instalado parte do estado atual como referência. |
| `subscribe_chart_events(handler)` | Adiciona um callback e retorna um ID de assinatura; os callbacks executam de forma síncrona e não devem modificar a visualização. |
| `unsubscribe_chart_events(id)` | Remove uma assinatura; retorna `false` para um ID desconhecido. |
| `clear_chart_event_subscriptions()` | Remove todos os callbacks e retorna quantos foram removidos. |
| `chart_event_subscription_count()` | Número de callbacks registrados atualmente na visualização. |

## Entrada e exportação

| Método | Comportamento |
|---|---|
| `handle_input_event(event, cx)` | Passa um `InputEvent` do núcleo pela máquina de estados de interação multi-painel; retorna se o evento foi consumido. |
| `export_svg(options)` | Exporta a última cena construída como string SVG independente; retorna `NotRendered` se nenhuma cena foi pintada ainda. |

## Limites

- Esta página cobre apenas `KLineChartView`. Tipos e métodos do crate `klinegp-core` (dados, indicadores, Overlays, layout, cena) estão documentados em [docs.rs/klinegp-core](https://docs.rs/klinegp-core) e nos guias vinculados abaixo.
- Auxiliares `*_for_tests` apenas de teste são compilados atrás de um recurso de teste e são omitidos intencionalmente aqui.
- As assinaturas não são expandidas inline; quando um tipo de parâmetro estiver pouco claro, verifique o docs.rs para a assinatura exata na versão atual.
- A configuração é normalmente feita na construção via `ChartConfig`; setters de tempo de execução (`set_theme_overrides`, `set_locale`, `set_display_options`, `set_chart_style`, `set_hotkeys`, ...) retornam `false` quando o valor não muda de fato.
- `push_tick`, `push_bar` e `set_hotkeys` não solicitam um redesenho por conta própria; o host agenda o próximo quadro para ticks em tempo real ou barras completas e configura a correspondência de teclas para os atalhos.
- `link_group()` / `set_link_group()` existem apenas no `KLineChartView` do GPUI; a TUI não tem vinculação. As funções de `marker_store` são funções livres, não métodos de visualização.
- A persistência de workspace é exclusiva do GPUI. A TUI expõe a API de host simétrica `time_zone()` / `set_time_zone(zone) -> bool` (o próximo quadro renderizado reconstrói sua cena com a nova zona), mas não possui armazenamento de workspace nem seletor interativo de fuso horário; nenhum dos dois renderizadores adiciona um seletor de fuso horário.

## Relacionado

- [Integração de dados](data-integration.md) — comportamento de carregador, ticks e troca por trás dos métodos de dados.
- [Indicadores](indicators.md) — catálogo integrado, legendas e diálogos de parâmetros.
- [Desenho e Overlays](overlays.md) — ferramentas Overlay, estilo e persistência de `overlay_store`.
- [Capacidades](capabilities.md) — a superfície completa de recursos e os limites conhecidos.
- [Interação e atalhos](interaction.md) — regras de sincronização do `ChartLinkGroup` e as vinculações padrão `[`/`]` de marcadores.
- [Marcadores de eventos](markers.md) — painéis de marcadores, formas, estatísticas e `marker_store`.
