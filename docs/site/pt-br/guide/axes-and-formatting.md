---
title: Eixos e formatação
description: Vários eixos Y por painel, modos de escala de preços, opções de layout de eixos, precisão e fuso horário de exibição, e formatadores de ticks e tooltip.
---

# Eixos e formatação

Cada painel possui uma lista ordenada de eixos Y e um eixo temporal inferior compartilhado. Um painel pode exibir um eixo principal mais eixos externos ou internos adicionais em qualquer um dos lados, cada um com seu próprio modo de escala de preços, direção e intervalo fixo. A formatação fica por cima: `DisplayOptions` controla precisão, agrupamento e zeros finais; o `ChartTimeZone` no nível do gráfico controla por timestamp os rótulos do eixo temporal, as bolhas e as horas do tooltip; e callbacks opcionais substituem os rótulos dos ticks dos eixos e as linhas do tooltip OHLC.

## Vários eixos Y

Um valor `YAxis` configura um eixo. Os painéis os armazenam em `y_axes` na ordem de desenho.

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `YAxisId` | Identificador estável local ao painel. `YAxisId::PRIMARY` é `YAxisId(0)` e é o padrão. |
| `side` | `YAxisSide` | `Left` ou `Right`. Em eixos externos escolhe o lado; em eixos internos escolhe a borda da área de plotagem que carrega a faixa de rótulos. |
| `inside` | `bool` | Desenha o eixo em uma faixa de rótulos dentro da área de plotagem em vez de reservar largura externa. |
| `mode` | `PriceScaleMode` | Modo de mapeamento de preço: `Linear`, `Log` ou `Percent`. |
| `reverse` | `bool` | Inverte a direção vertical do preço quando `true` (preços mais altos aparecem mais abaixo). |
| `range` | `AxisRange` | `Auto` ou um intervalo fixo de preços brutos. |

`YAxis::right_linear()` é o padrão e o modelo usado por cada painel criado pelos layouts padrão: ID `YAxisId::PRIMARY`, lado `Right`, externo (`inside = false`), `Linear`, `reverse = false` e `AxisRange::Auto`. `YAxis::new(id, side, mode)` cria um eixo adicional com os mesmos padrões, exceto o ID, o lado e o modo fornecidos. Encadeie `with_inside`, `with_reverse`, `with_range` e `with_auto_range` para ajustá-lo.

## Semântica dos eixos

- Dentro de um painel, a primeira entrada de `y_axes` é o eixo principal. Um indicador vinculado com `None`, ou vinculado a um ID inexistente, recai nesse eixo principal.
- Um eixo com `inside = true` ocupa apenas uma faixa de rótulos dentro da área de plotagem e não reduz a largura da área de plotagem.
- Cada eixo externo do mesmo lado toma sua própria cópia da largura configurada de eixo Y; eixos externos à esquerda e à direita consomem largura de seu respectivo lado.
- O layout dos eixos é resolvido novamente sempre que eixos, vinculações, modos ou opções de layout mudam; as vinculações de indicadores são armazenadas separadamente das definições de eixos.

## Intervalos dos eixos

- `AxisRange` tem duas formas: `Auto` (o padrão) e `Fixed { min, max }`. Auto escala a partir dos dados vinculados visíveis; Fixed usa o domínio de preços brutos fornecido e desativa o cálculo automático de intervalo.
- Um intervalo fixo só entra em vigor quando ambos os limites são finitos e `min < max`. Qualquer outro intervalo fixo recai em `Auto`.
- Combinar um intervalo fixo com `PriceScaleMode::Log` exige ainda `min > 0`.
- `Percent` continua executando a escala automática para obter um preço de referência positivo e depois aplica os limites inferior e superior fixos à escala resultante.

## Modos de escala de preços

