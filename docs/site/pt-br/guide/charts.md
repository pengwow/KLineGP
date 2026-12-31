---
title: Gráficos e painéis
description: Estilos de gráfico, layout de vários painéis, linha de último preço, tooltips do cursor em cruz e limites de renderização LOD.
---

# Gráficos e painéis

Esta página descreve o que o painel de preços principal desenha e como o gráfico é decomposto em painéis: as seis formas de `ChartStyle`, a configuração de `ChartLayout` e `Pane`, a linha de último preço opcional, o cursor em cruz e seu tooltip OHLC, além dos limites de nível de detalhe que mantêm séries grandes responsivas. Dados, indicadores e escalas de eixos têm seus próprios guias; consulte os links relacionados ao final.

## Estilos de gráfico

`ChartStyle` seleciona como a série principal é desenhada. Afeta apenas a série principal de candles: saídas de indicadores, eixos, o painel de volume e os dados subjacentes permanecem inalterados. `ChartStyle::CandleSolid` é o padrão e corresponde à renderização histórica.

| Estilo | Desenho |
|---|---|
| `ChartStyle::CandleSolid` | Candles sólidos com pavios de altura total; o padrão. |
| `ChartStyle::CandleStroke` | Todos os candles são contornos vazados, com os pavios superior e inferior desenhados separadamente ao redor do corpo. |
| `ChartStyle::CandleUpStroke` | Candles em alta (`close > open`) são vazados, o restante é sólido. |
| `ChartStyle::CandleDownStroke` | Candles em queda (`close < open`) são vazados, o restante é sólido. |
| `ChartStyle::Ohlc` | Barra vertical de máxima-mínima com marcação de abertura à esquerda e de fechamento à direita, sem preenchimento do corpo. |
| `ChartStyle::Area` | Linha de fechamento com preenchimento translúcido até a parte inferior da área de plotagem; pontos isolados desenham um pequeno ponto. |

- As cores vêm do tema: `close >= open` usa `Theme::up` (barras estáveis são tratadas como alta); caso contrário, `Theme::down`; `Area` usa `Theme::series_palette[0]` em sua linha. Não há configurações separadas de borda, pavio, barra estável ou gradiente.
- `ChartStyle::ALL` lista os seis estilos em ordem fixa: sólido, totalmente vazado, alta vazada, queda vazada, OHLC, área.
- `ChartStyle::as_str()` retorna o nome snake_case estável (`candle_solid`, `candle_stroke`, `candle_up_stroke`, `candle_down_stroke`, `ohlc`, `area`), idêntico à forma serializada, para exibição ou persistência no host.
- Em tempo de execução, `chart_style()` lê o estilo atual e `set_chart_style(style, cx) -> bool` o alterna. Uma mudança real apenas invalida o cache da cena e solicita uma repintura; não toca nos dados nem no viewport. `ChartConfig.chart_style` define o estilo inicial.

## Painéis e layout

`ChartLayout { panes, x_axis_height, y_axis_width, gap }` descreve os painéis empilhados de cima para baixo, mais o eixo temporal compartilhado inferior, a largura do eixo de preços externo e o espaço entre painéis. A resolução do layout é uma função pura; nunca entra em pânico e limita espaço degenerado a zero.

