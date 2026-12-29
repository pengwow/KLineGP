---
title: Indicadores personalizados
description: Implemente, registre, crie e reconfigure indicadores personalizados em Rust em tempo de compilação em um KLineChartView.
---

# Indicadores personalizados

Os indicadores personalizados estendem o conjunto fixo de indicadores integrados com código Rust simples compilado no crate do host. Uma definição implementa `IndicatorDefinition`, fornece metadados de parâmetros numéricos e constrói um `Indicator` incremental. O host registra a definição em um `KLineChartView` específico, cria instâncias a partir dela e pode depois substituir os parâmetros de uma instância sem reconstruir a visualização.

Esta página descreve o contrato de extensão, percorre o exemplo `HighLowChannelDef` e lista as APIs da visualização e os limites. O comportamento dos indicadores integrados é tratado em [Indicadores](indicators.md).

## Posicionamento

- Os indicadores personalizados são compilados no próprio crate Rust do host em tempo de compilação. Não há scripts, bibliotecas dinâmicas, recarregamento a quente nem protocolo de registro em tempo de execução.
- O registro pertence a uma única instância `KLineChartView`, não a uma tabela global. Registrar uma definição em um gráfico não a torna visível em outra visualização.
- A primeira versão suporta apenas parâmetros numéricos e reutiliza as primitivas de saída existentes (linha, histograma e círculo) junto com a semântica de cores de tema existente.
- As instâncias registradas se comportam como as integradas: entram na legenda do painel, participam do cálculo automático de intervalo dos eixos, abrem o diálogo de parâmetros compartilhado e se vinculam aos eixos Y pelos mesmos métodos da visualização.

## Interfaces

### IndicatorDefinition

`IndicatorDefinition` é a descrição em tempo de compilação de um indicador personalizado. Seu `id` é a identidade estável armazenada em `IndicatorSpec`; seu `name` é o nome de exibição base mostrado na legenda e no diálogo de parâmetros, sem o sufixo automático de parâmetros.

| Método | Contrato |
|---|---|
| `id(&self) -> &str` | ID estável da definição. Deve ser um identificador ASCII não vazio de no máximo 128 bytes; `.`, `_`, `-` e `:` são permitidos, por exemplo `example.high-low-channel`. |
| `name(&self) -> &str` | Nome de exibição base não vazio. Os valores de parâmetros são acrescentados pelo registro (`NAME(p1,p2)`), então o nome não deve incluí-los. |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | Metadados de parâmetros numéricos na ordem das instâncias. A implementação padrão retorna uma fatia vazia. |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | Constrói uma instância de cálculo a partir de parâmetros já validados. Retorna `IndicatorBuildError::Invalid` quando a fábrica rejeita os valores. |

### Indicator

`Indicator` descreve as saídas e cria a máquina de estados incremental que as calcula. O trait é `Send + Sync` e é compartilhado por indicadores integrados e personalizados.

| Método | Contrato |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | Pelo menos uma saída. Os valores de `OutputId` devem começar em 0 e ser consecutivos; os nomes de saída devem ser não vazios e únicos. |
| `warmup(&self) -> usize` | As primeiras `warmup` barras (`0..warmup`) relatam valores ausentes para cada saída. |
| `create_state(&self) -> Box<dyn IndicatorState>` | Cria um estado incremental que começa vazio e avança uma barra por vez. |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | Resultado de referência completo na ordem das saídas. A implementação padrão reproduz o mesmo `step_with_turnover` incremental e o `snapshot` da barra em formação a partir de um estado novo; sobrescreva-a apenas se quiser uma referência matemática independente para conferência cruzada. |

### IndicatorState

`IndicatorState` é a unidade de cálculo incremental. A visualização o avança uma vez por barra e usa um instantâneo para recalcular a barra em formação sem modificar o estado confirmado.

| Método | Contrato |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | Avança uma barra. `out.len()` é igual ao número de saídas; escreva `f64::NAN` para um valor ausente. |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | Avança uma barra com o valor opcional conhecido de volume financeiro dessa barra. A implementação padrão delega para `step`, então indicadores independentes de volume financeiro não precisam sobrescrevê-la. |
| `snapshot(&self) -> Box<dyn IndicatorState>` | Cópia de tamanho constante do estado usada para recalcular uma barra em formação. Não deve copiar os arrays históricos de saída. |

### Saídas e cores