| Modo | Mapeamento e semântica dos rótulos |
|---|---|
| `PriceScaleMode::Linear` | Mapeia o preço bruto linearmente para a altura da área de plotagem. Ticks e tooltips mostram preços brutos. |
| `PriceScaleMode::Log` | Mapeia linearmente o logaritmo natural do preço. Preços iguais ou abaixo de zero não podem ser mapeados e o intervalo fixo exige `min > 0`. |
| `PriceScaleMode::Percent` | O mapeamento de posição é idêntico ao de `Linear`. `reference_price` é o fechamento da primeira barra visível e é usado para rótulos de porcentagem e conversões. |

`ChartConfig.price_scale_mode` sobrescreve o modo do eixo principal do painel principal; todos os outros eixos continuam usando seu próprio `YAxis.mode`. Use `update_y_axis` para alterar um eixo não principal ou um eixo de outro painel.

## APIs de visualização para eixos

| Método | Comportamento |
|---|---|
| `y_axes(pane)` | Eixos Y configurados do painel na ordem de desenho; o primeiro é o eixo principal. `None` para um painel desconhecido. |
| `y_axis(pane, axis_id)` | Procura um eixo configurado pelo seu ID estável. |
| `y_axis_layouts(pane)` | Retângulos resolvidos de cada eixo do painel no layout mais recente; `None` antes do primeiro layout ou para um painel desconhecido. |
| `axis_scales(pane)` | Escalas de preço resolvidas por eixo a partir da cena construída mais recentemente; `None` quando nada foi construído ou o cache da cena está obsoleto. |
| `price_scale(pane)` | `PriceScale` resolvida do eixo principal do painel. |
| `add_y_axis(pane, axis, cx)` | Acrescenta um eixo em tempo de execução. Um ID duplicado ou um painel desconhecido retorna `false`. Se `y_axes` estava vazio, o novo eixo se torna o principal. |
| `update_y_axis(pane, axis, cx)` | Substitui o eixo com o mesmo ID. Um ID desconhecido ou um valor igual retorna `false`. |
| `remove_y_axis(pane, axis_id, cx)` | Remove um eixo. Indicadores explicitamente vinculados ao eixo removido são redefinidos para o eixo principal (`None`). Quando o eixo principal é removido, as vinculações `None` passam a seguir automaticamente o novo primeiro eixo; quando nenhum eixo resta, o painel volta a usar o `YAxisId::PRIMARY` implícito. |
| `set_indicator_axis(id, y_axis_id, cx)` | Vincula um indicador a um eixo do seu painel; `None` ou um ID desconhecido significa o eixo principal. Retorna `false` quando a vinculação não muda. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Converte um índice de dados contínuo e um preço bruto em pixels lógicos locais da cena usando o eixo fornecido. Não há fallback para eixo desconhecido: eixos desconhecidos, cenas não pintadas, caches invalidados e entradas não finitas retornam `None`. |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | A mesma conversão partindo de um timestamp em milissegundos UTC no eixo fornecido. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Conversão inversa no eixo fornecido. |

As conversões `*_on_axis` usam a escala resolvida desse eixo, então `reverse` e um intervalo fixo se refletem na coordenada y retornada. Os métodos simples `convert_to_pixel` e `convert_from_pixel` sempre usam o eixo principal do painel.

## Opções de layout de eixos

`AxisLayoutOptions` mantém as três dimensões compartilhadas usadas pela resolução de layout. Seus padrões são as constantes de layout:

