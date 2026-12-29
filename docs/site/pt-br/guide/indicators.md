---
title: Indicadores
description: Os 27 indicadores integrados com seus parâmetros e saídas padrão, alternâncias da legenda, diálogos de parâmetros e vinculação ao eixo Y.
---

# Indicadores

O KLineGP inclui 27 indicadores integrados e um caminho de extensão em Rust em tempo de compilação para indicadores personalizados. Cada indicador é uma instância vinculada a um `PaneId` específico: lê a série atual do gráfico, desenha suas saídas dentro desse painel e possui sua própria entrada de legenda, seus sinalizadores de visibilidade por saída e seu próprio diálogo de parâmetros. Esta página lista o catálogo integrado com padrões e saídas e, em seguida, cobre a criação, o gerenciamento, a parametrização e a vinculação ao eixo Y das instâncias.

## Posicionamento

- `ChartConfig::default()` usa o layout de análise de quatro painéis e vincula cinco instâncias de indicador: MA(20) e MA(60) no painel de preços principal (`PaneId(0)`), VOL no painel de volume, MACD(12, 26, 9) no painel MACD e RSI(6, 12, 24) no painel RSI.
- `ChartConfig::single_pane()` começa com um único painel e sem indicadores.
- Os indicadores são calculados apenas a partir da série atual do gráfico. Não abrangem outros símbolos ou períodos; ao trocar a série, cada instância é reconstruída sobre os novos dados.
- As instâncias de indicador são por visualização de gráfico. O conjunto integrado é fixo; os indicadores personalizados são registrados em Rust por `KLineChartView` e criados pelas mesmas APIs da visualização.

## Conceitos centrais

