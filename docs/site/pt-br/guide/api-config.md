---
title: Configuração e layout
description: Cada campo de ChartConfig e seu padrão, além do layout de análise padrão, tipos de painel e vinculações de indicadores.
---

# Configuração e layout

`ChartConfig` é a configuração de construção de `KLineChartView`. Ele carrega o estilo inicial do gráfico principal, a substituição do modo de preços para o eixo principal do painel principal, os parâmetros do viewport, o layout de painéis, as vinculações de indicadores, as opções de exibição, o fuso horário do gráfico, a opção de eixo de preços responsivo, as sobrescritas de tema, os formatadores e os atalhos de teclado. Esta página lista cada campo com seu padrão e depois descreve o layout de análise padrão e como a configuração se divide entre o tempo de construção e os setters de tempo de execução.

## Campos de ChartConfig

| Campo | Tipo | Padrão | Propósito |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | Forma de desenho da série principal. |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | Sobrescreve o modo de escala de preços do eixo principal do painel principal; os outros eixos mantêm seu próprio `YAxis.mode`. |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH` (8.0) | Espaçamento inicial de barras em px lógicos por barra. |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO` (0.08) | Preenchimento direito como proporção da largura da área de plotagem. |
| `font_family` | `Option<SharedString>` | `None` | Família de fontes; `None` usa o padrão do GPUI `.SystemUIFont`. |
| `diagnostics` | `bool` | `false` | Imprime diagnósticos de renderização do primeiro quadro e a cada 60 quadros; não altera a semântica de renderização. |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | Layout inicial de painéis, incluindo os IDs de indicador referenciados por cada painel. |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | Vinculações iniciais de indicadores consumidas na construção. |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT` (500) | Número de barras solicitadas por `load_latest` e solicitações de páginas mais antigas. |
| `overlay_toolbar` | `bool` | `false` | Renderiza a barra de ferramentas de Overlays com quebra de linha acima do gráfico quando `true`. |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | Precisão global de preço e volume, agrupamento, zeros finais e sufixo do tooltip; a precisão por símbolo é uma substituição de tempo de execução, não um campo de `ChartConfig`. |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()` (`Fixed(TimeZoneOffset::UTC)`) | Fuso horário no nível do gráfico para rótulos do eixo temporal, bolhas do crosshair, horas e sufixos do tooltip. Configure com `ChartTimeZone::fixed(offset)`, `ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)` ou, com a feature `iana-timezone`, `ChartTimeZone::iana(identifier)`. |
| `theme_toggle` | `bool` | `false` | Acrescenta um botão de tema quando `overlay_toolbar` também é `true`. |
| `overlay_toolbar_groups` | `bool` | `false` | Dobra as 18 ferramentas de desenho em quatro menus agrupados quando a barra de ferramentas é exibida. |
| `overlay_style_editor` | `bool` | `false` | Mostra o painel de estilo do Overlay selecionado (`316 × 166`) no canto superior direito do gráfico (8 amostras, Solid / Dashed / Dotted, larguras predefinidas, entrada de cor hex, preenchimento, rótulos, redefinir, fechar). |
| `show_last_price_line` | `bool` | `false` | Desenha uma linha horizontal tracejada no último fechamento com uma etiqueta de preço correspondente no eixo direito. |
| `responsive_price_axis` | `bool` | `false` | Ativa a troca responsiva do eixo de preços pela largura do viewport da janela. Quando a largura do viewport é inferior a `COMPACT_PRICE_AXIS_BREAKPOINT` (1280 px lógicos), o eixo de preços usa o estilo compacto: `COMPACT_PRICE_AXIS_WIDTH` (56 px lógicos), texto de tick de preço e de balão de 11px, recuo do rótulo de 6px e altura do balão de 18px; caso contrário, `layout.y_axis_width` e o estilo padrão (12px/8px/20px) são mantidos. Apenas os ticks de preço, a etiqueta de último preço e o balão de preço do cursor em cruz mudam; o eixo temporal, o tooltip OHLC, as linhas de grade e as outras primitivas permanecem inalterados. `layout.y_axis_width` continua sendo a base para telas largas, e `axis_layout_options()` retorna o valor configurado em vez da largura compacta. |
| `locale` | `Locale` | `Locale::ZhCn` | Idioma da interface. |
| `tick_formatters` | `AxisTickFormatters` | vazio | Callbacks opcionais de rótulos de ticks dos eixos de preço e temporal. |
| `tooltip_formatter` | `TooltipFormatter` | vazio | Callback opcional de linhas do tooltip OHLC. |
| `theme_overrides` | `ThemeOverrides` | vazio | Sobrescritas parciais de tokens aplicadas sobre o tema base. |
| `hotkeys` | `HotkeyBindings` | default | Teclas de navegação integradas ativas, sem substituições `with_binding` nem atalhos de aplicação `with_custom_binding`. A camada padrão implícita inclui as teclas não modificadas `[` (PreviousMarker) e `]` (NextMarker) de navegação de marcadores; `with_builtin_enabled(false)` as desativa junto com os outros padrões integrados, enquanto um `with_binding` explícito para essas teclas ainda vence. |
| `zoom_enabled` | `bool` | `true` | Permite que gestos e atalhos do usuário apliquem zoom (roda, zoom de teclado e `ZoomIn`/`ZoomOut`); o `zoom_at_*` programático permanece disponível. |
| `scroll_enabled` | `bool` | `true` | Permite que gestos e atalhos do usuário rolem (arraste esquerdo, navegação por teclado e `Scroll*`); o `scroll_*` programático e `set_viewport` permanecem disponíveis. |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY` (100) | Capacidade do histórico de edição de Overlays; `0` desativa o registro do histórico. Veja [Desenho e Overlays](overlays.md). |

`display` continua sendo o fallback global, inclusive para `price_precision` e `volume_precision`. `SymbolMeta` não faz parte de `ChartConfig`; instale-o em tempo de execução com `set_symbol_meta(meta, cx)`. A precisão do símbolo substitui a precisão global correspondente, enquanto campos não definidos do símbolo usam `display` como fallback.

## Construtores

| Construtor | Resultado |
|---|---|
| `ChartConfig::default()` | O layout de análise de quatro painéis com as cinco vinculações padrão de indicadores e todos os outros campos no padrão. |
| `ChartConfig::single_pane()` | Um único painel principal sem indicadores; todos os outros campos são iguais a `ChartConfig::default()`. |

## Layout de análise padrão

`ChartLayout` contém `panes: Vec<Pane>` mais os valores compartilhados `x_axis_height`, `y_axis_width` e `gap`. Seus padrões são `DEFAULT_TIME_AXIS_HEIGHT` (28 px lógicos), `DEFAULT_PRICE_AXIS_WIDTH` (76 px lógicos) e `DEFAULT_PANE_GAP` (0 px lógico); `MIN_PANE_HEIGHT` é 60 px lógicos. `AxisLayoutOptions` usa os mesmos três padrões.

`ChartLayout::analysis_default()` constrói quatro painéis com proporções de altura `[0.52, 0.16, 0.16, 0.16]`:

| Painel | Tipo | Proporção de altura | Indicadores | Eixos Y |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`, `IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()` constrói um painel principal `PaneId(0)` com proporção 1.0 e sem indicadores. `PaneKind` tem três variantes: `Main` para o painel de candles, `Volume` para o painel de volume e `Indicator(IndicatorId)` para um subpainel de indicador carregando seu ID de indicador principal.