| Campo | Tipo | Constante padrão |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT` (28 px lógicos) |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH` (76 px lógicos) |
| `gap` | `f64` | `DEFAULT_PANE_GAP` (0 px lógico) |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)` constrói um valor sem validação; `is_valid()` exige que os três valores sejam finitos e não negativos (zero é válido).
- Encadeie `with_x_axis_height`, `with_y_axis_width` e `with_gap` para ajustar campos individuais.
- `axis_layout_options()` lê as opções atuais e `set_axis_layout_options(options, cx)` as substitui atomicamente. Um valor inválido ou inalterado retorna `false` sem modificar o layout, o cache ou o estado; uma chamada bem-sucedida resolve novamente o layout com o retângulo disponível mais recente e solicita uma repintura.
- `x_axis_height` é compartilhado pelo eixo temporal inferior, `y_axis_width` é a largura de cada eixo de preços externo e `gap` separa painéis adjacentes.

## Opções de exibição

`DisplayOptions` controla a apresentação numérica e os sufixos de fuso horário e continua `Copy`. Os padrões são `price_precision = None`, `volume_precision = None`, `group_thousands = true`, `trim_trailing_zeros = true` e `show_timezone_suffix = false`. As regras de fuso horário ficam no `ChartTimeZone` no nível do gráfico, não em `DisplayOptions`; o campo `timezone` e o método `format_tooltip_time` removidos são descritos em [Versões e compatibilidade](migration.md).

| Campo | Tipo | Padrão | Significado |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` adapta 2..=12 casas decimais ao passo do tick ou ao valor do tooltip; `Some` força esse número de casas, limitado a `0..=MAX_PRICE_PRECISION`. |
| `volume_precision` | `Option<u8>` | `None` | `None` mantém o formato legado de duas casas decimais para volume; `Some` força essa quantidade de casas, limitada a `0..=MAX_PRICE_PRECISION`. |
| `group_thousands` | `bool` | `true` | Insere separadores de milhares `,` apenas na parte inteira. |
| `trim_trailing_zeros` | `bool` | `true` | Remove zeros fracionários finais e um ponto decimal final. |
| `show_timezone_suffix` | `bool` | `false` | Acrescenta às horas do tooltip o rótulo de fuso horário resolvido (por exemplo ` UTC+8`, ou ` UTC-5` / ` UTC-4` dos dois lados de uma transição de DST). |

Ambos os campos de precisão são limitados a `0..=MAX_PRICE_PRECISION` (12): por exemplo, `Some(255)` formata com 12 casas decimais. `SymbolMeta` tem prioridade sobre os `DisplayOptions` globais; uma precisão por símbolo não definida usa o valor global como fallback. `DisplayOptions::with_symbol_meta(meta)` é o único ponto de mesclagem e aplica `meta.price_precision.or(display.price_precision)` e `meta.volume_precision.or(display.volume_precision)`. As visualizações mesclam os metadados atuais do símbolo às opções efetivas de exibição, portanto os hosts normalmente definem um ou outro em vez de combiná-los manualmente.

## Fusos horários do gráfico

O fuso horário é um `ChartTimeZone` no nível do gráfico, não um campo de `DisplayOptions`. `DisplayOptions` continua `Copy`; `ChartTimeZone` é `Clone`, mas não `Copy`, e tem duas formas: deslocamento fixo (`ChartTimeZone::fixed(offset)`) ou resolvedor do host (`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`). `ChartTimeZone::default()` é `ChartTimeZone::fixed(TimeZoneOffset::UTC)`.

| Método | Comportamento |
|---|---|
| `fixed(offset)` | Envolve um `TimeZoneOffset`; cada timestamp é resolvido para o mesmo deslocamento. |
| `resolver(Arc<dyn TimeZoneResolver>)` | Resolve cada timestamp pelo resolvedor do host. |
| `iana(identifier)` | Construtor condicionado à feature que retorna `Result<ChartTimeZone, IanaTimeZoneError>`; requer a feature `iana-timezone`. |
| `offset_at(utc_ms)` | `TimeZoneOffset` resolvido naquele timestamp UTC. |
| `label_at(utc_ms)` | Rótulo de exibição para aquele timestamp: o rótulo do deslocamento em zonas fixas ou o `label_at` do resolvedor. |
| `format_tooltip_time(ts_ms, show_suffix)` | Formata `YYYY-MM-DD HH:mm` na zona e acrescenta um espaço mais `label_at(ts_ms)` quando `show_suffix` é verdadeiro. |
| `fixed_offset()` | Retorna `Some(TimeZoneOffset)` para zonas fixas e `None` para resolvedores. |
| `identifier()` | Retorna o identificador IANA do resolvedor quando disponível; `None` para zonas fixas e resolvedores personalizados sem identificador. |