| Tipo | Papel |
|---|---|
| `IndicatorKind` | Enumeração dos 27 tipos integrados. `IndicatorKind::ALL` lista todos na ordem da tabela; `default_params()` retorna o vetor de parâmetros padrão; `name()` retorna o nome curto de exibição (`MA`, `BOLL`, `MACD`, ...); `param_count()` e `param_labels_for(locale)` descrevem os parâmetros. |
| `IndicatorParams` | Vetor ordenado de parâmetros `f64`. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. Construa com `IndicatorKey::new(kind, params)` (não validado), `IndicatorKey::default_for(kind)` ou os construtores abreviados como `IndicatorKey::ma(20)`, `IndicatorKey::macd(12, 26, 9)`, `IndicatorKey::rsi(&[6, 12, 24])`. `validate()` verifica contagem, finitude, restrições inteiras, intervalos e relações; `display_name()` formata um rótulo como `MACD(12,26,9)`. |
| `IndicatorId` | Identificador `u32` (`pub struct IndicatorId(pub u32)`) atribuído pela visualização/`IndicatorSet`. |
| `IndicatorBinding` | Entrada inicial de vinculação: `{ id, pane, key, y_axis_id }`, consumida na construção da visualização. |
| `IndicatorSpec` | Identidade da instância: `Builtin(IndicatorKey)` ou `Custom(CustomIndicatorKey)`. |
| `IndicatorSet` | O conjunto mantido pela visualização: entradas, visibilidade das saídas e chaves de parâmetros. Leia com `view.indicators()` (`len`, `entries`, `entry(id)`, `spec(id)`, `builtin_key(id)`, `is_visible(id, output)`). |
| `Indicator` | Definição de cálculo: `outputs()` (lista de `OutputSpec`), `warmup()`, `create_state()` e um `recompute_all()` padrão. |
| `IndicatorState` | Máquina de estados incremental: `step(&Bar, &mut [f64])`, `step_with_turnover` opcional e um `snapshot()` de tamanho constante. |
| `OutputSpec` | Uma saída: `id: OutputId`, `name`, `draw: OutputDraw`, `color: OutputColor`. |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>` constrói um indicador integrado independente a partir de uma chave válida (chaves inválidas retornam `None`). As APIs da visualização usam a mesma validação internamente, então uma chave inválida nunca cria nem substitui uma instância.

## Indicadores integrados

A tabela lista os 27 tipos na ordem de `IndicatorKind::ALL`. Os parâmetros padrão são mostrados na ordem de `IndicatorKind::default_params()` com os rótulos `param_labels_for` para essa posição; as saídas são listadas na ordem de índice de saída.

| Kind | Nome | Parâmetros padrão | Saídas (primitiva) |
|---|---|---|---|
| `Ma` | MA | `[20]` (Período) | `MA` (Linha) |
| `Ema` | EMA | `[20]` (Período) | `EMA` (Linha) |
| `Vol` | VOL | `[]` | `VOL` (Histograma, cor Volume) |
| `Macd` | MACD | `[12, 26, 9]` (Rápido, Lento, Sinal) | `DIF` (Linha), `DEA` (Linha), `MACD` (Histograma, cor Sign) |
| `Boll` | BOLL | `[20, 2]` (Período, Multiplicador) | `MID`, `UPPER`, `LOWER` (Linha) |
| `Kdj` | KDJ | `[9, 3, 3]` (Período, Suavização K, Suavização D) | `K`, `D`, `J` (Linha) |
| `Rsi` | RSI | `[6, 12, 24]` (Período 1, Período 2, Período 3) | `RSI6`, `RSI12`, `RSI24` (Linha, nomes seguem os parâmetros) |
| `Sma` | SMA | `[12, 2]` (Período, Peso) | `SMA` (Linha) |
| `Bbi` | BBI | `[3, 6, 12, 24]` (Período 1, Período 2, Período 3, Período 4) | `BBI` (Linha) |
| `Bias` | BIAS | `[6, 12, 24]` (Período 1, Período 2, Período 3) | `BIAS6`, `BIAS12`, `BIAS24` (Linha, nomes seguem os parâmetros) |
| `Brar` | BRAR | `[26]` (Período) | `BR`, `AR` (Linha) |
| `Cci` | CCI | `[20]` (Período) | `CCI` (Linha) |
| `Dmi` | DMI | `[14, 6]` (Período, Período ADX) | `PDI`, `MDI`, `ADX`, `ADXR` (Linha) |
| `Cr` | CR | `[26, 10, 20, 40, 60]` (Período, Período MA1, Período MA2, Período MA3, Período MA4) | `CR`, `MA1`, `MA2`, `MA3`, `MA4` (Linha) |
| `Psy` | PSY | `[12, 6]` (Período, Período MA) | `PSY`, `MAPSY` (Linha) |
| `Dma` | DMA | `[10, 50, 10]` (Período 1, Período 2, Período MA) | `DMA`, `AMA` (Linha) |
| `Trix` | TRIX | `[12, 9]` (Período, Período MA) | `TRIX`, `MATRIX` (Linha) |
| `Obv` | OBV | `[30]` (Período MA) | `OBV`, `MAOBV` (Linha) |
| `Vr` | VR | `[26, 6]` (Período, Período MA) | `VR`, `MAVR` (Linha) |
| `Wr` | WR | `[6, 10, 14]` (Período 1, Período 2, Período 3) | `WR1`, `WR2`, `WR3` (Linha) |
| `Mtm` | MTM | `[12, 6]` (Período, Período MA) | `MTM`, `MAMTM` (Linha) |
| `Sar` | SAR | `[2, 2, 20]` (Fator inicial, Passo de aceleração, Fator máximo) | `SAR` (Círculo, cor Midpoint) |
| `Ao` | AO | `[5, 34]` (Período curto, Período longo) | `AO` (Histograma, cor Rising) |
| `Roc` | ROC | `[12, 6]` (Período, Período MA) | `ROC`, `MAROC` (Linha) |
| `Pvt` | PVT | `[]` | `PVT` (Linha) |
| `Emv` | EMV | `[14, 9]` (Período, Período MA) | `EMV`, `MAEMV` (Linha) |
| `Avp` | AVP | `[]` | `AVP` (Linha) |

Regras de parâmetros impostas por `IndicatorKey::validate`:

- `Ma`, `Ema`: o período é um inteiro em `1..=1000`. `Vol`: sem parâmetros. `Pvt`, `Avp`: sem parâmetros.
- `Macd`: os três parâmetros são inteiros em `1..=1000` e `fast < slow`.
- `Boll`: o período é um inteiro em `2..=1000` e o multiplicador é um decimal finito em `0.1..=10.0`.
- `Kdj`, `Rsi`: três inteiros, cada um em `1..=1000`.
- `Sma`: o período e o peso são inteiros em `1..=1000`, e o peso não pode exceder o período.
- `Ao`: os períodos curto e longo são inteiros em `1..=1000`, e o curto deve ser menor que o longo.
- `Sar`: três decimais finitos em `0.01..=100.0`, e o fator inicial não pode exceder o fator máximo.
- Todos os demais parâmetros de tipo período (`Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Roc`, `Emv`) são inteiros em `1..=1000`.

As primitivas de desenho das saídas são `OutputDraw::Line` (polilinha), `OutputDraw::Histogram` (barras a partir de uma linha de base zero) e `OutputDraw::Circle` (um ponto por valor finito na posição da barra). As cores são resolvidas pela camada de exibição contra o tema ativo:

- `OutputColor::Palette(i)` usa `theme.series_palette[i % 8]`.
- `OutputColor::Volume` usa `theme.volume_up` quando a barra fecha em ou acima da abertura; caso contrário, `theme.volume_down`.
- `OutputColor::Sign` usa `theme.up` quando o valor é `>= 0`; caso contrário, `theme.down`.
- `OutputColor::Midpoint` usa `theme.up` quando o valor está abaixo do `(high + low) / 2` da barra; caso contrário, `theme.down`; o ponto é ignorado quando a barra está ausente.
- `OutputColor::Rising` usa `theme.up` quando o valor é maior que a saída bruta da barra anterior (um valor anterior ausente ou não finito conta como menos infinito); caso contrário, `theme.down`; portanto, a primeira barra é colorida como ascendente.

## Adicionar e gerenciar instâncias na visualização

| Método | Comportamento |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | Cria uma instância no eixo principal do painel. Falha (retorna `None`) para chave inválida ou painel desconhecido, sem modificar o estado. |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | Igual, mas vinculada a um eixo Y específico; um ID de eixo desconhecido é normalizado para o eixo principal. |
| `remove_indicator(id, cx) -> bool` | Remove a instância e sua vinculação de legenda/intervalo automático. Se um painel não principal ficar sem indicadores, esse painel também é removido (o painel principal é sempre mantido). |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | Valida a chave integrada como `create_indicator` e então cria atomicamente um novo painel de indicador e sua instância. `PaneInsert::After(pane)` insere após um painel existente (alvo desconhecido falha), `PaneInsert::End` anexa ao fim do layout. O novo painel usa por padrão proporção de altura 0.16 e um eixo linear à direita; o indicador sincroniza imediatamente com a série atual e pertence a esse novo painel; falhas não alteram nada. |
| `remove_pane(pane, cx) -> bool` | Remove um painel não principal junto com seus indicadores; `false` para o painel principal ou um ID desconhecido. Os IDs restantes não são renumerados, e a regra de remoção automática de `remove_indicator` (um painel não principal sem indicadores restantes também é removido) é mantida. |
| `indicators() -> &IndicatorSet` | Lê as entradas atuais, chaves de parâmetros, saídas e visibilidade por saída. |
| `toggle_indicator_output(id, output_index, cx) -> bool` | Inverte a visibilidade de uma saída; idêntico a clicar nessa saída na legenda. |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

Novas instâncias sincronizam imediatamente com a série atual e todas as saídas começam visíveis. `create_indicator` / `create_indicator_on_axis` não alteram a seleção, a ferramenta de desenho ativa nem o viewport.

## Legenda, saídas e parâmetros

- **Legenda:** cada painel mostra o nome curto do indicador (`MA(20)`, `MACD(12,26,9)`, `VOL`, ...) junto com suas saídas. Clicar em uma entrada de saída alterna essa saída, o que equivale a chamar `toggle_indicator_output`; saídas ocultas são ignoradas ao desenhar e ao escalar automaticamente o eixo do painel. Quando a mira está sobre o gráfico, cada saída visível acrescenta o valor da barra sob o cursor (por exemplo, `MA(20): 1203.45`, `DIF: 0.153`); os valores acompanham a barra e a legenda volta aos rótulos simples quando o ponteiro sai. Barras em aquecimento, ausentes ou fora do intervalo não exibem valor.
- **Diálogo de parâmetros:** `open_param_dialog(id, cx)` abre o diálogo para uma instância integrada ou personalizada registrada (retorna `false` para ID desconhecido ou indicador sem parâmetros como `Vol`). `confirm_param_dialog(cx)` valida e aplica os valores editados (valores inválidos mantêm o diálogo aberto e mostram o erro); `cancel_param_dialog(cx)` o fecha sem alterações; `param_dialog()` retorna o estado atual do diálogo, ou `None`.
- **Atualização de parâmetros fora do diálogo:** `set_indicator_key(id, key, cx)` substitui a chave de parâmetros fora do diálogo. Valida a nova chave, reconstrói o tempo de execução, sincroniza com a série atual, preserva a visibilidade existente das saídas (saídas novas são visíveis por padrão) e fecha o diálogo dessa instância se estiver aberto. Chave inválida ou ID desconhecido retorna `false` e deixa a instância antiga intacta.

## Vinculação ao eixo Y

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)` vincula uma instância a um eixo Y do seu painel. `None` significa o eixo principal do painel (o primeiro eixo configurado, linear à direita por padrão); um ID de eixo desconhecido é normalizado para `None`. A vinculação apenas invalida o cache da cena e solicita um redesenho — não recalcula os dados do indicador. O layout multi-eixo e a configuração de eixos personalizados são descritos com as APIs de eixo na [Referência da API View](api-view.md).

