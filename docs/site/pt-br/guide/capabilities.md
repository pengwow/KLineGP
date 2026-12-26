---
title: Capacidades
description: Carregamento de dados, estilos de gráfico, indicadores, Overlays, eixos, eventos, persistência e os limites conhecidos do KLineGP 0.1.0.
---

# Capacidades

Esta página descreve a superfície pública do KLineGP `0.1.0`, além da camada somente leitura de marcadores de eventos que está na branch `main` para a próxima versão 0.2.0 (ainda não publicada no crates.io). Para instalação e uma primeira janela, comece por [Primeiros passos](getting-started.md); para detalhes de integração, consulte [Incorporação](embedding.md).

## Dados e carregamento

- **`Series`** armazena barras fechadas, uma barra em formação, uma coluna lateral opcional de volume financeiro e resumos de escala automática.
- **`Period`** oferece nove períodos fixos — `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` e `1M` — com todos os horários em milissegundos UTC.
- **`DataLoader`** realiza o carregamento assíncrono do histórico com tickets de requisição e gerações para rejeitar respostas obsoletas. Conforme a visualização se aproxima da borda esquerda, solicita automaticamente uma página mais antiga, expõe os estados de carregamento, falha e nova tentativa e permite trocar o símbolo e o período.
- **`push_tick`** mescla ticks enviados pelo host à barra em formação ou os transforma em uma nova barra. A fonte upstream é responsável por alinhar os ticks aos intervalos de período.
- O host fornece todos os dados de mercado; a biblioteca não inclui feed de dados de mercado. Consulte a seção Limites conhecidos abaixo.

## Gráficos, indicadores e desenho