`OutputSpec` é uma declaração de saída: `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. `OutputId` é o índice baseado em zero em `outputs()`.

- `OutputDraw::Line` desenha uma polilinha pelos valores finitos; `OutputDraw::Step` desenha polilinha em degraus (primeiro horizontal, depois vertical) com quebras em NaN e resolução de cor de `Line`, aceitando sobrescrita de largura e cor de `IndicatorOutputStyle`.
- `OutputDraw::Histogram` desenha barras a partir da linha de base zero.
- `OutputDraw::Circle` desenha um ponto na posição da barra para cada valor finito.
- `OutputDraw::Band { other: OutputId }` precisa só de 2 canais de saída. Visível, desenha sempre seu próprio limite como `Line` (com sua sobrescrita de estilo); quando `other` é válido e também visível e o zoom não é denso (`bar_width >= INDICATOR_BAND_DENSE_BAR_WIDTH`, ou seja `1.0`), desenha adicionalmente o polígono fechado de preenchimento entre seu limite e o de `other`: a cor do preenchimento é sua cor resolvida com `INDICATOR_BAND_FILL_ALPHA` e traço transparente (`a = 0`, `<polygon>` no SVG com `fill-opacity` e `stroke-opacity="0"`), evitando linhas verticais de fechamento ou cobrir a linha de `other`. Se `other` também for `Step`, a aresta inversa acompanha exatamente os cantos dos degraus; se `other` estiver oculto, Band desenha só sua própria linha `Line`.
- `Band` é validado no registro e na construção em runtime: `other` deve estar dentro da faixa, não ser autorreferência (diferente do próprio `OutputId` do Band) e apontar para `draw` `Line` ou `Step` (não Histogram, Circle nem Band aninhado); caso contrário o registro falha com `IndicatorDefinitionError` e a construção com `IndicatorBuildError`. Os builders de cena exportam `build_indicator_step` / `_with_blocks` e `build_indicator_band` / `_with_blocks` (`style: IndicatorOutputStyle` antes de `theme`; o `_with_blocks` de band recebe só `self_blocks: &OutputBlocks`, sem `other_blocks`), além das variantes `_with_style` / `_with_blocks_and_style` de Line/Histogram/Circle.

`OutputColor` é resolvido contra o tema ativo pela camada de exibição:

| Valor | Semântica de cor resolvida |
|---|---|
| `OutputColor::Palette(u8)` | Usa `theme.series_palette[index % 8]`. |
| `OutputColor::Volume` | Usa `theme.volume_up` quando a barra fecha na abertura ou acima dela; caso contrário, `theme.volume_down`. |
| `OutputColor::Sign` | Usa `theme.up` quando o valor é `>= 0`; caso contrário, `theme.down`. |
| `OutputColor::Midpoint` | Usa `theme.up` quando o valor está abaixo do `(high + low) / 2` da barra; caso contrário, `theme.down`; o ponto é ignorado quando a barra está ausente. |
| `OutputColor::Rising` | Usa `theme.up` quando o valor é maior que a saída bruta da barra anterior (ausente ou não finito conta como infinito negativo); caso contrário, `theme.down`. |

#### Sobrescrita de estilo por saída

- `IndicatorOutputStyle { pub color: Option<Color>, pub line_width: Option<f64> }` tem `Default` tudo `None` (`is_default()`); `validate()` aceita `line_width` só como `None` ou valor finito em `0.5..=8.0` (`MIN_INDICATOR_LINE_WIDTH` = `0.5`, `MAX_INDICATOR_LINE_WIDTH` = `8.0`).
- `color` vale para `Line`, `Step`, `Histogram`, `Circle` e `Band` (cor base do preenchimento e linha de limite própria); quando `None`, vale a semântica original de `OutputColor` (cores por barra de `Sign`/`Volume`, regras de pular de `Histogram`/`Circle`). `line_width` vale só para `Line`/`Step` (incluindo a linha de limite própria do Band) e é ignorado por `Histogram`, `Circle` e pelo polígono de preenchimento.
- API da View: `set_indicator_output_style(id, output, style, cx) -> bool` devolve `false` sem notify para largura inválida, id/saída desconhecidos ou valor igual; em sucesso devolve `true`, limpa o cache de cena e notifica (sem `ChartEvent` extra). `clear_indicator_output_style(id, output, cx) -> bool` equivale a passar `default()` e devolve `false` quando não há sobrescrita. `indicator_output_style(id, output) -> Option<IndicatorOutputStyle>` devolve `None` se o indicador ou a saída não existir e `Some(default)` sem sobrescrita. A legenda de saídas visíveis usa a cor sobrescrita (ocultas continuam em `theme.axis_text`). Ao trocar o runtime com `set_key`/`replace_runtime`, sobrescritas são mantidas se a quantidade de saídas não mudar e reiniciadas se mudar.

### Parâmetros

`IndicatorParamSpec` descreve um parâmetro numérico. Sua tabela de campos é compartilhada pelo diálogo de parâmetros e pela validação:

| Campo | Tipo | Significado |
|---|---|---|
| `label` | `&'static str` | Rótulo do campo no diálogo de parâmetros. Não pode ficar em branco. |
| `default` | `f64` | Valor usado para novas instâncias e ao registrar o protótipo da definição. |
| `min` | `f64` | Limite inferior inclusivo. |
| `max` | `f64` | Limite superior inclusivo. |
| `integer` | `bool` | Se valores e metadados devem ser inteiros. |