## Indicadores personalizados

Indicadores personalizados são código Rust comum compilado no crate do host e registrado por visualização. Nenhum script, biblioteca dinâmica ou recarga a quente está envolvido.

- `IndicatorDefinition` fornece um `id()` estável (ASCII não vazio até 128 bytes; `.`, `_`, `-`, `:` permitidos), um `name()` de exibição, `parameters() -> &'static [IndicatorParamSpec]` e `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>`.
- `IndicatorParamSpec::integer(label, default, min, max)` e `IndicatorParamSpec::decimal(label, default, min, max)` descrevem parâmetros numéricos (intervalo inclusivo, metadados finitos, padrão dentro do intervalo).
- `Indicator` fornece `outputs()` (`OutputSpec` com `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band` e semântica `OutputColor`), `warmup()` e `create_state()` (`IndicatorState` com atualização incremental `next(&IndicatorInput)` e `compute_batch` paralelo opcional).
- `IndicatorRegistry` mantém as definições registradas em uma `KLineChartView`. `register_indicator(Arc<dyn IndicatorDefinition>)` valida os metadados, constrói o protótipo com os parâmetros padrão e valida suas saídas antes de armazenar qualquer coisa; duplicatas e definições inválidas são rejeitadas.
- Após registrar, crie instâncias com `create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` ou `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)`; ambos retornam `Result<IndicatorId, IndicatorBuildError>` e não deixam instância parcial em caso de falha. Instâncias registradas reutilizam as alternâncias de saída da legenda, os diálogos de parâmetros e a vinculação ao eixo Y exatamente como as integradas. `set_registered_indicator_params(id, key, cx)` atualiza os parâmetros de uma instância personalizada existente (apenas a mesma definição; outra definição, parâmetros inválidos ou IDs desconhecidos retornam erro e mantêm a instância antiga).
- `indicator_registry()` retorna o registro da visualização atual. O registro afeta apenas essa visualização e não modifica indicadores existentes, layout ou cena.
- Além do `IndicatorRegistry` de cada view, um `IndicatorCatalog` somente leitura feito com `IndicatorCatalogBuilder` pode ser compartilhado entre views por `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))` (o registro local vence). `Step` adiciona linha em degraus e `Band { other }` preenchimento entre dois limites; `set_indicator_output_style` sobrescreve cor/largura por saída, e `view.indicator_snapshots()` captura especificações serializáveis, vínculos de eixo, visibilidade e estilos (só captura, ainda sem API de restauração). Veja [Indicadores personalizados](custom-indicators.md).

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