Cada `Pane` tem os seguintes campos:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `PaneId` | Identificador de painel baseado em zero. |
| `kind` | `PaneKind` | Tipo semântico do painel. |
| `height_ratio` | `f64` | Peso de altura normalizado ao resolver o layout. |
| `y_axes` | `Vec<YAxis>` | Eixos de preço do painel; o primeiro é o eixo principal. |
| `indicators` | `Vec<IndicatorId>` | IDs de instâncias de indicador referenciados pelo painel, na ordem da legenda. |

`default_analysis_indicators()` retorna as cinco entradas `IndicatorBinding` usadas pelo layout padrão. Cada vinculação é `{ id, pane, key, y_axis_id }`; cada vinculação padrão tem `y_axis_id = None`.

| ID da vinculação | Chave do indicador | Painel | Eixo Y |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## Tempo de construção versus tempo de execução

Alguns campos só entram em vigor na construção ou devem ser alterados por um método dedicado:

- `font_family` não tem setter em tempo de execução; fica fixo durante a vida útil da visualização.
- `bar_width` e o viewport são atualizados por `set_viewport` e pelas APIs de zoom, e não novamente por `ChartConfig`.
- `price_scale_mode` sobrescreve o modo do eixo principal do painel principal; cada outro eixo usa seu próprio `YAxis.mode`. Altere outros eixos individualmente com `update_y_axis`.
- `responsive_price_axis` é uma opção de tempo de construção sem setter em tempo de execução, então escolha-a ao criar a visualização.
- `load_page_size` é consumido na construção pelo controlador de carregamento.
- `layout` pode ser ajustado em tempo de execução com `add_y_axis`, `update_y_axis`, `remove_y_axis` e os métodos de criação/remoção de indicadores.
- `chart_style`, `display`, `time_zone`, `locale`, `tick_formatters`, `tooltip_formatter`, `theme_overrides` e `hotkeys` têm setters em tempo de execução; veja as tabelas de métodos agrupadas na [Referência da API View](api-view.md). `set_time_zone(zone, cx)` invalida a cena e notifica somente quando o fuso realmente muda.
- `zoom_enabled` e `scroll_enabled` podem ser alternados em tempo de execução pelos getters e setters da View (`zoom_enabled()`, `set_zoom_enabled(enabled)`, `scroll_enabled()`, `set_scroll_enabled(enabled)`); uma alteração não repinta e apenas controla gestos e atalhos do usuário, mantendo intactos as APIs programáticas, o cursor em cruz, a seleção e o cache de cena.