Crie uma especificação com `IndicatorParamSpec::new(label, default, min, max, integer)`, `IndicatorParamSpec::integer(label, default, min, max)` ou `IndicatorParamSpec::decimal(label, default, min, max)`.

- O registro valida os metadados: o rótulo não está em branco, todos os limites e o padrão são finitos, `min <= max`, o padrão está dentro do intervalo inclusivo e parâmetros inteiros carregam metadados inteiros.
- Criar ou atualizar uma instância valida cada valor: deve ser finito, deve ser inteiro quando exigido e deve estar dentro do intervalo inclusivo.

### Identidade, registro e erros

| Tipo | Papel |
|---|---|
| `CustomIndicatorKey` | Chave de instância `{ definition: IndicatorDefId, params: IndicatorParams }`, construída com `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorSpec` | Identidade da instância: `Builtin(IndicatorKey)` ou `Custom(CustomIndicatorKey)`. |
| `IndicatorDefId` | ID de definição validado; `is_valid()` verifica as regras de identificador ASCII. |
| `IndicatorRegistry` | Tabela de definições por visualização com `new`, `len`, `is_empty`, `definition`, `register` e `build`. Os integrados não são listados. |
| `IndicatorDefinitionError` | Falha de registro: metadados `Invalid` ou ID de definição `Duplicate`. Nada é armazenado quando o registro falha. |
| `IndicatorBuildError` | Falha ao criar ou reconfigurar a instância: `UnknownDefinition` ou parâmetros `Invalid`. |

## Implementar uma definição

O exemplo compilável em [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) constrói um canal móvel de máxima e mínima. Sua forma é o modelo recomendado para qualquer indicador personalizado:

- A estrutura de definição `HighLowChannelDef` retorna o ID `example.high-low-channel` e o nome de exibição `CHANNEL`.
- Ela declara um parâmetro inteiro, `Window`, com padrão `20` e intervalo inclusivo `2..=240`.
- O exemplo do repositório usa o rótulo localizado `"窗口"`; o bloco de código abaixo usa `"Window"` para que o código permaneça idêntico entre os idiomas. O rótulo é um `&'static str` de tempo de compilação e é exibido literalmente.
- O cálculo `HighLowChannel` declara três saídas: `UPPER` (`Line`, `Palette(0)`), `LOWER` (`Line`, `Palette(1)`) e `MID` (`Circle`, `Palette(2)`).
- `warmup()` retorna `period - 1`, então as primeiras `period - 1` barras relatam valores ausentes enquanto a janela se preenche.
- O estado mantém um `VecDeque` de pares `(high, low)` limitado ao comprimento da janela e escreve `UPPER`, `LOWER` e seu ponto médio quando a janela está cheia.
- `snapshot()` clona o estado de tamanho constante (a janela mais seu comprimento), e `recompute_all` permanece na implementação padrão.

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## Registrar, criar e atualizar

