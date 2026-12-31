---
title: Capacidades
description: Mapa de recursos do KLineGP com dados, gráficos, indicadores, desenho, instantâneos do workspace, eixos, eventos, temas, exportação, desempenho e os limites globais.
---

# Capacidades

Esta página organiza por área o que o KLineGP oferece e aponta o guia que detalha cada área. Também explica o que pertence ao host, o que a biblioteca fornece e quais limites globais valem para toda incorporação.

## Mapa de recursos

| Área | O que você pode fazer | Guias |
| --- | --- | --- |
| Dados e carregamento | Alimentar `Series` com barras fechadas e em formação nos variantes fixos, de segundos/anos e personalizados de `Period`, mesclar atualizações ao vivo com `push_tick` e `Tick`, aplicar barras completas com `push_bar` ou assinar automaticamente atualizações `Tick`/`Bar` ao vivo via `DataLoader::subscribe`, e paginar o histórico de forma assíncrona com `DataLoader`, gerações de requisição e estados de nova tentativa. | [Integração de dados](data-integration.md), [Tipos de dados principais](api-types.md) |
| Gráficos e painéis | Usar o layout de análise com quatro painéis ou um único painel, alternar entre 6 formas de gráfico principal via `ChartStyle`, criar e remover painéis de indicador em tempo de execução, definir proporções de altura de painel e maximizar ou restaurar um painel, exibir a linha do último preço, passar o mouse sobre o tooltip do cursor em cruz, controlar o zoom e a rolagem do usuário com `zoom_enabled` / `scroll_enabled` e manter a responsividade com `LOD` e resumos de blocos de `64-bar`. | [Configuração e layout](api-config.md), [Referência da API View](api-view.md), [Desempenho](performance.md) |
| Terminal TUI | Renderizar a mesma cena do núcleo em um terminal pelo crate público `klinegp-tui` com paletas truecolor, 256 cores, 16 cores ou monocromática, geometria Braille de subcélula e texto com suporte a CJK, ou executar a CLI `klinegp` com dados CSV ou sintéticos. Cursor em cruz, tooltip e valores de legenda por teclado, Overlays e Markers somente leitura fornecidos pelo host selecionados por clique ou teclado, controles de reprodução/velocidade/tema/período/redefinir e atualizações `apply_tick`/`apply_bar` conduzidas pelo host estão em [Terminal TUI](terminal.md); `--play`, `--speed` e `--theme` são flags da CLI, enquanto instantâneos `--once`/`--ansi` permanecem estáveis. A TUI é um renderizador de análise somente leitura: Overlays e Markers pertencem ao host, sem edição, diálogos de parâmetros, cartão de detalhe de marcador fixo ou feed em tempo real. | [Terminal TUI](terminal.md), [Primeiros passos](getting-started.md), [Demo Web](web-demo.md) |
| Indicadores | Escolher entre 27 indicadores integrados ou escrever indicadores personalizados em Rust em tempo de compilação (opcionalmente via um `IndicatorCatalog` compartilhado somente leitura), com saídas Step/Band, sobrescritas de estilo por saída, captura de instantâneos, alternâncias de legenda, diálogo de parâmetros e vinculação a eixo Y. | [Indicadores](indicators.md), [Indicadores personalizados](custom-indicators.md) |
| Desenho e Overlays | Desenhar com 18 ferramentas integradas, editar âncoras com encaixe, selecionar múltiplos com cliques em modificador da plataforma, seleção por marquee com Shift+arrastar e arraste agrupado, bloquear/ocultar/estilizar/excluir em lote, desfazer/refazer com transações (`history_capacity`), copiar/cortar/colar versionado com `PasteOffset::{Auto, None, Data}` e duplicação, edição de texto modal do host (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`; o portão de IME falhou na 0.7.0, então nenhum editor embutido é entregue), dobrar a barra de ferramentas em grupos e salvar como JSON v2 do `overlay_store`. | [Desenho e Overlays](overlays.md), [Referência da API View](api-view.md) |
| Instantâneos do workspace | Capturar e restaurar atomicamente Overlays, indicadores, layout de painéis/eixos Y, estilo de gráfico, opções de exibição e sobrescritas de tema com JSON versionado do `workspace_store`; escolha `RestoreStrategy::Strict` ou `SkipUnknown`, com falhas de validação deixando a visualização intacta. | [Desenho e Overlays](overlays.md), [Referência da API View](api-view.md) |
| Eixos e exibição | Vários eixos Y em Linear, Log ou Percent numa mesma pane, ajuste de `AxisLayoutOptions` e `DisplayOptions`, rótulos com `AxisTickFormatters` e `TooltipFormatter` e números grandes com `format_big_number` (`BigNumberStyle`). | [Eixos e formatação](axes-and-formatting.md) |
| Eventos e marcadores | Assinar as 16 variantes de `ChartEvent` via `ChartEventListener` (lote de estado, `HistoryChanged`, eventos de gesto/ação, `CustomHotkey` e os dois eventos modais de edição de texto do host) e exibir bolhas `ChartMarker` somente leitura do host com resumos ao passar o mouse e cartões de detalhe fixados. | [Eventos](events.md), [Marcadores de eventos](markers.md) |
| Temas e idioma | Alternar entre os predefinidos escuro e claro de `Theme`, sobrescrever tokens individuais com `ThemeOverrides`, escolher uma `Locale` e combinar `ChartStyle` com uma família de fontes. | [Temas e aparência](theming.md) |
| Exportação e acessibilidade | Exportar a cena resolvida com `export_svg`, ler `accessibility_summary` e operar o gráfico pelo teclado com atalhos. | [Referência da API View](api-view.md) |
| Desempenho e escala | Trabalhar de 100k a 1M de barras com quatro níveis de `LOD`, resumos de blocos de `64-bar`, sincronização incremental de indicadores e os portões de regressão P7/P8/P10 com seus orçamentos `P95`. | [Desempenho](performance.md) |

## Responsabilidades do host

- O host é dono da janela, da entidade GPUI, do layout e de todos os dados de mercado. Ele cria a `Entity<KLineChartView>`, mantém-na em seu próprio estado e decide onde o gráfico fica.
- O KLineGP fornece a visualização do gráfico, a construção de cena, o tratamento de entrada e a pintura dentro dos limites recebidos; não abre janelas nem organiza o layout do host.
- Não há feed de dados de mercado nem cliente de rede integrados. O host injeta dados por `Series`, `DataLoader` e `Tick`; chama `push_tick` ou `push_bar` para atualizações ao vivo e pode implementar opcionalmente `DataLoader::subscribe` para que a visualização gerencie automaticamente a sessão de assinatura em tempo real.
- As prévias Web e para desktop deste repositório usam somente dados sintéticos.

## Limites globais

- **Fusos horários:** os rótulos de tempo aceitam apenas deslocamentos UTC fixos, não fusos IANA nem horário de verão; consulte [Eixos e formatação](axes-and-formatting.md).
- **Dados:** não existe fonte real de dados de mercado nem cliente de rede; o host integra o feed e implementa `DataLoader::subscribe` para atualizações em tempo real. A visualização pode então gerenciar automaticamente o ciclo de vida da assinatura; consulte [Integração de dados](data-integration.md).
- **Extensibilidade:** indicadores personalizados existem apenas em tempo de compilação. Não há script/DSL/Python, biblioteca dinâmica, recarga a quente nem gráficos personalizados, e o registro de Overlays/gráficos personalizados não está disponível. `indicator_snapshots()` captura o estado de indicadores, enquanto `workspace_store` trata a restauração em lote do workspace (incluindo indicadores, Overlays e painéis); E/S de arquivos e armazenamento continuam no código do host; consulte [Indicadores personalizados](custom-indicators.md) e [Desenho e Overlays](overlays.md).
- **Exportação:** `export_svg` retorna apenas uma string SVG de nível de cena; não há exportação de bitmap PNG/JPEG/BMP; consulte [Referência da API View](api-view.md).
- **Eventos:** `ChartEvent` tem 16 variantes: dez eventos do lote de estado, três eventos de gesto/ação (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), `CustomHotkey` autônomo e os dois eventos modais de edição de texto do host (`OverlayTextEditRequested`/`OverlayTextEditClosed`); não há prioridade, filtragem ou fila assíncrona, e os listeners transmitem de forma síncrona na ordem de registro; consulte [Eventos](events.md).
- **Marcadores de eventos:** a camada de marcadores é somente leitura e é desenhada apenas no painel de preços principal. Não oferece navegação por teclado por marcador nem foco com Tab, marcadores densos podem ser ignorados na borda do plot e marcadores nunca entram em `overlay_store` nem nos instantâneos do workspace; consulte [Marcadores de eventos](markers.md).
- **Edição de texto:** a 0.7.0 entrega apenas o caminho de writeback modal do host porque o portão de IME não passou; não há editor embutido, composição por IME, várias linhas nem rich text. O texto é limitado a 160 escalares Unicode; consulte [Desenho e Overlays](overlays.md).
- **Plataforma:** as verificações de lançamento e a publicação são executadas em Linux x86_64 (`ubuntu-latest`); a CI executa builds do workspace e testes headless de `klinegp-core` e GPUI em Linux x86_64 e Windows x86_64; a verificação de janelas reais e as linhas de base de orçamento de desempenho continuam limitadas ao macOS arm64.

## Próximos passos

- [Primeiros passos](getting-started.md) — instalar o crate e abrir uma primeira janela.
- [Incorporação](embedding.md) — montar a entidade do gráfico, injetar dados e assinar eventos.
- [Referência da API View](api-view.md) — métodos de execução para cada recurso deste mapa.
- [Desempenho](performance.md) — cargas de trabalho, método de medição e portões de regressão.