- Seis estilos de gráfico principal: `CandleSolid`, `CandleStroke`, `CandleUpStroke`, `CandleDownStroke`, `Ohlc` e `Area`; `KLineChartView::set_chart_style` alterna entre eles em tempo de execução.
- `ChartConfig::default()` usa o layout de análise de quatro painéis (gráfico principal, volume, MACD, RSI); `ChartConfig::single_pane()` muda para um único painel. Os painéis permitem arrastar divisórias, alternar as saídas de indicadores pela legenda e usar diálogos de parâmetros de indicadores.
- `ChartConfig::show_last_price_line` (desligado por padrão) desenha uma linha horizontal tracejada no último fechamento, com uma etiqueta de preço correspondente no eixo direito. Ela acompanha as atualizações de `push_tick` e `set_data`, é ocultada quando o preço sai do intervalo visível e é um primitivo de exibição, não um Overlay editável.
- 27 indicadores integrados: `Ma`, `Ema`, `Vol`, `Macd`, `Boll`, `Kdj`, `Rsi`, `Sma`, `Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Sar`, `Ao`, `Roc`, `Pvt`, `Emv` e `Avp`. Os primitivos de saída são linhas, histogramas e círculos.
- 18 Overlays integrados: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation` e `SimpleTag`.
- Os Overlays usam âncoras em coordenadas de dados e oferecem criação, teste de acerto, seleção, arraste do objeto inteiro, edição de âncoras, encaixe, bloqueio, visibilidade, alterações de estilo em tempo de execução e uma barra de ferramentas configurável. `ParallelChannel` e `ParallelStraightLine` recebem três âncoras em ordem; as duas primeiras definem a direção e a terceira posiciona a linha paralela. Com `style.fill = true`, o canal é preenchido com uma faixa translúcida recortada na área de plotagem principal. `Brush` mantém de 1 a 1024 âncoras de mão livre como um único objeto; `SimpleAnnotation` e `SimpleTag` são ferramentas de texto de âncora única, com texto de linha única de até 160 caracteres.
- Opcionais e desligados por padrão: o painel de estilo do Overlay selecionado (`ChartConfig::overlay_style_editor`) e a barra de ferramentas agrupada (`ChartConfig::overlay_toolbar_groups`), que reúne as 18 ferramentas de desenho em quatro grupos de menus suspensos. A barra de ferramentas fixa e plana continua sendo o padrão.
- `klinegp::overlay_store` salva e restaura Overlays como JSON versionado: `serialize_overlays` / `deserialize_overlays` aplicam `OVERLAY_FORMAT_VERSION` (1), validam cada Overlay e rejeitam versões desconhecidas e IDs duplicados.

## Eixos, exibição e integração com o host

- Um único painel pode definir vários eixos Y independentes: posicionamento à esquerda ou à direita, inversão, intervalos fixos, vinculação de indicadores por eixo, escala automática independente e conversão de coordenadas por eixo.
- Textos de interface localizados em chinês e inglês (`Locale`), temas claro e escuro, sobrescritas parciais de tokens e redefinição via `ThemeOverrides`, além de opções de precisão de exibição, agrupamento de milhares e deslocamento de fuso horário.
- É possível injetar `AxisTickFormatters` para os ticks dos eixos de preço e de tempo e um `TooltipFormatter` para o conteúdo do tooltip de OHLC, além de opções em tempo de execução de tamanho dos eixos e espaçamento entre painéis em `AxisLayoutOptions`.
- **Marcadores de eventos (não lançados, alvo 0.2.0):** uma camada opcional somente leitura desenha dados `ChartMarker` de propriedade do host no painel de preços principal. `MarkerAnchor::Bar` ancora um balão de texto à máxima/mínima de uma barra no lado `MarkerSide::Above` ou `MarkerSide::Below`; `MarkerAnchor::Point` ancora o balão a um ponto exato de tempo/preço. Os balões do mesmo lado são posicionados de forma determinística na ordem do host e ignorados no quadro quando não há mais espaço.
- O host envia a lista completa com `KLineChartView::replace_markers` (validação transacional via `ChartMarker::validate` / `validate_markers`; uma lista idêntica não tem efeito), retira-a com `clear_markers` e a lê de volta na ordem do host com `markers()`. Passar o mouse sobre um marcador com `MarkerDetail` mostra um cartão de resumo; o clique com o botão esquerdo fixa o cartão completo de detalhes, e um clique fora ou a tecla Escape o dispensam. Enquanto um cartão de marcador estiver visível, o tooltip de OHLC é suprimido e o `TooltipFormatter` original volta quando o cartão é fechado. Os marcadores são dados puramente de exibição, separados de `Overlay`, da barra de ferramentas de desenho e de `overlay_store`, sem semântica de compra/venda, ordem ou estratégia. Os novos tipos e auxiliares são exportados de `klinegp::core` e reexportados na raiz da fachada `klinegp`.
- `ChartEvent` e `ChartEventListener` cobrem sete tipos de mudança de estado: intervalo visível (`VisibleRangeChanged`), cursor em cruz (`CrosshairChanged`), lista de Overlays (`OverlaysChanged`), seleção atual (`SelectionChanged`), ferramenta de desenho ativa (`OverlayToolChanged`), lista de marcadores (`MarkersChanged`) e interação com marcadores (`MarkerInteractionChanged`). Os cinco eventos originais mantêm sua ordem relativa; os dois eventos de marcadores são acrescentados nessa ordem depois de `OverlayToolChanged`, e o estado de referência de um novo listener é o estado atual (o histórico não é reproduzido).
- `HotkeyKey`, `HotkeyAction`, `HotkeyBinding` e `HotkeyBindings` permitem substituir teclas dentro de um gráfico em foco, desativar teclas integradas e executar ações predefinidas do gráfico. `ChartConfig.hotkeys` fornece os padrões; `hotkeys()` e `set_hotkeys()` substituem as vinculações em tempo de execução.
- `KLineChartView::export_svg` exporta uma cena resolvida como string SVG, sem depender de uma captura de tela da janela.
- Acessibilidade básica: navegação de foco com Tab, operação por teclado e o texto de `accessibility_summary()`.

## Grandes volumes de dados e desempenho

- Quatro níveis de LOD, resumos em blocos de 64 barras da Series, sincronização incremental de indicadores e agregação exata de colunas permitem interação e renderização de visão completa de 100k a 1M de barras.
- A metodologia de medição, as cargas de trabalho e os limites estão em [Desempenho](performance.md); esta página não repete as tabelas de benchmark.

## Indicadores personalizados em Rust em tempo de compilação

Implemente e compile um indicador personalizado no próprio crate Rust do host. `IndicatorDefinition` fornece um ID estável, nome de exibição, metadados de parâmetros e a fábrica `build` parametrizada; `Indicator` / `IndicatorState` fornecem metadados de saída, período de aquecimento, `step` incremental e um `snapshot` de tamanho constante. `Indicator::recompute_all` tem uma implementação padrão que reproduz a mesma máquina de estados a partir de um estado vazio; sobrescreva-a apenas quando precisar de uma referência matemática independente.

`IndicatorDefinition` / `IndicatorRegistry` registram definições por `KLineChartView`. Depois de `register_indicator`, crie instâncias com `create_registered_indicator` ou `create_registered_indicator_on_axis`; elas reutilizam a alternância de saídas na legenda, os diálogos de parâmetros e a vinculação ao eixo Y.

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal` descrevem parâmetros numéricos: um rótulo `&'static str` de tempo de compilação, valor padrão, intervalo inclusivo e restrição a inteiros. O registro primeiro constrói com os padrões e valida os metadados de saída; depois, a criação ou atualização valida os parâmetros reais. `set_registered_indicator_params` é a entrada de atualização sem diálogo: em caso de sucesso, preserva o painel, a vinculação ao eixo e a visibilidade atual das saídas; em caso de falha, deixa a instância antiga intacta. O registro afeta apenas a `KLineChartView` atual. O exemplo completo está em [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

Limites da primeira versão: apenas parâmetros numéricos, a semântica existente de desenho e cores Line/Histogram/Circle de `OutputSpec` e apenas a série atual do gráfico (sem suporte entre símbolos ou entre períodos). Não há suporte a scripts, DSL, Python, bibliotecas dinâmicas, hot reload, novos primitivos arbitrários nem protocolos de persistência ou de serialização de terceiros.

## Limites conhecidos

- **Fusos horários:** apenas deslocamentos UTC fixos são suportados — não há suporte a fusos IANA nem ao horário de verão.
- **Dados:** não há fonte real de dados de mercado nem ciclo de vida de assinatura em tempo real; os hosts devem integrá-los e chamar por conta própria as APIs do loader e de envio de ticks.
- **Extensibilidade:** indicadores personalizados existem apenas em tempo de compilação. Não há suporte a script/DSL/Python, bibliotecas dinâmicas, hot reload, gráficos personalizados, múltiplos símbolos ou períodos, nem protocolos de serialização de terceiros. Não há registro de Overlay/gráfico personalizados. Os atalhos mapeiam apenas ações predefinidas — não há registro de callbacks arbitrários nem atalhos globais. A barra de ferramentas agrupada opcional não adiciona agrupamento personalizado, reordenação nem busca.
- **Exportação:** a biblioteca exporta apenas uma string SVG no nível da cena via `export_svg`. Não há exportação de bitmap PNG/JPEG/BMP, cópia para a área de transferência nem controle do fator de escala do dispositivo. O botão PNG da prévia Web captura o canvas do host; isso é um comportamento do host da prévia, não uma API da biblioteca.
- **Eventos:** `ChartEventListener` cobre sete tipos de eventos de estado (os cinco originais mais `MarkersChanged` e `MarkerInteractionChanged`). Não há domínios de eventos mais granulares de interação, tema ou indicadores, nem filas com prioridade, filtradas por condição ou assíncronas. Os listeners transmitem de forma síncrona na ordem de registro.
- **Marcadores de eventos (não lançados, alvo 0.2.0):** a primeira versão é somente leitura e desenha apenas no painel de preços principal. Não há suporte a criação, edição, arraste ou exclusão de marcadores; ícones ou imagens; formas personalizadas; RGB arbitrário; texto rico; marcadores em painéis de indicadores; navegação por teclado por marcador, foco com Tab ou semântica de acessibilidade; animações; abertura ou seleção programática; nem persistência em `overlay_store`. Os balões desviam apenas de outros balões (podem sobrepor candles, linhas de indicadores, eixos ou a legenda); marcadores em alta densidade podem ser ignorados na borda da área de plotagem. O texto do cartão usa larguras estimadas, com quebra e truncamento, sem rolagem. Após alterações na `Series`, os hosts devem reenviar os marcadores segundo a semântica de tempo; âncoras obsoletas são ignoradas no quadro e estados obsoletos de passar o mouse ou de atividade são limpos sem alterar a lista do host.
- **Limites de edição de Overlays:** o painel de estilo oferece cores do tema, linhas sólidas ou tracejadas, espessuras predefinidas, preenchimento, rótulos de porcentagem e redefinição; não oferece RGB/opacidade arbitrários, espessura de linha arbitrária, seleção múltipla, cópia de estilo nem pilha de desfazer. As ferramentas de texto usam texto simples de linha única, com tamanho fixo de 12px (até 160 caracteres), sem editor no canvas, composição por IME, controles de fonte ou tamanho, texto rico ou rotação. `Brush` mantém no máximo 1024 âncoras e não tem alças por ponto, pressão, borracha nem pilha de desfazer.