| Método da visualização | Comportamento |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | Registra a definição no registro desta visualização. IDs duplicados, metadados inválidos, parâmetros padrão rejeitados ou uma construção padrão com falha retornam `IndicatorDefinitionError` e não gravam nada. O registro apenas deixa a definição disponível para criação posterior; ele não afeta indicadores existentes, layout nem cena. |
| `create_registered_indicator(pane, key, cx)` | Cria uma instância no eixo principal do painel e retorna `Result<IndicatorId, IndicatorBuildError>`. Definições desconhecidas, parâmetros inválidos, painéis desconhecidos e IDs esgotados retornam erro sem deixar instância parcial. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | Igual ao anterior, mas vinculado a um eixo Y específico (`Some` vincula a esse eixo; `None` ou um ID de eixo desconhecido é normalizado para o eixo principal, como na criação de indicadores integrados). |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | Cria atomicamente um novo painel de indicador e sua instância registrada e retorna `Result<(PaneId, IndicatorId), IndicatorBuildError>`. Definição desconhecida ou parâmetros inválidos mantêm seu `IndicatorBuildError` original (`UnknownDefinition` ou `Invalid`); um alvo `PaneInsert::After` desconhecido ou IDs de painel/indicador esgotados retornam `Invalid`. Falhas não deixam painel nem instância parcial, e em caso de sucesso o indicador sincroniza imediatamente com a série atual. |
| `set_registered_indicator_params(id, key, cx)` | Substitui os parâmetros de uma instância personalizada existente e retorna `Result<bool, IndicatorBuildError>`. Apenas a mesma definição é aceita; parâmetros idênticos retornam `Ok(false)`. |
| `indicator_registry()` | Retorna uma referência ao `IndicatorRegistry` da visualização, para que o host possa inspecionar `len`, `is_empty` e as definições registradas. |
| `set_indicator_catalog(catalog: Option<Arc<IndicatorCatalog>>)` | Monta um `IndicatorCatalog` somente leitura compartilhado entre views; devolve `bool`. |

- Em caso de sucesso, `set_registered_indicator_params` reconstrói o runtime a partir da série atual, reinicia o estado incremental, preserva o painel, a vinculação de eixo e a visibilidade das saídas, fecha o diálogo de parâmetros dessa instância e solicita uma repintura. Parâmetros inválidos, um ID de definição diferente ou um indicador desconhecido retornam erro e deixam a instância antiga intacta.
- As instâncias registradas reutilizam a legenda integrada, as alternâncias de saída, a entrada do diálogo de parâmetros e a vinculação a eixos Y. Ao confirmar o diálogo, os valores editados são entregues ao registro, que os valida contra os metadados de `IndicatorParamSpec` (finitude, restrição de inteiro e intervalo); em caso de falha, o diálogo permanece aberto e mostra o erro enquanto a instância antiga continua inalterada.
- O registro afeta apenas a visualização atual; outras visualizações mantêm suas próprias definições e instâncias.

### Catálogo compartilhado somente leitura

- `IndicatorCatalog` é um diretório de definições somente leitura compartilhado entre views. Crie com `IndicatorCatalog::builder()` ou `IndicatorCatalogBuilder::new()`; `builder.register(definition: Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` recebe `&mut self` e devolve `Result` (não encadeável como `Self`). Use `builder.build() -> IndicatorCatalog`. Consulte com `catalog.get(&id)`, `catalog.len()`, `catalog.is_empty()`, `catalog.ids()`, ou construa instâncias com `catalog.build(&CustomIndicatorKey)`.
- `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>)) -> bool` monta o catálogo, `view.set_indicator_catalog(None)` desmonta e `view.indicator_catalog() -> Option<&Arc<IndicatorCatalog>>` empresta. `set_indicator_catalog` só devolve `true` quando o ponteiro `Arc` difere do anterior; não reconstrói nem altera instâncias existentes, não limpa cache de cena e não chama `notify()`.
- Prioridade de resolução: `IndicatorRegistry` local de `view.register_indicator(...)` > `IndicatorCatalog`. Se o registro local tem o id mas rejeita os parâmetros, devolve o erro local direto sem recorrer ao catálogo. O catálogo vale para criações seguintes (`create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)`, `create_registered_indicator_pane(key, insert, cx)`), mudanças de parâmetros (`set_registered_indicator_params`) e metadados do diálogo (local primeiro, depois catálogo). Instâncias do catálogo também aceitam edição pelo diálogo.

