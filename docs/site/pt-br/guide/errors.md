---
title: Erros e validação
description: Enumerações de erros públicas, pontos de entrada de validação, sinalizadores de nova tentativa e regras de fallback quando callbacks ou dados do host são inválidos.
---

# Erros e validação

Esta página é uma referência rápida dos tipos de erro públicos e pontos de entrada de validação. O KLineGP expressa falhas por valores de retorno `Result`, `bool` e `Option`; não há callback global de erro nem sistema de registro no nível da biblioteca. O host registra ou exibe o erro e tenta novamente quando o erro está marcado como repetível. Para as definições completas de tipos e sua documentação, consulte [docs.rs/klinegp](https://docs.rs/klinegp) e [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Pontos de entrada de validação

| Ponto de entrada | Tipo de erro |
|---|---|
| `Bar::validate()` e `Tick::validate()` | `BarError`, `TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` e `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` e `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`, `serialize_overlays`, `deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`, `IndicatorCatalogBuilder::register`, `IndicatorRegistry::build` e criação/atualização de indicadores personalizados na View (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError`; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |
| `parse_hex_color(&str)`, `KLineChartView::set_selected_overlay_hex_color(hex, cx)` | `HexColorError` |
| `CustomHotkeyBinding::new(id, key, modifiers)` | `HotkeyBindingError` |

## Tipos de erro por domínio

### Barras, ticks e séries

| Tipo de erro | Variantes |
|---|---|
| `BarError` | `NonFinite { field }`, `InvalidOhlc { open, high, low, close }`, `NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`, `NonFiniteVolume`, `NegativeVolumeDelta` |
| `SeriesError` | `Bar`, `NonIncreasingTimestamp { previous, got }`, `PrependNotOlder { existing_ts, got_ts }`, `InvalidTick`, `TurnoverLength { expected, got }`, `InvalidTurnover { index }` |

`BarError::NonFinite { field }` nomeia o campo ofensor (`open`, `high`, `low`, `close` ou `volume`). `InvalidOhlc` relata os quatro preços quando `high < max(open, close)` ou `low > min(open, close)`. `SeriesError` envolve `Bar` e `InvalidTick` de forma transparente e relata as incompatibilidades de carimbo de tempo e giro financeiro com os valores ofensores.

### Indicadores

| Tipo de erro | Variantes |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`, `NonFinite`, `NotInteger { index }`, `OutOfRange { index }`, `InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`, `Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`, `Invalid(String)` |

As restrições de relação transportadas por `InvalidRelation` incluem MACD `fast < slow`, SMA `weight <= period`, AO `short < long` e um fator inicial de SAR que não ultrapassa o fator máximo. Chame `IndicatorParamError::localized_message(locale)` para obter uma mensagem localizada adequada para exibição no diálogo de parâmetros.

A validação de `Band` ocorre tanto no registro (`IndicatorRegistry` / `IndicatorCatalogBuilder`) quanto na construção em runtime: `other` fora da faixa, autorreferência (`other` igual ao próprio `OutputId` da banda) ou destino cujo `draw` não é `Line` nem `Step` falha com `IndicatorDefinitionError::Invalid` no registro e `IndicatorBuildError::Invalid` na construção. `IndicatorOutputStyle::validate()` devolve `bool`: `line_width` deve ser `None` ou um valor finito em `0.5..=8.0`.

### Overlays e persistência

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` rejeita valores fora de `0.5..=8.0`. `InvalidColorIndex` é devolvido por `OverlayColor::validate()` para `OverlayColor::Palette` com índice >= 8 (o campo do erro continua chamado `color_index`); `OverlayColor::Custom` nunca falha na validação de cor.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`, com `OVERLAY_FORMAT_VERSION = 2`. A leitura aceita `1..=2` (`1` e `2`); `0` ou `> 2` gera `UnsupportedVersion { found, expected: 2 }`. Overlays semanticamente inválidos (âncoras erradas, índice de paleta >= 8, largura fora de `0.5..=8.0`) devolvem `InvalidOverlay { index, source }` com o `OverlayError` do núcleo como `source`, não erro de parsing JSON.
- `HexColorError` é um enum de erro do `thiserror` com apenas uma variante, `HexColorError::InvalidFormat`. `parse_hex_color` o devolve para qualquer entrada que não seja hex ASCII `#RRGGBB` ou `#RRGGBBAA` aparada. `set_selected_overlay_hex_color` o propaga como `Err` sem alterar estado.
- `HotkeyBindingError` implementa `std::error::Error` via `thiserror`: `CustomHotkeyBinding::new` devolve `HotkeyBindingError::EmptyId` quando `id.trim()` está vazio e `HotkeyBindingError::IdTooLong` quando `id.len() > 128` bytes (exatamente 128 bytes é válido). `with_custom_binding` recebe um `CustomHotkeyBinding` já construído.

### Marcadores

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`; `validate_markers` também verifica a unicidade de IDs em toda a lista.
- Limites de texto dos marcadores: `label` no máximo 32 caracteres, `title` de detalhe no máximo 64, `summary` no máximo 120, no máximo 8 linhas de detalhe com 160 caracteres cada, e um índice de paleta abaixo de 8 em `MarkerStyle.color` (cores RGBA personalizadas não têm restrição). O texto não é aparado; texto composto apenas por espaços e caracteres de controle são rejeitados. `ChartMarker.pane` não é validado por `MarkerError`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`, com `MARKER_FORMAT_VERSION = 1`. Apenas a versão 1 é aceita; campos desconhecidos são rejeitados em todos os níveis (envelope, marcador, estilo, detalhe e dentro das cargas de `MarkerAnchor`), assim como rótulos de enum desconhecidos e campos ausentes. A validação é uma única passagem após a verificação da versão: cada marcador é validado em seu índice e então verificado contra um id já visto antes; falhas não retornam lista parcial nem JSON.

### Carregamento, escalas e SVG

- `LoadError { message, retryable }`; o mesmo par aparece em `LoadStatus::Error { message, retryable }`. `retry_load` só tenta novamente quando `retryable` é verdadeiro, e uma nova tentativa é recusada sem carregador.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Avisos são retornados junto com a escala degradada, não como erro.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`; `NotRendered` só é produzido pelo ponto de entrada da visualização quando ainda não existe cache de cena pintada.

## Regras de degradação e fallback

- **Formatadores:** um callback de rótulo de eixo que retorna texto vazio, somente espaços ou caracteres de controle cai no rótulo integrado. Um `TooltipFormatter` que retorna uma lista vazia oculta o tooltip; se alguma linha mantida estiver em branco ou contiver caracteres de controle, todo o resultado cai nas sete linhas integradas; no máximo as primeiras `MAX_TOOLTIP_LINES = 32` linhas são mantidas.
- **Marcadores:** um painel ausente do layout efetivo ou sem escala de preços primária (`skipped_unknown_pane`), uma âncora Bar que não é atingida exatamente (`skipped_missing_bar`), uma projeção não finita (`skipped_non_finite_anchor`), uma âncora Point fora da área de plotagem (`skipped_outside_plot`), uma forma de rótulo mais larga que a área de plotagem (`skipped_too_wide`) ou um lado sem espaço de desvio (`skipped_no_slot`) fazem esse marcador ser ignorado apenas no quadro atual; a lista do host não muda e `MarkerLayoutStats` conta cada categoria. IDs de hover ou fixados obsoletos são limpos automaticamente.
- **Carregamento:** uma incompatibilidade de geração descarta a resposta inteira como `LoadApply::Stale`; uma resposta duplicada ou forjada sem uma requisição em andamento correspondente é `LoadApply::Ignored` sem efeitos colaterais; `Failed { retryable }` determina se `retry_load` pode tentar novamente.
- **Eixos:** um `AxisRange::Fixed` inválido cai em `Auto`; um limite inferior Log não positivo ou uma escala Percent sem referência positiva degrada para Linear com um `ScaleWarning`. `add_y_axis` retorna `false` para um ID duplicado ou painel desconhecido; `create_indicator_on_axis` normaliza um ID de eixo desconhecido para o eixo principal; `convert_*_on_axis` retorna `None` para um eixo desconhecido sem fallback.
- **Persistência:** `overlay_store` aceita versões `1..=2` e rejeita versões fora de `1..=2`, Overlays inválidos, ids duplicados e JSON malformado. `marker_store` aceita apenas a versão `1` e rejeita campos desconhecidos, marcadores inválidos, ids duplicados e JSON malformado. `replace_overlays` e `replace_markers` validam primeiro a lista inteira, portanto uma falha deixa o estado antigo intacto.
- **Pontos de entrada sem `Result`:** `set_overlay_style`, `set_overlay_text` e setters semelhantes retornam `bool` e deixam o estado inalterado em caso de falha; `create_indicator` retorna `None` para uma chave inválida ou um painel desconhecido.

## Orientações de tratamento no host

- Verifique `retryable` antes de oferecer uma nova tentativa; um `LoadError` não repetível deve ser mostrado como erro permanente.
- Use `IndicatorParamError::localized_message(locale)` para exibir erros de parâmetros no diálogo de parâmetros do indicador.
- Em `UnsupportedVersion`, não sobrescreva silenciosamente o arquivo antigo do usuário; informe as versões encontrada e esperada.
- Registre o contexto do erro (`index`, `id`, `field`, `kind`) para que o item ofensor possa ser identificado.
- Trate erros de dados do host como falhas de validação de entrada: rejeite o lote antes de confirmá-lo. Não dependa de registro da biblioteca nem de ganchos de pânico.

## Limites

- Esta página lista apenas os tipos de erro públicos e as convenções de validação ou fallback; não substitui a documentação da API em docs.rs.
- Algumas APIs em tempo de execução retornam `bool` ou `Option` em vez de um erro tipado.
- `LoadError` carrega apenas `message` e `retryable`.
- A biblioteca não fornece enumeração de códigos de erro nem sistema de registro centralizado.

## Relacionado

- [Tipos de dados principais](api-types.md) — `Bar`, `Tick`, `Series`, `Overlay`, `ChartMarker` e os tipos de envelope.
- [Referência da API View](api-view.md) — tipos de retorno dos métodos em tempo de execução.
- [Integração de dados](data-integration.md) — carregamento, tickets de geração e resultados de `LoadApply`.
- [Marcadores de eventos](markers.md) — limites de texto e validação de marcadores.
- [Desenho e Overlays](overlays.md) — validação de Overlays e persistência de `overlay_store`.
