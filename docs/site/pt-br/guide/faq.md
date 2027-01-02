---
title: Perguntas frequentes
description: Solução de problemas comuns de instalação, dados, indicadores, Overlays, marcadores, demo Web e desempenho.
---

# Perguntas frequentes

Respostas para perguntas comuns de instalação, dados, indicadores, Overlays, marcadores, demo Web e desempenho. Cada resposta lista as páginas de guia relevantes para consultar todos os detalhes.

## Instalação e versões

### Por que a compilação falha com incompatibilidade de versão do GPUI?

Um host que depende da biblioteca de gráficos deve usar a mesma versão do GPUI que `klinegp-gpui`. Fixe-a exatamente como `gpui = "=0.3.0"` e use Rust 1.101 com edition 2024. O repositório fixa o conjunto de ferramentas, e uma versão diferente do GPUI produz incompatibilidades de tipos e traits.

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

**Relacionado:** [Primeiros passos](getting-started.md), [Versões e compatibilidade](migration.md).

### Qual versão devo usar?

Use a versão mais recente publicada no crates.io; a versão no trecho de instalação acima é a versão atual e a base desta documentação. Ela inclui o modelo de marcadores de eventos da 0.8 (multi-painel `ChartMarker`, `MarkerShape::{Bubble, Dot, Flag}`, `MarkerStyle { color, shape }`, `MarkerLayoutStats`, navegação de teclado `[`/`]` e JSON v1 de `marker_store`) e a vinculação de visualizações GPUI por `ChartLinkGroup`, a persistência de workspace e as APIs criativas da 0.7, os recursos da 0.4 como o catálogo compartilhado de indicadores com saídas `Step`/`Band`, sobrescritas de estilo por saída, captura de `IndicatorSnapshot`, estilos de Overlay RGBA personalizados e pontilhados com entrada hex, remoção em lote de Overlays, atalhos personalizados e `format_big_number`, além de recursos anteriores como assinaturas em tempo real (`DataLoader::subscribe` e `push_bar`), períodos em segundos e personalizados com `SymbolMeta`, painéis de indicadores em tempo de execução e remoção de um Overlay por id. As mudanças de versão estão listadas em [Versões e compatibilidade](migration.md) e no CHANGELOG do repositório.

**Relacionado:** [Versões e compatibilidade](migration.md), [Primeiros passos](getting-started.md).

## Dados

### Por que o gráfico está em branco ou mostra apenas uma linha?

Verifique se a `Series` não está vazia após `set_data` ou `load_latest`, se cada `Bar` passa na validação (valores finitos, `high >= max(open, close)`, `low <= min(open, close)`, `volume >= 0`) e se os timestamps são estritamente crescentes. Também acione uma repintura do host com `cx.notify()` após a mudança da série. Se a série tiver apenas uma barra, o gráfico desenha legitimamente um único candle.

**Relacionado:** [Integração de dados](data-integration.md), [Tipos de dados principais](api-types.md).

### Por que um tick enviado não atualiza o gráfico?

`Tick.ts` deve ser alinhado ao bucket do período pelo feed a montante. Uma chamada `push_tick` válida apenas marca a visualização como suja e não chama `cx.notify()`, então o host deve agendar o redesenho por conta própria. Um tick obsoleto ou duplicado retorna `Dropped` sem mudar o estado, e um tick inválido retorna um erro.

**Relacionado:** [Integração de dados](data-integration.md).

### Por que o carregamento ou a paginação do histórico não dispara?

Chame `set_loader` antes de `load_latest`. `load_older` só começa quando a visualização já está carregada, `has_more_older` é verdadeiro e não há requisição older em andamento. Sem loader, `switch_symbol` e `switch_period` retornam `false`. Respostas que chegam após a mudança de geração são descartadas pelo seu `RequestTicket`.

**Relacionado:** [Integração de dados](data-integration.md), [Referência da API View](api-view.md).

### Por que o fuso horário está errado?

Desde a 0.9.0 o fuso horário é no nível do gráfico: `DisplayOptions` não tem mais o campo `timezone` nem o método `format_tooltip_time`; ative `show_timezone_suffix` em `DisplayOptions` quando as horas do tooltip devem incluir o rótulo. Defina `ChartConfig.time_zone` (ou chame `view.set_time_zone(zone, cx)` no GPUI / `app.set_time_zone(zone)` na TUI) como `ChartTimeZone::fixed(TimeZoneOffset::new(minutes)?)`; o deslocamento aceita `-840..=840` minutos. Para fusos IANA e horário de verão, ative a feature `iana-timezone` e use `ChartTimeZone::iana("America/New_York")`, ou forneça um `TimeZoneResolver`. Rótulos e tooltips são resolvidos no timestamp de cada barra, então uma faixa que cruza uma transição de horário de verão mostra deslocamentos diferentes dos dois lados, e a hora repetida no fim do horário de verão pode exibir a mesma hora local em duas barras distintas. Os timestamps dos dados são sempre em milissegundos UTC.