```rust
use std::sync::Arc;
use klinegp_core::{
    Color, CustomIndicatorKey, IndicatorCatalog, IndicatorOutputStyle, PaneId,
};

let mut builder = IndicatorCatalog::builder(); // or IndicatorCatalogBuilder::new()
builder.register(Arc::new(HighLowChannelDef))?; // &mut self, not chainable
let catalog = Arc::new(builder.build());
view.set_indicator_catalog(Some(catalog)); // true only if the Arc pointer changed

let id = view.create_registered_indicator(
    PaneId(0), CustomIndicatorKey::new("example.high-low-channel", [20.0]), cx,
)?;
view.set_indicator_output_style(
    id, 0,
    IndicatorOutputStyle {
        color: Some(Color { r: 51, g: 102, b: 204, a: 255 }),
        line_width: Some(2.0),
    },
    cx,
);
let snapshots = view.indicator_snapshots(); // capture only; no notify or cache clear
```

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

### Snapshots de indicadores (apenas captura)

`view.indicator_snapshots() -> Vec<IndicatorSnapshot>` (também `IndicatorSet::snapshots()`) devolve uma captura somente leitura na ordem de adição dos indicadores, sem efeitos em `notify`, revision ou cache. Conteúdo de `IndicatorSnapshot { spec, pane, y_axis_id, outputs }`:

- `IndicatorSnapshotSpec` (`#[serde(tag = "type", rename_all = "snake_case")]`): `Builtin { kind: IndicatorKind, params: Vec<f64> }` (`kind` é um dos 27 nomes snake_case minúsculos como `"ma"` ou `"macd"`) ou `Custom { definition: IndicatorDefId, params: Vec<f64> }` (`IndicatorDefId` é uma string transparente como `"acme.xxx"`).
- `IndicatorOutputSnapshot { visible: bool, style: Option<IndicatorOutputStyle> }`: `visible` assume `true` por padrão ao desserializar, e `style` é omitido do JSON quando está no padrão.
- Auxiliares: `IndicatorSnapshotSpec::to_indicator_spec()` (`From<&IndicatorSpec>` na direção inversa) e `builtin_key()`. `to_indicator_spec()` não valida faixas de parâmetros; a validade dos parâmetros é checada ao reconstruir o indicador.

Limite: esta versão fornece **apenas captura de snapshot**, sem API de restauração em lote nem de aplicação à View; a persistência de área de trabalho via `workspace_store` fica adiada para uma versão posterior (0.5). `params` precisam ser finitos (`NaN`/`inf` viram `null` no JSON e falham ao desserializar). Quando o host reconstruir um indicador personalizado a partir do snapshot, precisa antes registrar o mesmo `definition` ou montar um catálogo que o contenha. Exemplo de fragmento:

```json
{
  "spec": { "type": "builtin", "kind": "ma", "params": [10.0] },
  "pane": 0,
  "y_axis_id": null,
  "outputs": [{ "visible": true }]
}
```

## Limites

- Apenas parâmetros numéricos; não há tipos de parâmetro de texto, booleano ou enumeração.
- As saídas usam `OutputDraw::Line`, `Step`, `Histogram`, `Circle` ou `Band` (duas linhas de borda e preenchimento entre elas); Band continua feito de linhas/polígonos, sem primitivas arbitrárias de desenho nem callbacks de canvas.
- Os indicadores leem apenas a série atual do gráfico. O cálculo entre símbolos ou períodos não está disponível, e o volume financeiro opcional é a única entrada adicional.
- Os indicadores personalizados são apenas Rust em tempo de compilação: sem linguagem de script, DSL ou Python, sem bibliotecas dinâmicas, sem recarregamento a quente, sem primitivas gráficas personalizadas e sem protocolo de serialização de terceiros.
- O `IndicatorRegistry` local fica isolado por `KLineChartView` e `register_indicator` nunca afeta outra view. Um `IndicatorCatalog` somente leitura pode ser compartilhado explicitamente via `Arc`, mas não há registro global mutável implícito.
- A persistência continua com o host: `indicator_snapshots()` captura em memória especificações, ids de eixo, visibilidade e estilos de saída, mas restaurá-los nas views cabe ao host nesta versão.

## Relacionado

- [Indicadores](indicators.md) — os 27 indicadores integrados, legendas, alternâncias de saída e diálogos de parâmetros.
- [Referência da API View](api-view.md) — tabelas de métodos agrupadas para gerenciamento de indicadores e vinculação ao eixo Y.
- [Primeiros passos](getting-started.md) — instalar os crates e executar o exemplo `custom_indicator`.