## Marcadores e vinculação de visualizações

`ChartConfig` não carrega lista de marcadores nem grupo de vinculação; ambos são estado em tempo de execução de propriedade do host compartilhado entre visualizações:

- Os marcadores são fornecidos com `view.replace_markers(list, cx)` e limpos com `clear_markers(cx)`; `ChartMarker::pane` tem padrão `PaneId(0)`, então hosts de painel único mantêm o comportamento da 0.7 sem campos extras. Listas de marcadores não fazem parte de `workspace_store` nem de `ChartConfig`; use `klinegp::marker_store` se for necessária persistência do host.
- `ChartLinkGroup` é criado pelo host (`ChartLinkGroup::new()`) e compartilhado clonando o handle para cada visualização por `view.set_link_group(Some(group), cx)`; não é um campo de `ChartConfig`, não é serializado e não entra nos instantâneos do workspace. Apenas visualizações GPUI o suportam.
- A navegação de marcadores por teclado usa a configuração `hotkeys` acima: as vinculações padrão `[`/`]` podem ser substituídas com `with_binding`, desativadas com `with_builtin_enabled(false)`, ou alteradas em tempo de execução com `set_hotkeys`.

## Limites

- Os tipos de campo e os padrões seguem o código-fonte; esta página não lista assinaturas de métodos de `KLineChartView`.
- `diagnostics` controla apenas a impressão de diagnósticos e não altera a semântica de renderização.
- `load_page_size` afeta o controlador de carregamento da própria visualização; um host que aplica resultados manualmente decide seu próprio tamanho de página.
- `single_pane()` altera apenas `layout` e `indicators`; todos os outros campos são iguais a `ChartConfig::default()`.
- `theme_overrides` são sobrepostas ao tema passado a `KLineChartView::new` e permanecem em vigor através de `set_theme`.
- Listas de marcadores, estado de interação de marcadores e membresia de grupo de vinculação não são configuração e não são restaurados por `workspace_store`; veja [Marcadores de eventos](markers.md) e [Interação e atalhos](interaction.md).

## Relacionado

- [Referência da API View](api-view.md) — setters em tempo de execução e as tabelas completas de métodos.
- [Tipos de dados principais](api-types.md) — referência em nível de campo para `ChartLayout`, `Pane`, `YAxis` e vinculações de indicadores.
- [Eixos e formatação](axes-and-formatting.md) — modos de eixo, opções de layout e opções de exibição.
- [Temas e aparência](theming.md) — tokens de tema, sobrescritas e estilos do gráfico.