O exemplo completo compilável (definição, estado, registro e configuração da janela) está em [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

## Limites

- Apenas parâmetros numéricos; não há parâmetros de string, booleanos ou enum.
- O desenho das saídas usa as primitivas de `OutputSpec` (Line, Step, Histogram, Circle, Band); `Band` preenche entre dois limites `Line`/`Step`, sem callbacks arbitrários de desenho.
- Os indicadores leem apenas a série atual do gráfico — sem cálculo entre símbolos ou períodos e sem fontes de dados extras além da coluna opcional de volume financeiro.
- Indicadores personalizados são apenas Rust em tempo de compilação: sem scripts, DSL ou Python, sem bibliotecas dinâmicas, sem recarga a quente, sem primitivas personalizadas e sem protocolo de serialização de terceiros.
- O conjunto integrado é fixo em 27 tipos; tipos personalizados são endereçados por `CustomIndicatorKey` e não são adicionados a `IndicatorKind`.
- Visibilidade de indicadores e saídas fica em memória. `view.indicator_snapshots()` a captura para armazenamento pelo host (nesta versão só captura; a persistência de área de trabalho fica adiada para uma versão futura).

## Relacionado

- [Primeiros passos](getting-started.md) — instalar o crate e abrir a primeira janela.
- [Capacidades](capabilities.md) — a superfície pública completa e os limites conhecidos.
- [Desenho e Overlays](overlays.md) — a camada de desenho que compartilha os painéis e o modelo de estilo.
- [Referência da API View](api-view.md) — tabelas de métodos agrupadas para o gerenciamento de indicadores e os eixos Y.