`TimeZoneResolver` é um trait implementado pelo host (`Send + Sync + 'static`): `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` é obrigatório, `label_at(&self, utc_ms: i64) -> String` retorna por padrão o rótulo do deslocamento, e `identifier(&self) -> Option<&str>` retorna `None` por padrão. O resolvedor é consultado uma vez por timestamp exibido durante a formatação, por isso deve ser determinístico e barato; a biblioteca nunca lê o fuso horário do sistema nem a hora atual. `TimeZoneOffset` garante que o deslocamento retornado esteja em `-840..=840`.

Os rótulos de ticks do eixo temporal, as bolhas temporais do crosshair, as horas do tooltip OHLC, os rótulos de `show_timezone_suffix` e `TimeLabelContext.timezone` são todos resolvidos no timestamp da barra ou do tick exibido. Uma faixa visível que cruza uma transição de horário de verão formata, portanto, cada lado com seu próprio deslocamento: para `America/New_York`, 2024-03-10 07:00Z muda de `UTC-5` para `UTC-4` (os rótulos locais mostram 01:xx e depois 03:xx, pulando 02:xx), e 2024-11-03 06:00Z volta de `UTC-4` para `UTC-5` (a hora local 01:xx se repete por duas horas UTC consecutivas; as barras mantêm seus próprios timestamps e não são deduplicadas nem reordenadas). Rótulos de `Period::Day1` e superiores usam a data local do timestamp de cada barra.

### Fusos IANA e horário de verão

A feature opcional `iana-timezone` vem desativada por padrão em `klinegp-core`, `klinegp-gpui`, `klinegp-tui` e `klinegp`. Quando ativada, adiciona `IanaTimeZone`, `IanaTimeZoneError` e `ChartTimeZone::iana(identifier)` com base no banco de fusos horários embutido no `jiff 0.2.46`. Não usa zoneinfo do sistema nem acesso à rede, e builds padrão não compilam nem dependem de `jiff`.

```toml
[dependencies]
klinegp = { version = "0.8.0", features = ["iana-timezone"] }
# ou apenas para o núcleo de cálculo:
# klinegp-core = { version = "0.8.0", features = ["iana-timezone"] }
```

```rust
use klinegp::{ChartConfig, ChartTimeZone, DisplayOptions};

let zone = ChartTimeZone::iana("America/New_York")?;
let options = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
// 06:45Z = 01:45 local (UTC-5); 07:00Z = 03:00 local (UTC-4).
assert_eq!(zone.format_tooltip_time(1_710_053_100_000, options.show_timezone_suffix), "2024-03-10 01:45 UTC-5");
assert_eq!(zone.format_tooltip_time(1_710_054_000_000, options.show_timezone_suffix), "2024-03-10 03:00 UTC-4");
let config = ChartConfig {
    time_zone: zone.clone(),
    display: options,
    ..ChartConfig::single_pane()
};
// Alteração em runtime; retorna false se a zona não mudar.
view.set_time_zone(zone, cx);
```

- `IanaTimeZone::new(identifier)` e `ChartTimeZone::iana(identifier)` validam o nome e retornam `IanaTimeZoneError::UnknownIdentifier` para identificador vazio ou desconhecido; `IanaTimeZone::identifier()` e `ChartTimeZone::identifier()` retornam o nome IANA.
- Os rótulos padrão são deslocamentos numéricos como `UTC-5` ou `UTC+5:30`, não abreviações ambíguas como EST/EDT. Sobrescreva `TimeZoneResolver::label_at` em um resolvedor personalizado se precisar de abreviações.
- `IanaTimeZone` trunca em direção a zero os deslocamentos históricos com segundos (relevante só para a hora local média do século XIX) e recorre a UTC para timestamps fora do intervalo representável; nunca entra em pânico.
- A feature fornece apenas regras IANA. Calendários personalizados, sessões de negociação, alinhamento das barras à hora local e atualizações online do tzdb estão fora do escopo; `Bar.ts` continua em milissegundos UTC.