**Relacionado:** [Eixos e formatação](axes-and-formatting.md).

## Indicadores

### Por que meu indicador personalizado não aparece?

Confirme que a definição foi registrada com `register_indicator`, que `create_registered_indicator` aponta para um painel existente no layout e que o indicador declara pelo menos uma saída com nomes únicos. As saídas são `NaN` durante as barras de `warmup`, o que é normal. Uma definição desconhecida ou parâmetros inválidos retornam `IndicatorBuildError`.

**Relacionado:** [Indicadores personalizados](custom-indicators.md), [Indicadores](indicators.md).

### Por que a alteração de parâmetros falha ou o diálogo não abre?

Para indicadores personalizados, atualize os parâmetros com `set_registered_indicator_params`; apenas a mesma definição é aceita, e parâmetros inválidos retornam erro mantendo a instância antiga. Um indicador integrado sem parâmetros, como VOL, retorna `false` de `open_param_dialog`.

**Relacionado:** [Indicadores personalizados](custom-indicators.md), [Indicadores](indicators.md).

## Overlays e desenho

### Por que a barra de ferramentas de desenho ou o painel de estilo não aparecem?

`overlay_toolbar`, `overlay_toolbar_groups` e `overlay_style_editor` têm padrão `false` e devem ser habilitados em `ChartConfig`. O painel de estilo também fica oculto quando a área disponível do gráfico é menor que 332×148 px lógicos ou quando um diálogo de parâmetros está aberto, e exige um Overlay selecionado.

**Relacionado:** [Desenho e Overlays](overlays.md), [Configuração e layout](api-config.md).

### Por que a restauração do JSON de `overlay_store` falha?

A desserialização aceita as versões de formato `1` e `2` (`1..=2`, o formato atual é v2) e rejeita versões fora dessa faixa (`0` ou maior que `2`), dados de Overlay inválidos, IDs duplicados e JSON malformado. `color_index` e `"Solid"` / `"Dashed"` da v1 ainda são lidos; salvar com `serialize_overlays` grava em v2. Valide a versão do documento e cada Overlay antes de restaurar, e mantenha os IDs únicos na lista.

**Relacionado:** [Desenho e Overlays](overlays.md), [Tipos de dados principais](api-types.md).

## Eventos e marcadores

### Por que os marcadores estão ausentes ou os cartões não são interativos?

Chame `replace_markers` primeiro. O timestamp de uma âncora `Bar` deve corresponder exatamente a uma barra da série atual; um marcador cujo `pane` não está no layout efetivo (incluindo um painel ocultado ao maximizar outro painel), um `Point` fora da área de plotagem, um rótulo mais largo que a área de plotagem ou um agrupamento denso sem espaço disponível é ignorado apenas no quadro atual. `MarkerLayoutStats` de `marker_layout_stats()` detalha os ignorados por motivo. Os marcadores podem ter como alvo qualquer painel efetivo (padrão `PaneId(0)`), as formas são `Bubble`/`Dot`/`Flag` com cores de paleta ou RGBA personalizadas, e apenas marcadores com um `MarkerDetail` são interativos. O hover e o clique cedem enquanto uma ferramenta de desenho, um Overlay, uma sessão de arraste, um diálogo ou um menu expandido estiver ativo, e os marcadores não são escritos em `overlay_store` nem em `workspace_store`.

**Relacionado:** [Marcadores de eventos](markers.md), [Eventos](events.md).

### Por que a navegação de marcadores com `[`/`]` não faz nada?

A navegação só tem alvos quando a cena mais recente posicionou marcadores que carregam um `MarkerDetail`; marcadores ignorados pelo layout, sem detalhe ou em painéis ocultos são excluídos. Ela existe apenas no GPUI e é ativada somente pela camada de atalhos padrão: `with_builtin_enabled(false)` desativa as vinculações padrão de `[`/`]` (um `with_binding` explícito continua funcionando), e diálogos ou menus de prioridade mais alta são executados primeiro. Sem alvo, a tecla não é consumida e nenhum evento é enviado. Veja [Interação e atalhos](interaction.md).