| Constante | Padrão | Significado |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | Altura do eixo temporal compartilhado inferior, px lógicos. |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | Largura de cada eixo de preços externo, px lógicos. |
| `DEFAULT_PANE_GAP` | 0.0 | Espaço entre painéis adjacentes, px lógicos. |
| `MIN_PANE_HEIGHT` | 60.0 | Altura mínima de cada painel, px lógicos. |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | Metade da altura da banda de acerto do separador, px lógicos. |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }` guarda o ID do painel, seu tipo semântico, seu peso de altura antes da normalização, seus eixos de preços e os IDs de instâncias de indicador que exibe (na ordem da legenda).
- `PaneKind` tem três variantes: `Main` (candles e indicadores do gráfico principal), `Volume` (subpainel de volume) e `Indicator(IndicatorId)` (subpainel de indicador vinculado a essa instância). `PaneId` é um identificador opaco baseado em zero. Layouts iniciais atribuem em ordem; um painel criado em tempo de execução assume o ID máximo atual mais um (verificado para overflow), e excluir um painel nunca renumera os restantes.
- `ChartLayout::analysis_default()` constrói o layout de análise de quatro painéis com proporções `[0.52, 0.16, 0.16, 0.16]`: `PaneId(0)` é `Main` vinculado a MA20/MA60, `PaneId(1)` é `Volume` vinculado a VOL, `PaneId(2)` é o painel MACD e `PaneId(3)` é o painel RSI. Cada painel usa um único eixo `YAxis::right_linear()`.
- `ChartLayout::single_main()` constrói um único painel `Main` com proporção 1.0 e sem indicadores; `ChartConfig::single_pane()` o usa junto com uma lista de indicadores vazia.
- Arrastar um separador: um pressionamento dentro de `DIVIDER_HIT_TOLERANCE` (4.0 px lógicos) do limite entre dois painéis inicia um arraste que ajusta apenas as proporções de altura desses dois painéis adjacentes. Cada painel mantém pelo menos `MIN_PANE_HEIGHT` (60 px lógicos); um par cuja altura combinada é muito pequena é dividido igualmente.
- A visualização expõe `layout()`, `solved_layout()` (o layout resolvido a partir do quadro mais recente, `None` antes da primeira pintura) e `resizing_divider()` (o índice do separador sendo arrastado).
- Painéis em tempo de execução: `create_indicator_pane(key, PaneInsert, cx)` e `create_registered_indicator_pane(key, PaneInsert, cx)` adicionam atomicamente um painel de indicador e sua instância. `PaneInsert::After(PaneId)` insere após um painel existente e falha sem alterações quando o alvo é desconhecido; `PaneInsert::End` anexa ao fim do layout completo. Um novo painel usa por padrão proporção de altura 0.16 e um único eixo linear à direita; as proporções existentes não são alteradas, e qualquer falha de validação não deixa painel vazio nem mudança no conjunto de indicadores, layout ou cache.
- Os IDs de painel são estáveis: layouts iniciais atribuem em ordem; um painel criado em tempo de execução assume o ID máximo atual mais um (verificado para overflow), e excluir um painel nunca renumera os restantes. `remove_pane(pane, cx)` remove um painel não principal junto com seus indicadores (o painel principal é rejeitado); `remove_indicator` continua removendo um painel não principal quando seu último indicador desaparece. Excluir o painel maximizado, incluindo por essa remoção automática, restaura primeiro o layout completo.
- `set_pane_height_ratio(pane, ratio, cx)` altera apenas o peso configurado (finito e `> 0`); não resolve a geometria nem reinicia a interação. `set_pane_maximized(pane, cx)` / `maximized_pane()` maximizam um painel ou restauram o layout completo com `None`: apenas um layout temporário de painel único é resolvido, enquanto `layout()` mantém a configuração completa. Painéis ocultos retornam `None` em `visible_range`, conversão em pixels, `y_axis_layouts`, `axis_scales` e `price_scale`, e `x_axis` acompanha a base do painel maximizado.
- Quando o painel principal fica oculto ao maximizar outro painel, Overlays do painel principal, marcadores de eventos do painel principal, cartões de detalhe de marcadores e a linha/balão de último preço não são desenhados nem testados para hit (`overlay_hit_at` e `overlay_handle_rects` retornam vazio, e uma ferramenta Overlay ativa não pode iniciar sobre um painel de indicador); marcadores cujo `pane` é o painel maximizado são dispostos e testados para hit no plot desse painel, e restaurar o painel principal ou cancelar a maximização reconstrói essas camadas.
- `PanesChanged` é emitido quando o layout configurado muda de fato: quantidade ou ordem de painéis, `id`, `kind` ou `height_ratio` de qualquer painel, ou painel maximizado; a carga útil carrega o layout configurado completo mesmo em modo maximizado e informa `maximized` separadamente, enquanto mudanças apenas em `y_axes` ou `indicators` são ignoradas. `set_pane_height_ratio` o emite em caso de sucesso, assim como a criação/remoção de painéis, `set_pane_maximized`, `remove_indicator` quando remove um painel, e o final de um arraste de divisória quando uma proporção mudou.
- Um arraste de divisória não emite nenhum `PanesChanged` durante o arraste; ao soltar, sair do mouse que termina o arraste ou perder o foco, emite primeiro `PanesChanged` somente se uma proporção mudou de fato e depois exatamente um `PaneDividerDragged` (`divider_index` corresponde a `resizing_divider()` e esquerda/direita são os ids dos painéis adjacentes no início do arraste). Soltar sem movimento emite somente `PaneDividerDragged`; um término ou cancelamento programático não emite nenhum `PaneDividerDragged` (uma mudança de proporção durante o arraste ainda pode aparecer em um `PanesChanged` posterior ou imediato).

`ChartConfig.responsive_price_axis` (padrão `false`) alterna o eixo de preços para um estilo compacto quando a largura do viewport é inferior a 1280 px lógicos, incluindo largura de eixo de 56 px e textos de tick e balão menores; o `layout.y_axis_width` configurado permanece a base para tela larga. Consulte [Configuração e layout](api-config.md) para os limites e tamanhos exatos.

## Linha de último preço

`ChartConfig.show_last_price_line` tem padrão `false`. Quando ativada, o painel principal desenha uma linha tracejada horizontal no último fechamento e exibe uma etiqueta da mesma cor no eixo de preços à direita.

- A linha segue o fechamento da última barra e é atualizada por `push_tick` e `set_data`; quando o preço sai do intervalo visível, a linha e a etiqueta são ocultadas em vez de fixadas a uma borda.
- É uma primitiva de exibição desenhada sobre a área de plotagem, não um Overlay editável: não está na lista de Overlays e não pode ser selecionada, arrastada, ter estilo alterado nem excluída.
- A borda direita do balão da etiqueta coincide com a borda direita do eixo de preços e sua largura nunca é menor que a largura do eixo. Quando o eixo é muito estreito, o balão se estende para a esquerda dentro da área de plotagem principal; sua largura é estimada a partir do texto reservado antes de dobrar os zeros finais, de modo que não oscila entre ticks dentro do mesmo intervalo de valores.
- Rótulos de tick do eixo de preços que cruzam verticalmente o balão não são desenhados, de modo que o balão nunca mostra valores parciais ou duplicados.

## Cursor em cruz e tooltips

Mover o ponteiro atualiza o cursor em cruz, que se encaixa na barra mais próxima e emite `CrosshairChanged`. Passar o mouse sobre uma barra mostra o tooltip OHLC, sete linhas por padrão.

- `TooltipFormatter` substitui apenas o texto e o número de linhas do tooltip; não altera o cursor em cruz, os balões de eixo, o painel de acerto, os dados nem o viewport.
- Um formatador pode retornar no máximo `MAX_TOOLTIP_LINES = 32` linhas; as linhas extras são truncadas nas 32 primeiras. Retornar uma lista vazia oculta o tooltip. Se qualquer linha mantida estiver em branco ou contiver caracteres de controle (incluindo quebras de linha ou tabulações), todo o resultado retorna às sete linhas integradas.
- Enquanto o cartão de detalhe fixado de um marcador de evento estiver visível, o tooltip OHLC é suprimido; fechar o cartão restaura o comportamento original do `TooltipFormatter`.

## LOD e dados grandes

`LodLevel` escolhe uma estratégia de desenho a partir de `bar_width` (px lógicos por barra). `decide_lod(bar_width)` mapeia o valor para um nível; NaN, valores negativos e 0 mapeiam para `Column`.

| Nível | `bar_width` (px lógicos por barra) | Desenho |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | Quad de corpo mais linha de pavio por barra. |
| `LodLevel::Thin` | `[1.5, 3.0)` | Corpo de um pixel mais linha de pavio. |
| `LodLevel::Line` | `[0.6, 1.5)` | Apenas linha vertical de máxima-mínima. |
| `LodLevel::Column` | `< 0.6` (também NaN, negativo ou 0) | Agregação por coluna de pixels; uma linha vertical por coluna. |

- Fallback de `ChartStyle`: todos os estilos exceto `Area` caem no corpo fino em `Thin`; todos os estilos caem nas linhas verticais de máxima-mínima ou na agregação por coluna em `Line` e `Column`.
- `Area` desenha a linha de fechamento e o preenchimento em `Full` e `Thin`, e usa o mesmo fallback denso em `Line` e `Column`, de modo que alta densidade nunca paga custos de contorno ou preenchimento por barra.
- `Series` mantém resumos de blocos de `64-bar` para barras fechadas (extremos globais e mínimo/máximo/abertura/fechamento por bloco). Junto com a sincronização incremental de indicadores e a agregação exata por coluna, mantêm séries grandes rápidas; consulte [Desempenho](performance.md) para as cargas fixas e portas.

## Exemplo: estilo inicial, troca em tempo de execução e consultas

Defina a forma inicial em `ChartConfig` e depois troque-a em tempo de execução após a visualização existir:

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()` retorna o valor atual, `set_chart_style` retorna `false` quando o estilo não muda, e nenhuma das chamadas altera dados, indicadores, Overlays ou o viewport. A geometria dos painéis pode ser consultada por `layout()` e `solved_layout()`, e os arrastes de separador por `resizing_divider()`.

