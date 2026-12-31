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
klinegp = "0.7.0"
gpui = "=0.3.0"
```

**Relacionado:** [Primeiros passos](getting-started.md), [Versões e compatibilidade](migration.md).

### Qual versão devo usar?

Use a versão mais recente publicada no crates.io; a versão no trecho de instalação acima é a versão atual e a base desta documentação. Ela inclui recursos do 0.4 como o catálogo compartilhado de indicadores com saídas `Step`/`Band`, sobrescritas de estilo por saída, captura de `IndicatorSnapshot`, estilos de Overlay RGBA personalizados e pontilhados com entrada hex, remoção em lote de Overlays, atalhos personalizados e `format_big_number`, além de recursos do 0.3 como assinaturas em tempo real (`DataLoader::subscribe` e `push_bar`), períodos em segundos e personalizados com `SymbolMeta`, painéis de indicadores em tempo de execução e remoção de um Overlay por id. As mudanças de versão estão listadas em [Versões e compatibilidade](migration.md) e no CHANGELOG do repositório.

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

Apenas deslocamentos UTC fixos são suportados. Configure `TimeZoneOffset` com `DisplayOptions.timezone` e ative `show_timezone_suffix` quando o tooltip deve mostrar o rótulo; o deslocamento aceita `-840..=840` minutos e rejeita zonas IANA ou horário de verão. Os timestamps dos dados são sempre em milissegundos UTC.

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

Chame `replace_markers` primeiro. O timestamp de uma âncora `Bar` deve corresponder exatamente a uma barra da série atual; um `Point` fora da área de plotagem, um balão mais largo que a área de plotagem ou um agrupamento denso sem espaço disponível é ignorado apenas no quadro atual. Os marcadores são desenhados apenas no painel de preços principal, e apenas marcadores com um `MarkerDetail` são interativos. O hover e o clique cedem enquanto uma ferramenta de desenho, um Overlay, uma sessão de arraste, um diálogo ou um menu expandido estiver ativo, e os marcadores não são escritos em `overlay_store`.

**Relacionado:** [Marcadores de eventos](markers.md), [Eventos](events.md).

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