**Relacionado:** [Marcadores de eventos](markers.md), [Interação e atalhos](interaction.md).

### Por que o JSON de `marker_store` falha ao carregar ou salvar?

`klinegp::marker_store` aceita apenas a versão de formato `1` (outras versões retornam `UnsupportedVersion`), rejeita campos desconhecidos em todos os níveis (inclusive dentro das cargas de âncora), rótulos de enum desconhecidos e campos ausentes, valida cada marcador por índice antes de verificar ids duplicados, e não retorna lista parcial em nenhuma falha. `serialize_markers` valida primeiro. O codec não faz E/S de arquivos e nunca chama `replace_markers`; `overlay_store` e `workspace_store` são formatos separados e nunca contêm marcadores.

**Relacionado:** [Marcadores de eventos](markers.md), [Tipos de dados principais](api-types.md).

### Por que um gráfico vinculado não acompanha o meu?

As visualizações devem compartilhar um handle `ChartLinkGroup` por `set_link_group`; entrar é passivo, então a primeira sincronização acontece na próxima mudança local da janela de tempo visível ou do cursor em cruz do painel principal, não no momento de anexar. Apenas a janela de tempo e o cursor em cruz do painel principal (`PaneId(0)`) são vinculados — outros painéis, Overlays, marcadores, seleção, ferramentas, temas e indicadores nunca sincronizam. Um membro é ignorado em uma rodada quando não tem plot efetivo do painel principal, tem um `Series` vazio ou tem `bar_width` alvo fora de `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`; um cursor em cruz antes da primeira barra do alvo ou fora de seu plot visível é limpo em vez de permanecer obsoleto. `ChartLinkGroup` existe apenas no GPUI e não tem suporte na TUI.

**Relacionado:** [Interação e atalhos](interaction.md), [Referência da API View](api-view.md).

### Por que meu callback de eventos não recebe nada?

Confirme que há um listener ou uma assinatura instalados, e lembre-se de que a primeira instalação usa o estado atual como estado de referência sem reproduzir o histórico. Um host que nunca chama `replace_markers` não recebe eventos de marcadores, e os callbacks não devem modificar a visualização de forma síncrona. Uma única operação também pode produzir vários eventos em ordem fixa.

**Relacionado:** [Eventos](events.md), [Referência da API View](api-view.md).

## Demo Web

### O que a demo Web requer e como incorporá-la?

A demo Web requer um navegador de desktop com WebGPU ou WebGL2. O WASM não é carregado na primeira pintura; ele é baixado sob demanda depois que o usuário clica em iniciar, e todos os dados são sintéticos. Viewports abaixo de 960px ou com ponteiro grosso usam layout de toque. Um iframe mantém um tamanho lógico fixo e não controla diretamente o gráfico interno, enquanto `embed=1` oculta a barra superior da prévia. A demo completa fica em `/preview-web/`.

**Relacionado:** [Demo Web](web-demo.md), [Incorporação](embedding.md).

## Desempenho

### O que as portas de desempenho realmente garantem?

P7, P8 e P10 são portas de regressão para cargas de trabalho fixas usando um limite de 15% P95. Não são promessa de FPS, comparação entre bibliotecas nem SLA móvel. As baselines vêm de uma máquina macOS arm64 fixa, então resultados em um runner hospedado não são diretamente comparáveis. Elas também exigem que a medição `p95` fique próxima da baseline registrada em vez de igualar tempos absolutos.

**Relacionado:** [Desempenho](performance.md), [Notas de benchmark](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Limites de extensão

### O que não é suportado?

Registro personalizado de Overlays, indicadores em script, DSL ou Python, exportação PNG ou JPEG e fontes personalizadas de dados de mercado não são suportados. `export_svg` retorna apenas uma string SVG em nível de cena da cena construída mais recentemente, não um bitmap renderizado. Os indicadores personalizados são apenas Rust em tempo de compilação.

**Relacionado:** [Capacidades](capabilities.md), [Referência da API View](api-view.md).

## Relacionado

- [Primeiros passos](getting-started.md) — instalar os crates e executar os primeiros exemplos.
- [Capacidades](capabilities.md) — a superfície completa de recursos e os limites conhecidos.
- [Versões e compatibilidade](migration.md) — política de versões e etapas de atualização.
- [Demo Web](web-demo.md) — prévia no navegador e comportamento de incorporação.