No GPUI, defina `ChartConfig.time_zone` na construção ou chame `view.set_time_zone(zone, cx)` em runtime; a TUI expõe `TuiApp::time_zone()` e `set_time_zone(zone)`. Ambos os renderizadores resolvem a zona por timestamp e nenhum adiciona um seletor interativo de fuso horário.

## Formatadores de ticks e tooltip

`AxisTickFormatters` carrega até dois callbacks opcionais e é vazio por padrão; callbacks não definidos mantêm os rótulos integrados. Os callbacks substituem apenas o texto exibido e nunca alteram posições de ticks, intervalos, linhas de grade, cursor em cruz ou valores de dados.

- `AxisTickFormatters::with_price(F)` instala um callback `Fn(PriceLabelContext, &str) -> String` que recebe o contexto somente leitura e o texto do rótulo integrado.
- `AxisTickFormatters::with_time(F)` instala um callback `Fn(TimeLabelContext, &str) -> String`.
- Um resultado de callback vazio, contendo apenas espaços ou contendo caracteres de controle recai no rótulo integrado.

`PriceLabelContext` descreve um tick de preço:

| Campo | Tipo | Significado |
|---|---|---|
| `pane` | `PaneId` | Painel ao qual o tick pertence. |
| `axis_id` | `YAxisId` | Eixo ao qual o tick pertence; o eixo principal implícito é `YAxisId::PRIMARY`. |
| `mode` | `PriceScaleMode` | Modo de escala final usado por esse eixo. |
| `value` | `f64` | Valor de preço bruto; o modo `Percent` também passa o preço bruto, não a porcentagem. |

`TimeLabelContext` descreve um tick de tempo:

| Campo | Tipo | Significado |
|---|---|---|
| `period` | `Period` | Período atual da série. |
| `index` | `usize` | Índice global de barra baseado em zero do tick. |
| `timestamp_ms` | `i64` | Timestamp em milissegundos UTC dessa barra. |
| `timezone` | `TimeZoneOffset` | Deslocamento local resolvido no timestamp deste tick conforme o fuso horário do gráfico. |

`TooltipFormatter` envolve o callback de conteúdo do tooltip OHLC. `TooltipFormatter::new()` começa vazio e mantém as sete linhas integradas; `with_lines(F)` instala um callback `Fn(TooltipContext, &[String]) -> Vec<String>` que recebe o contexto e as linhas integradas atuais.

| Campo | Tipo | Significado |
|---|---|---|
| `pane` | `PaneId` | Painel atingido; construtores de painel único usam `PaneId(0)`. |
| `index` | `usize` | Índice baseado em zero da barra ajustada. |
| `period` | `Period` | Período atual da série. |
| `bar` | `Bar` | Barra ajustada com valores OHLCV brutos. |
| `previous_close` | `Option<f64>` | Fechamento da barra anterior quando ela existe e é finito. |
| `change_percent` | `Option<f64>` | Percentual de variação em relação ao fechamento anterior quando calculável e finito. |

- Um `Vec` vazio retornado oculta o tooltip; um resultado não vazio mantém no máximo `MAX_TOOLTIP_LINES` (32) linhas.
- Se qualquer linha mantida estiver em branco ou contiver caracteres de controle, todo o resultado recai nas sete linhas integradas.
- O formatador não altera o cursor em cruz, as bolhas dos eixos, o painel atingido, os dados nem o viewport.