## Limites

- As cores dos candles são fixadas em `Theme::up` e `Theme::down`, e `Area` em `Theme::series_palette[0]`; não há configurações separadas de borda, pavio, barra estável ou gradiente.
- A linha de último preço é apenas de exibição: não é um Overlay, não pode ser editada e desaparece quando o último preço está fora do intervalo visível do eixo.
- A altura mínima de um painel é 60 px lógicos; quando a altura disponível é muito pequena, os painéis degradam para uma divisão uniforme em vez de entrar em pânico.
- Enquanto um cartão de detalhe de marcador está fixado, o tooltip OHLC é suprimido.

## Relacionado

- [Configuração e layout](api-config.md) — campos de `ChartConfig`, incluindo `chart_style`, `show_last_price_line`, `layout` e `single_pane`.
- [Eixos e formatação](axes-and-formatting.md) — `YAxis`, modos de escala de preços e formatadores de etiquetas.
- [Temas e aparência](theming.md) — os tokens de tema que colorem candles, preenchimento de área e linha de último preço.
- [Desempenho](performance.md) — os níveis LOD, os resumos de blocos `64-bar` e as portas de regressão.
- [Desenho e Overlays](overlays.md) — como a linha de último preço difere dos Overlays editáveis.
- [Referência da API View](api-view.md) — a lista completa de métodos para consultas de layout, estilo e exportação.
