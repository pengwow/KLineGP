---
title: Temas e aparência
description: Tokens de tema, predefinições escura e clara, ThemeOverrides, seleção de locale e a divisão entre cores do tema e estilos do gráfico.
---

# Temas e aparência

A tematização no KLineGP são dados, não estado global: o host injeta um valor `Theme` ao criar a visualização e depois pode substituí-lo, alternar entre as duas predefinições ou sobrepor `ThemeOverrides` parciais. O tema colore eixos, linhas de grade, candles, tooltips e Overlays; ele não tem relação com o tema de nenhum site de documentação.

## Posicionamento

- `Theme` é injetado pelo host e não é um singleton global. Duas visualizações podem usar temas diferentes ao mesmo tempo.
- `Theme::dark()` e `Theme::light()` são as duas predefinições integradas. Ambas usam vermelho para alta/estável e verde para queda.
- O tema contém apenas dados de cor. Ele não controla a forma do gráfico, o layout, os dados nem o locale.

## Tokens de tema

`Theme` contém exatamente doze tokens. Cada cor é um `Color { r, g, b, a }` com canais em `0..=255` e alfa direto (não pré-multiplicado).

| Token | Tipo | Significado |
|---|---|---|
| `bg` | `Color` | Cor de fundo da área de plotagem. |
| `grid` | `Color` | Cor das linhas de grade. |
| `axis_line` | `Color` | Cor da linha do eixo. |
| `axis_text` | `Color` | Cor do texto dos rótulos dos eixos. |
| `up` | `Color` | Cor dos candles em alta e estáveis (vermelho nas predefinições). |
| `down` | `Color` | Cor dos candles em queda (verde nas predefinições). |
| `volume_up` | `Color` | Cor das barras de volume em alta. |
| `volume_down` | `Color` | Cor das barras de volume em queda. |
| `crosshair` | `Color` | Cor do cursor em cruz. |
| `tooltip_bg` | `Color` | Cor de fundo do tooltip. |
| `tooltip_text` | `Color` | Cor do texto do tooltip. |
| `series_palette` | `[Color; 8]` | Paleta de oito cores usada por indicadores, Overlays e marcadores. |

`Color` é o tipo de cor central compartilhado por temas, estilos de Overlay e estilos de marcador. `Theme::with_overrides(&ThemeOverrides) -> Theme` retorna um novo tema com a camada de sobrescritas aplicada; não modifica o tema base.

## Alternar e sobrescrever

| Método da visualização | Comportamento |
|---|---|
| `theme()` | Retorna o tema efetivamente ativo: o tema base com a camada de sobrescritas aplicada. |
| `base_theme()` | Retorna o tema base sem sobrescritas. |
| `theme_overrides()` | Retorna a camada parcial de sobrescritas atual. |
| `set_theme(theme, cx)` | Substitui o tema base e mantém as sobrescritas existentes aplicadas por cima. Limpa o cache de texto, invalida o cache da cena e solicita uma repintura sem reconstruir a entidade. |
| `set_theme_overrides(overrides, cx)` | Substitui a camada parcial de sobrescritas. Retorna `false` quando o valor é igual; caso contrário, reconstrói o tema efetivo, limpa os caches e repinta. |
| `clear_theme_overrides(cx)` | Limpa cada sobrescrita e restaura o tema base; retorna `false` quando não há sobrescrita. |
| `toggle_theme(cx)` | Alterna entre as predefinições: escuro vai para claro, qualquer outro tema base vai para escuro. Retorna se o tema mudou. |
| `is_light_theme()` | Se o tema base é igual a `Theme::light()`; as sobrescritas não afetam esta verificação. |

`ThemeOverrides` espelha os doze tokens de tema como campos `Option`, incluindo `series_palette: Option<[Color; 8]>`. `ThemeOverrides::new()` cria uma camada vazia, `is_empty()` informa se todos os campos são `None` e `apply_to(&Theme)` produz um novo tema em que tokens não definidos mantêm o valor base. Os construtores encadeados `with_*` definem campos individuais; `series_palette` é substituído como um array completo de oito cores em vez de corrigido por índice.

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