| Método da visualização | Comportamento |
|---|---|
| `tick_formatters()` | Formatadores atuais de ticks dos eixos. |
| `set_tick_formatters(formatters, cx)` | Substitui os formatadores de ticks; retorna `false` para um valor igual ou os mesmos callbacks compartilhados. |
| `tooltip_formatter()` | Formatador atual do tooltip OHLC. |
| `set_tooltip_formatter(formatter, cx)` | Substitui o formatador do tooltip; retorna `false` para um valor igual ou o mesmo callback compartilhado. |
| `display_options()` | Opções de exibição atuais. |
| `set_display_options(options, cx)` | Substitui as opções de exibição; retorna `false` quando nada mudou. |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## Formatação de números grandes

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` abrevia valores grandes com sufixos usando `BigNumberStyle::{International, Chinese}` (`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`). `format_decimal` continua sendo o formatador decimal fixo com agrupamento/corte opcionais.

- `decimals` é limitado a `MAX_PRICE_PRECISION` (`12`). `NaN`, `inf` e `-inf` seguem `format_decimal` (`"NaN"`, `"inf"`, `"-inf"`). Zero, `-0.0` e negativos pequenos que arredondam para zero saem sem sinal de menos em casas fixas (`"0.00"`), sem vírgulas de milhar.
- O sufixo só aparece quando o valor absoluto atinge o limiar: `International` `K` (1e3) / `M` (1e6) / `B` (1e9) / `T` (1e12); `Chinese` `万` (1e4) / `亿` (1e8) / `万亿` (1e12). Abaixo do menor nível sai o decimal fixo puro, ex. `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`.
- A promoção de faixa olha o **valor arredondado exibido** (razão vizinha 1000 em `International`, 10000 em `Chinese`, podendo pular várias faixas), e a faixa máxima não sobe mais: `99_999_996.0` (2, `Chinese`) vira `"1.00亿"` e `1.5e16` (`Chinese`) vira `"15000.00万亿"`. Negativos mantêm `-` e sobem pelo módulo (`-1234.5` -> `"-1.23K"`).

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## Limites

- Fusos horários não alteram os dados: `Bar.ts` continua sempre em milissegundos UTC, e os fusos afetam apenas o texto exibido, as bolhas do crosshair, os tooltips e `TimeLabelContext.timezone`. O agrupamento em barras, a ordenação e a semântica de `Period` permanecem em UTC, e padrões de data específicos de locale não são suportados.
- A exibição IANA/DST requer a feature `iana-timezone` ou um `TimeZoneResolver` do host; builds padrão suportam apenas deslocamentos fixos. As regras históricas de DST vêm do tzdb embutido; zoneinfo do sistema, bancos de fusos online, sessões de negociação e alinhamento das barras à hora local não são usados. No fim do horário de verão, uma hora local se repete, então duas barras UTC distintas podem exibir o mesmo rótulo local; o posicionamento do crosshair e os índices de dados continuam usando timestamps UTC e índices da série.
- Os formatadores substituem apenas o texto exibido; não podem alterar posições de ticks, escalas, intervalos, linhas de grade, o cursor em cruz, o teste de acerto, os dados nem o viewport.
- Enquanto um cartão de detalhes de marcador está visível, o tooltip OHLC é suprimido; após o fechamento do cartão, o `TooltipFormatter` original retorna.
- `MAX_TOOLTIP_LINES` limita as linhas personalizadas do tooltip, e qualquer linha em branco ou com caracteres de controle descarta todo o resultado personalizado em favor das linhas integradas.
- `DisplayOptions.price_precision` é limitado por `MAX_PRICE_PRECISION`; uma precisão forçada não pode ultrapassar 12 casas decimais, e eixos `Log` não podem mapear preços iguais ou abaixo de zero.

## Relacionado

- [Referência da API View](api-view.md) — tabelas de métodos agrupadas para setters de eixos, exibição e formatadores.
- [Configuração e layout](api-config.md) — campos de `ChartConfig` e o layout de painéis padrão.
- [Tipos de dados principais](api-types.md) — referência em nível de campo para `YAxis`, `DisplayOptions`, `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` e contextos de formatadores.
- [Temas e aparência](theming.md) — tokens de tema que colorem eixos, linhas de grade, tooltips e o cursor em cruz.