O adaptador do GPUI converte as cores centrais em cores do GPUI em um único lugar: `rgba(color: Color)` retorna um `Rgba` do GPUI (canais 0.0..=1.0 sem pré-multiplicação) e `hsla(color: Color)` retorna um `Hsla` do GPUI, usado para cores de trechos de texto já renderizados.

## Locale e fontes

- `Locale::{ZhCn, EnUs}` lista os dois idiomas de interface suportados. `Locale::ALL` retorna ambos em ordem estável, e o padrão é `ZhCn`.
- `locale()` retorna o idioma atual e `set_locale(locale, cx)` o altera. Uma mudança real retraduz um diálogo de parâmetros aberto, limpa o cache de texto, invalida a cena e solicita uma repintura; um valor igual retorna `false`. `ChartConfig.locale` define o idioma inicial.
- O locale afeta apenas o texto exibido; formatos numéricos são controlados por `DisplayOptions` e formatos de tempo pela `ChartTimeZone` do gráfico (`DisplayOptions.show_timezone_suffix` controla o sufixo do tooltip), não pelo locale.
- `font_family: Option<SharedString>` define a família de fontes em `ChartConfig`. `None` usa o padrão do GPUI `.SystemUIFont`. Não há setter em tempo de execução para `font_family`.

## Cores do tema versus estilo do gráfico

`ChartStyle` seleciona como a série principal é desenhada e é separado das cores do tema. `ChartConfig.chart_style` define a forma inicial, `chart_style()` a lê e `set_chart_style(style, cx)` a troca em tempo de execução; uma mudança real apenas invalida o cache da cena e solicita uma repintura.

| Estilo | Desenho |
|---|---|
| `ChartStyle::CandleSolid` | Candles sólidos com pavios de altura total; o padrão e a renderização histórica. |
| `ChartStyle::CandleStroke` | Todos os candles são contornos vazados com pavios desenhados ao redor do corpo. |
| `ChartStyle::CandleUpStroke` | Candles em alta (`close > open`) são vazados, o restante é sólido. |
| `ChartStyle::CandleDownStroke` | Candles em queda (`close < open`) são vazados, o restante é sólido. |
| `ChartStyle::Ohlc` | Barras verticais de máxima-mínima com marcações de abertura à esquerda e fechamento à direita, sem preenchimento do corpo. |
| `ChartStyle::Area` | Linha de fechamento com preenchimento translúcido até a parte inferior da área de plotagem; pontos isolados desenham um pequeno ponto. |

O tema fornece as cores: `up` e `down` colorem os candles (`close >= open` é tratado como alta, incluindo barras estáveis), e `Area` usa `series_palette[0]` para sua linha. O estilo do gráfico afeta apenas a série principal, não as saídas de indicadores, os eixos, o painel de volume nem os dados.

## Limites

- Existem apenas os doze tokens de `Theme` / `ThemeOverrides`; não há tokens de tema adicionais arbitrários.
- O tema não é global; ele pertence a cada visualização e é injetado pelo host.
- Tanto `OverlayStyle.color` quanto `MarkerStyle.color` usam `OverlayColor`: `Palette(index)` para a `series_palette` de 8 cores (`0..8`) ou `Custom(Color)` para qualquer RGBA; `MarkerStyle` também carrega `shape: MarkerShape`.
- `set_theme` e `toggle_theme` mantêm a camada de sobrescritas atual. Para voltar completamente a uma predefinição, limpe as sobrescritas separadamente com `clear_theme_overrides`.
- `is_light_theme()` compara o tema base com `Theme::light()`; temas base personalizados são tratados como escuros por `toggle_theme`.

## Relacionado

- [Configuração e layout](api-config.md) — campos de `ChartConfig`, incluindo `chart_style`, `locale`, `theme_overrides` e `font_family`.
- [Desenho e Overlays](overlays.md) — estilos de Overlay com a paleta do tema ou cores RGBA personalizadas.
- [Marcadores de eventos](markers.md) — estilos de marcador que indexam a paleta do tema.
- [Eixos e formatação](axes-and-formatting.md) — formatação de exibição separada das cores do tema.
