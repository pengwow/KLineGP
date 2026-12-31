---
title: Interação e atalhos
description: Interação com ponteiro, roda e teclado, vinculações padrão de atalhos, navegação por teclado de diálogos e barras de ferramentas, atalhos personalizados da aplicação e precedência de interação.
---

# Interação e atalhos

Esta página descreve como o gráfico responde depois que recebe foco: entrada de mouse, roda e teclado, as vinculações padrão de atalhos, como diálogos, menus e marcadores de eventos têm precedência e o que o host deve fornecer. O host controla a janela, o foco e a captura do ponteiro; o KLineGP não registra atalhos globais e trata a entrada apenas dentro dos limites do gráfico focado.

## Ponteiro e roda

- O botão esquerdo é usado para selecionar, posicionar e arrastar. No painel principal, o deslocamento só começa depois que o ponteiro se move mais de `DRAG_START_THRESHOLD_PX = 3.0` px lógicos, de modo que um clique não se torne arraste por acidente.
- O zoom pela roda usa `WHEEL_ZOOM_SENSITIVITY = 0.002`; o fator de zoom é exponencial em relação ao delta da roda.
- O movimento do ponteiro atualiza o cursor em cruz, que se encaixa em uma barra e emite `CrosshairChanged`.
- Clicar em uma entrada da legenda alterna a visibilidade dessa saída de indicador; a entrada de parâmetros da legenda abre o diálogo de parâmetros.
- Um separador de painel pode ser arrastado quando o pressionamento cai dentro da tolerância de acerto do separador; `resizing_divider()` informa o arraste ativo do separador.
- Posicionamento, seleção, arraste do objeto inteiro, edição de alças de âncora e comportamento de bloqueio/ocultação de Overlays são tratados em [Desenho e Overlays](overlays.md); hover e fixação por clique de marcadores, em [Marcadores de eventos](markers.md).
- O modificador primário da plataforma (Command no macOS, Control nas demais) mais clique alterna um Overlay na seleção sem arrastar; Shift+arrastar sobre a área de plotagem vazia desenha um marquee e seleciona objetos visíveis ao soltar; arrastar qualquer objeto selecionado e desbloqueado move o grupo junto.
- Enquanto uma edição de texto aguarda o writeback do modal do host, Escape a cancela, um clique fora a cancela e é consumido, a perda de foco mantém o estado de edição para que o modal do host possa confirmar ou cancelar, e outros gestos de ponteiro/roda/teclado são bloqueados; consulte [Desenho e Overlays](overlays.md).
- Clicar fora do menu agrupado expandido o recolhe; o painel de estilo, o diálogo de parâmetros e o menu agrupado expandido têm precedência sobre cliques no gráfico.
- `CandleBarClicked` é emitido para um clique esquerdo que atinge um candle do painel principal: o painel de preço principal deve estar visível, o pressionamento e a soltura devem atingir o mesmo slot de candle principal e o mesmo painel, e o ponteiro deve se mover no máximo `DRAG_START_THRESHOLD_PX` (3 px lógicos); desativar o zoom ou a rolagem não suprime a notificação de clique. Áreas vazias, eixos, legenda, ferramenta/sessão de Overlay ativa, bolhas de marcador, barra de ferramentas de Overlay, diálogo de parâmetros, popups do menu agrupado/painel de estilo, banner de nova tentativa, separador, marcador ativo e painel principal oculto não o emitem.
- O zoom pela roda e o deslocamento por arraste esquerdo emitem `ViewportAction` após os eventos de estado (após `VisibleRangeChanged`) quando mudam de fato o viewport. O zoom pela roda é `Zoom` no painel visível atingido pelo ponteiro; o arraste esquerdo é `Scroll` no painel onde o botão foi pressionado (recorre ao painel atingido se ausente). O teclado `Plus`/`Minus` emite `Zoom`; as setas esquerda/direita / `PageUp` / `PageDown` / `Home` / `End` emitem `Scroll` no primeiro painel visível do layout efetivo; `ViewportActionKind` é `{ Zoom, Scroll }`. Interruptores desativados e gestos sem efeito não emitem `ViewportAction`.
- Arrastar um separador de painel não emite nenhum `PanesChanged` durante o arraste; ao soltar, sair do mouse que termina o arraste ou perder o foco, emite primeiro `PanesChanged` somente se uma proporção mudou, e depois exatamente um `PaneDividerDragged` (`divider_index` corresponde a `resizing_divider()`). Soltar sem movimento emite somente `PaneDividerDragged`.

## Interruptores de zoom e rolagem em tempo de execução

`ChartConfig.zoom_enabled` e `ChartConfig.scroll_enabled` têm ambos o padrão `true` e controlam apenas gestos e ações de atalho do usuário:

- `zoom_enabled`: a roda do mouse e as ações `HotkeyAction::ZoomIn` / `ZoomOut`, incluindo vinculações personalizadas.
- `scroll_enabled`: a rolagem por arraste esquerdo, a navegação por teclado com setas / `PageUp` / `PageDown` / `Home` / `End` e as ações `HotkeyAction::Scroll*`, incluindo `ScrollToRealTime`.
- Quando um interruptor está desligado, a entrada correspondente não altera o viewport nem o acompanhamento automático e, sem sessão Overlay ativa, é retornada sem consumir. As chamadas programáticas `zoom_at_*`, `scroll_*` e `set_viewport` sempre funcionam. Desativar o zoom ou a rolagem desativa apenas os gestos correspondentes e não cancela as notificações `CandleBarClicked`.
- A prioridade do diálogo de parâmetros, da barra de ferramentas, do desenho e arraste de Overlays, dos marcadores e do arraste de divisórias permanece inalterada.
- Leia os valores atuais com `zoom_enabled()` / `scroll_enabled()` e altere-os com `set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)`. Os setters apenas gravam configuração: não repintam, não invalidam o cache de cena e não limpam o cursor em cruz, a seleção nem a ferramenta ativa; retornam `false` para um valor igual.

## Atalhos de teclado

Atalhos usam teclas normalizadas e um conjunto fixo de ações. A enumeração de teclas separa teclas nomeadas de caracteres imprimíveis para que nomes físicos de teclas nunca entrem na configuração.

### Teclas de atalho

| Variante de `HotkeyKey` | Tecla normalizada |
|---|---|
| `Character(char)` | Um único caractere ASCII imprimível; letras são convertidas para minúsculas. |
| `ArrowLeft` | Seta para a esquerda. |
| `ArrowRight` | Seta para a direita. |
| `ArrowUp` | Seta para cima. |
| `ArrowDown` | Seta para baixo. |
| `Home` | Home. |
| `End` | End. |
| `PageUp` | PageUp. |
| `PageDown` | PageDown. |
| `Plus` | `+` ou `=`. |
| `Minus` | `-` ou `_`. |
| `Escape` | Escape. |
| `Delete` | Delete. |
| `Backspace` | Backspace. |
| `Enter` | Enter ou Return. |
| `Tab` | Tab. |
| `Space` | Barra de espaço. |

### Ações de atalho

| Variante de `HotkeyAction` | Comportamento |
|---|---|
| `ScrollLeft` | Desloca um pequeno passo para a esquerda (padrão Esquerda). |
| `ScrollRight` | Desloca um pequeno passo para a direita (padrão Direita). |
| `ScrollPageUp` | Desloca uma página para a esquerda (padrão PageUp). |
| `ScrollPageDown` | Desloca uma página para a direita (padrão PageDown). |
| `ScrollToStart` | Salta para a posição permitida mais à esquerda (padrão Home). |
| `ScrollToEnd` | Salta para a posição mais à direita de acompanhamento automático (padrão End). |
| `ScrollToRealTime` | Volta à posição mais recente e reativa o acompanhamento automático. |
| `ZoomIn` | Aproxima o zoom ao redor do centro da área de plotagem (padrão `+`/`=`). |
| `ZoomOut` | Afasta o zoom ao redor do centro da área de plotagem (padrão `-`/`_`). |
| `Cancel` | Cancela a interação atual ou limpa o cursor em cruz (padrão Escape). |
| `DeleteSelectedOverlay` | Ação legada: exclui o Overlay selecionado primário quando não está bloqueado. Mantida para código existente do host; sem vinculação padrão na 0.7.0. |
| `CopySelectedOverlays` | Copia todos os Overlays selecionados para o clipboard da visualização (padrão primário da plataforma+C). |
| `CutSelectedOverlays` | Copia e exclui atomicamente todos os Overlays selecionados desbloqueados; uma seleção mista com bloqueados é rejeitada (padrão primário da plataforma+X). |
| `PasteOverlays` | Cola o clipboard da visualização com a regra `PasteOffset::Auto` (padrão primário da plataforma+V). |
| `DuplicateSelectedOverlays` | Duplica a seleção com um deslocamento de tempo fixo (padrão primário da plataforma+D). |
| `SelectAllOverlays` | Seleciona todos os Overlays visíveis (padrão primário da plataforma+A). |
| `DeleteSelectedOverlays` | Exclui todos os Overlays selecionados desbloqueados como uma única entrada de histórico (padrão Delete e Backspace). |
| `ToggleTheme` | Alterna entre os temas base escuro e claro mantendo as sobrescritas. |
| `PreviousMarker` | Seleciona o marcador de eventos navegável anterior (ordem de tempo da âncora, com envoltura); padrão `[`. Consome a tecla somente quando existe um alvo. |
| `NextMarker` | Seleciona o próximo marcador de eventos navegável (ordem de tempo da âncora, com envoltura); padrão `]`. Consome a tecla somente quando existe um alvo. |
| `Suppress` | Engole a tecla sem executar nenhuma ação. |

### Vinculações padrão

Com as teclas integradas ativadas e sem vinculações personalizadas, o gráfico mapeia as teclas assim:

| Tecla | Ação padrão |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus` (`+`/`=`) | `ZoomIn` |
| `Minus` (`-`/`_`) | `ZoomOut` |
| `Escape` | `Cancel`: cancela a interação, fecha menus e diálogos e limpa o cursor em cruz. |
| Primário da plataforma+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`. O modificador primário da plataforma é Command no macOS e Control nas demais. |
| `Delete` / `Backspace` | `DeleteSelectedOverlays`: remove todos os Overlays selecionados desbloqueados em uma única entrada de histórico; seleções bloqueadas são preservadas. |
| `[` | `PreviousMarker`: seleciona o marcador posicionado anterior que tem um cartão de detalhe. |
| `]` | `NextMarker`: seleciona o próximo marcador posicionado que tem um cartão de detalhe. |

`ScrollToRealTime` e `ToggleTheme` não têm atalho padrão; associe-os a teclas por `with_binding`. Não há vinculações padrão de Desfazer/Refazer; hosts chamam as APIs `undo`/`redo` da visualização. Os padrões de edição da plataforma e os padrões de marcadores `[`/`]` são resolvidos como uma camada padrão implícita separada exposta por `HotkeyBindings::default_bindings()`: `default_action_for(key, modifiers)` a consulta (retornando `None` quando `builtin_enabled` é false) e a lista explícita `bindings()` permanece vazia. A ordem de resolução é `with_binding` explícito → `with_custom_binding` da aplicação → a camada padrão (teclas de edição da plataforma e navegação de marcadores `[`/`]`) enquanto `builtin_enabled` é true → navegação central integrada quando `builtin_enabled` é true; `HotkeyBindings::with_builtin_enabled(false)` também desativa os padrões implícitos (aplique as vinculações devolvidas por `set_hotkeys` ou passe-as por `ChartConfig.hotkeys`), mas um `with_binding` explícito para `[` ou `]` ainda funciona porque é verificado primeiro.
- O deslocamento por teclado move `KEYBOARD_PAN_FRACTION = 0.1` da largura da área de plotagem por passo, e o zoom por teclado multiplica ou divide por `KEYBOARD_ZOOM_FACTOR = 1.2`; ambas são constantes da máquina de estados do núcleo.

### Vinculações personalizadas e substituição em tempo de execução

- Uma vinculação combina uma `HotkeyKey`, um valor `Modifiers` e uma `HotkeyAction`; `HotkeyBinding::new(key, modifiers, action)` a constrói. A correspondência exige que todos os cinco sinalizadores de modificador (`control`, `alt`, `shift`, `platform`, `function`) coincidam exatamente.
`HotkeyBindings::new()` gera a configuração padrão. `with_binding` (vinculação de substituição de ação integrada) mapeia `key + modifiers` para um `HotkeyAction` integrado; `custom_bindings()` devolve as vinculações de ações personalizadas da aplicação adicionadas com `with_custom_binding`, e `custom_action_for(key, modifiers)` procura o último `id` personalizado correspondente (last-wins: acrescentar de novo o mesmo `key + modifiers` substitui a entrada anterior).
- `ChartConfig.hotkeys` define as vinculações iniciais; `hotkeys()` lê o valor atual e `set_hotkeys(hotkeys) -> bool` o substitui em tempo de execução, retornando `false` para um valor igual.
Quando uma tecla é tratada no gráfico, a ordem de resolução é: checagem de foco do gráfico → edição por teclado do diálogo modal de parâmetros / entrada hex do painel de estilo / navegação por teclado do menu da barra de ferramentas agrupada / Escape dos detalhes do marcador (quando um marcador está ativo) → associações explícitas `with_binding` (`action_for` → `execute_hotkey_action`) → associações `with_custom_binding` (last-wins) → vinculações padrão consultadas por `default_action_for` (teclas de edição da plataforma, navegação de marcadores `[`/`]`, somente enquanto `builtin_enabled` é true) → navegação integrada de setas, zoom e Escape controlada por `builtin_enabled`. `HotkeyBindings::with_builtin_enabled(false)` desliga a camada padrão e a navegação central integrada (`builtin_enabled` lê essa chave) sem desligar associações explícitas ou personalizadas, que são checadas antes dessa chave; aplique as vinculações por `set_hotkeys` ou `ChartConfig.hotkeys`.

```rust
use klinegp_core::Modifiers;
use klinegp_gpui::{HotkeyAction, ChartConfig, HotkeyBindings, HotkeyKey};

// All five Modifiers flags must match exactly; this binding presses only Shift.
let shift = Modifiers {
    shift: true,
    ..Modifiers::default()
};

let hotkeys = HotkeyBindings::new()
    .with_binding(HotkeyKey::Character('l'), shift, HotkeyAction::ScrollLeft)
    .with_binding(HotkeyKey::Character('t'), Modifiers::default(), HotkeyAction::ToggleTheme)
    .with_builtin_enabled(true);

let config = ChartConfig {
    hotkeys: hotkeys.clone(),
    ..ChartConfig::default()
};

// Replace at runtime: returns false when the value is equal.
let changed = view.set_hotkeys(config.hotkeys.clone());
```

### Atalhos personalizados da aplicação

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }` (deriva `Clone, Debug, PartialEq, Eq`); `CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>` exige id UTF-8 não em branco com até 128 bytes (`id` guarda a string de id da ação da aplicação, até 128 bytes UTF-8). A validação devolve `HotkeyBindingError` (enum de erro `thiserror`: `EmptyId` para ids vazios ou só com espaços, `IdTooLong` para mais de 128 bytes).
- `HotkeyBindings::with_custom_binding(binding) -> Self` acrescenta uma vinculação (estilo builder), `custom_bindings() -> &[CustomHotkeyBinding]` as lista na ordem de inserção e `custom_action_for(key, modifiers) -> Option<&SmolStr>` devolve o id correspondente. Para substituir em vez de acrescentar, construa um `HotkeyBindings` novo ou recrie a partir de `custom_bindings()`. Não confunda `with_binding(key, modifiers, action)` (substitui um `HotkeyAction` integrado) com `with_custom_binding(binding)` (associa um id de ação da aplicação emitido como evento).
- As vinculações personalizadas continuam funcionando quando `with_builtin_enabled(false)` desliga a navegação integrada, porque são executadas antes da chave integrada. Uma vinculação personalizada correspondente sempre consome a tecla (`stop_propagation`), mesmo quando o host não registrou nenhum listener de eventos: nunca entra em pânico e não move o viewport. Ao corresponder, despacha a variante autônoma `ChartEvent::CustomHotkey { id: SmolStr }` para callbacks de `subscribe_chart_events` e implementações de `ChartEventListener`; não altera o instantâneo do estado do gráfico nem entra no lote de comparação de estado. `klinegp` e `klinegp-gpui` reexportam `SmolStr`, `CustomHotkeyBinding` e `HotkeyBindingError`.

```rust
use klinegp::{ChartEvent, CustomHotkeyBinding, HotkeyKey, SmolStr};
use klinegp_core::Modifiers;

let binding = CustomHotkeyBinding::new(
    "order.cancel_all",
    HotkeyKey::Character('k'),
    Modifiers { control: true, ..Modifiers::default() },
).expect("1..=128 byte non-blank id");
let action_id: &SmolStr = &binding.id;

let hotkeys = view.hotkeys().clone()
    .with_custom_binding(binding)
    .with_builtin_enabled(false); // custom bindings still fire
view.set_hotkeys(hotkeys); // returns false if equal to current

let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::CustomHotkey { id } = event {
        println!("custom hotkey action: {id}");
    }
});
// Later: view.unsubscribe_chart_events(subscription);
let _ = action_id;
```

### Navegação de marcadores por teclado

- `HotkeyAction::PreviousMarker` (padrão `[`) e `HotkeyAction::NextMarker` (padrão `]`) percorrem os marcadores que estão posicionados no layout da cena mais recente **e** carregam um `MarkerDetail`. Todas as formas posicionadas (`Bubble`, `Dot`, `Flag`) e todos os painéis participam; marcadores não posicionados, ignorados, fora da tela ou sem detalhe não são candidatos.
- Os candidatos são ordenados por tempo da âncora (`time_ms`) de forma ascendente; empates mantêm a ordem da lista do host. Ordem de painel, forma e ordem de layout não afetam a ordem de navegação. A navegação dá a volta em ambas as extremidades; com um único candidato, ambas as direções o selecionam.
- Quando `active_marker` está no conjunto de candidatos, Próximo seleciona a entrada seguinte e Anterior a anterior. Sem marcador ativo, ou quando o id ativo está obsoleto ou não está no conjunto, Próximo seleciona a primeira entrada e Anterior a última.
- Selecionar define `active_marker = Some(id)`, limpa `hovered_marker`, incrementa a revisão da UI (a chave do cache de cena muda, então a próxima pré-pintura reconstrói) e solicita uma repintura, depois emite exatamente um `MarkerInteractionChanged` pelo caminho existente de eventos de marcadores. Não grava o histórico de Overlays nem altera o viewport, Overlays, ferramenta ativa, tema ou lista de marcadores.
- Sem cena, sem candidato posicionado ou sem marcador com detalhe, a ação retorna `false` e a tecla não é consumida, então o tratamento normal continua. O diálogo de parâmetros e a entrada hexadecimal do painel de estilo consomem a entrada de teclado antes dos atalhos, então `[`/`]` não navegam enquanto estiverem ativos; com o menu da barra de ferramentas agrupada expandido, `[`/`]` ainda navegam (selecionando um marcador), mas o cartão fixado permanece oculto (`marker_cards_allowed` é false enquanto o diálogo de parâmetros, o menu agrupado ou o painel de estilo estiverem abertos). Os cartões fixados seguem as regras existentes de `marker_cards_allowed` e cessão de entrada, e o marcador ativo permanece selecionado quando os cartões estão ocultos.
- As vinculações padrão de `[`/`]` ficam na camada implícita de vinculações padrão: `default_action_for` as retorna quando `builtin_enabled` é true, `HotkeyBindings::with_builtin_enabled(false)` as desativa (aplicadas por `set_hotkeys` ou `ChartConfig.hotkeys`), e um `with_binding` explícito para a mesma tecla (por exemplo, remapear `]` para `PreviousMarker`) substitui o padrão e continua funcionando quando os padrões integrados estão desativados. Não há API programática de abrir/selecionar marcador; configure teclas por `HotkeyBindings::with_binding` ou envie um evento de tecla do GPUI. Hosts da TUI não implementam esta navegação (veja [Terminal TUI](terminal.md)).

## Diálogos, menus e teclado da barra de ferramentas agrupada

- A edição do diálogo de parâmetros tem precedência sobre os atalhos. Enquanto o diálogo está aberto, aceita entrada digitada, incluindo um sinal de menos inicial em um campo vazio para indicadores personalizados, e suporta confirmar, cancelar e exibir erros.
- Quando o menu agrupado da barra de ferramentas está expandido e o contêiner do gráfico tem foco, as setas sem modificador, `Home`/`End` ou `Tab`/`Shift+Tab` percorrem o destaque pendente dentro do menu sem mover o foco para fora do contêiner do gráfico; `Enter`/`Space` confirmam a ferramenta destacada, `Escape` recolhe o menu, e `Enter`/`Space` sem destaque não confirma nada.
- Clicar com o mouse em um botão de grupo ou item de menu devolve o foco ao contêiner do gráfico para que a operação por teclado continue imediatamente.
- Enquanto o menu está expandido, passar o mouse sobre outro botão de grupo troca o menu; o primeiro clique após a troca por hover o fixa como uma expansão normal e um segundo clique o recolhe. Quando o menu está fechado, o hover não o expande.

## Precedência de interação, foco e acessibilidade

- A interação com marcadores de eventos cede à ferramenta de desenho ativa, a objetos ou alças de Overlay, a uma sessão de desenho ou arraste ativa, ao arraste de separador, ao diálogo de parâmetros, ao painel de estilo e ao menu agrupado expandido.
- Perder o foco (`FocusLost`) encerra um arraste de separador e limpa o estado de diálogos e menus, além de qualquer sessão de ponteiro em andamento.
- A saída do ponteiro limpa o cursor em cruz e o estado de hover e reinicia os transitórios de interação em andamento; um detalhe de marcador fixado permanece aberto, e um arraste com o botão esquerdo pressionado não envia `Leave`.
- `Tab` pode focar o gráfico; `accessibility_summary() -> SharedString` retorna um resumo localizado de símbolo, período, contagem de barras, contagem de Overlays, seleção, ferramenta ativa e tema; o mapeamento de ações de teclado se aplica apenas enquanto o gráfico tem foco.

## Vinculação de visualizações (`ChartLinkGroup`)

`ChartLinkGroup` é um handle compartilhado criado pelo host, exclusivo do GPUI, que espelha a **janela de tempo visível** e o cursor em cruz do **painel principal** (`PaneId(0)`) entre as entidades `KLineChartView` membros. Não adiciona dependências nem estado global.

- **API:** `ChartLinkGroup::new()` cria um grupo vazio, `member_count()` informa seus membros vivos (podando visualizações liberadas de forma preguiçosa), e `Default` fornece um grupo vazio. O handle é `Clone` e todo clone compartilha uma tabela de membresia; é `!Send`/`!Sync` (`Rc<RefCell<...>>`) e só deve ser usado na thread principal do GPUI. As visualizações expõem `link_group() -> Option<&ChartLinkGroup>` e `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. `klinegp-gpui` define o tipo e `klinegp` o reexporta.
- **Membresia:** o grupo armazena apenas membros `WeakEntity<KLineChartView>`, então nunca estende o tempo de vida de uma visualização; membros liberados são removidos de forma preguiçosa na próxima operação de membresia ou sincronização. Não há registro global: o host cria o grupo e distribui clones. Passar o mesmo grupo compartilhado retorna `false`; passar um grupo diferente desregistra a visualização do grupo antigo e a registra no novo; `None` sai do grupo atual. Entrar/trocar/sair é passivo — não copia imediatamente o viewport ou o cursor em cruz (a janela atual se torna a linha de base), não notifica e não altera `ChartState` nem o cache de cena. O grupo não faz parte de nenhuma carga de `ChartEvent`, não é serializado e não é armazenado nos instantâneos do workspace.
- **Escopo:** apenas a janela de tempo visível e o cursor em cruz do painel principal são vinculados. Outros painéis, objetos Overlay, lista/hover/ativo/cartões de detalhe de marcadores, seleção, ferramenta ativa, histórico, tema, indicadores e idioma não são vinculados. O KLineGP não implementa `ChartLinkGroup` para a TUI.
- **Disparadores:** qualquer mudança **local** na janela de tempo visível ou no cursor em cruz do painel principal é transmitida aos outros membros depois que a visualização local atualiza seu estado e despacha seus próprios eventos. Isso inclui gestos de ponteiro/roda, `set_viewport`, APIs de rolagem/zoom, atualizações de dados e tempo real, mudanças de tamanho da janela ou layout que alterem a largura da área de plotagem do painel principal, maximização/restauração de painel, alternância de eixo de preços compacto e realocações automáticas de acompanhamento automático. Apenas uma mudança real de instantâneo é transmitida; uma janela/cursor em cruz inalterado não. Visualizações fora de um grupo não são afetadas.
- **Mapeamento da janela de tempo:** as bordas esquerda/direita da área de plotagem do painel principal de origem são mapeadas por `x_to_index` para índices contínuos e por `Series::float_index_to_time` da origem para `[t_left, t_right]` (finitos com `t_right > t_left`, caso contrário a rodada é ignorada). O alvo mapeia esses tempos por seu próprio `Series::time_to_float_index` para `j_left`/`j_right` (finitos, `j_right > j_left`); então `bar_width = target_plot.width / (j_right - j_left)` e `right = j_right`, mantendo o próprio `right_padding_ratio` do alvo. Se o `bar_width` convertido for não finito ou estiver fora de `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`, esse membro é ignorado por completo — os valores não são fixados em uma visualização distorcida. Caso contrário, o alvo aplica o mesmo cálculo `clamp_viewport`/`is_auto_follow` de uma mudança normal de viewport pelo caminho interno de aplicação vinculada (não pelo caminho público de transmissão de `set_viewport`); não copia o sinalizador de acompanhamento automático da origem, e quando os dados do alvo são mais curtos que a janela da origem aceita seu próprio resultado limitado.
- **Mapeamento do cursor em cruz:** o timestamp `ts` da barra do cursor em cruz da origem é localizado no alvo pela **barra que o contém**: o maior índice `i` com `ts_i <= t` (então `t` fica em `[ts_i, ts_{i+1})`, ou no/posterior à última barra). Se `t` estiver antes da primeira barra do alvo ou o alvo estiver vazio, o cursor em cruz do alvo é limpo. O centro da barra do alvo deve ficar dentro da área de plotagem principal do alvo sob o viewport aplicado; caso contrário, o cursor em cruz do alvo é limpo para que nenhum cursor em cruz obsoleto permaneça. A coordenada y é `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height`; um resultado não finito limpa o cursor em cruz do alvo. Um cursor em cruz de origem `None` (saída do ponteiro, perda de foco, Escape, limpeza manual) limpa o cursor em cruz de todos os membros. Apenas o estado alvo alterado é aplicado.
- **Aplicação e eventos:** os pares aplicam apenas o estado alterado por sua entrada vinculada interna e seguem o caminho normal `cx.notify()` + `ChartState`, emitindo seus próprios eventos `VisibleRangeChanged`/`CrosshairChanged` existentes uma vez por tipo alterado (uma rodada que altera ambos se funde em um lote de estado, `VisibleRangeChanged` antes de `CrosshairChanged`). A aplicação vinculada nunca emite `ViewportAction` e nunca retransmite para a origem; os próprios eventos da origem são despachados uma vez, antes de os pares serem atualizados. As variantes de `ChartEvent` não mudam (ainda 16). Callbacks de listener continuam transmissões síncronas, então eventos de pares podem ser despachados durante a operação da origem; callbacks não devem modificar de forma síncrona a mesma visualização (regra existente).
- **Sem laço de realimentação:** o grupo carrega uma guarda `syncing` mantida durante a rodada (RAII, redefinida mesmo em desenrolar). Enquanto ativa, requisições de transmissão de membros sendo sincronizados são ignoradas; antes de atualizar os pares, o grupo tira instantâneos de seus membros fracos e libera o empréstimo interno, de modo que um caminho de par que consulta a membresia não pode reentrar no `RefCell`. Cada membro é aplicado no máximo uma vez por rodada.
- **Falhas e anexação:** um alvo inválido, uma visualização liberada durante a rodada, uma área de plotagem efetiva do painel principal ausente, um `Series` alvo vazio ou uma tradução de tempo/índice mal-sucedida ignoram esse membro sem erro e sem interromper os outros membros. Quando a tradução do viewport falha, o membro é ignorado pela rodada inteira — incluindo não limpar um cursor em cruz obsoleto nessa rodada. Uma origem sem área de plotagem válida do painel principal não transmite. Anexar a um grupo é passivo, então entrar nunca copia um viewport ou cursor em cruz existente.

## Toque e telas estreitas

- Abaixo de 960 px ou com um ponteiro grosso, o terminal da página inicial da documentação e a visualização incorporada alternam para o layout de toque, e os controles do host (reproduzir/pausar, tema, período, velocidade, redefinir) controlam o iframe incorporado; a Demo completa em si não tem layout de toque.
- O iframe mantém um viewport lógico fixo de 1280×596 e escala proporcionalmente, de modo que toques não operam diretamente o gráfico dentro do quadro.
- A interação direta com o gráfico exige a Demo completa; consulte [Demo Web](web-demo.md).

## Limites

- `with_binding` mapeia teclas só para as variantes predefinidas de `HotkeyAction`. `with_custom_binding` não executa um callback no gráfico nem altera o estado do gráfico; emite `ChartEvent::CustomHotkey` para os listeners do host, e o host realiza a ação. Também não há registro de sequências arbitrárias de teclas nem de atalhos globais do sistema operacional.
- A navegação de marcadores por teclado apenas seleciona um marcador ativo entre marcadores posicionados e com detalhe; não tem API programática de abertura, foco com Tab nem semântica de acessibilidade por marcador.
- `ChartLinkGroup` vincula apenas a janela de tempo e o cursor em cruz do painel principal de visualizações GPUI em um processo: não sincroniza outros painéis, Overlays, marcadores, seleção, ferramentas, temas, indicadores ou histórico, não tem suporte entre janelas/processos, nem registro global, e a TUI não o implementa. Anexar é passivo e traduções falhas ignoram o membro em vez de fixá-lo em um estado distorcido.
- Os modificadores devem coincidir exatamente; não há correspondência parcial ou por prefixo.
- A barra de ferramentas agrupada não tem grupos personalizados, reordenação nem busca.
- Não há armadilha de foco de teclado programática que percorra cada controle um por um.
- A interação de toque e telas estreitas é fornecida apenas pelos hosts de visualização prévia, não pela própria visualização do gráfico.
- As vinculações padrão de edição não são devolvidas por `bindings()`; não substituem vinculações explícitas ou personalizadas, e a ação mais antiga `DeleteSelectedOverlay` não tem tecla padrão na 0.7.0.
- Não há editor de texto embutido nem caminho de entrada por IME; a edição de texto é entregue pelas APIs modais de solicitação/writeback do host (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`).

## Relacionado

- [Configuração e layout](api-config.md) — `ChartConfig.hotkeys` e outros campos de configuração da visualização.
- [Desenho e Overlays](overlays.md) — desenho, seleção, arraste e controles da barra de ferramentas.
- [Marcadores de eventos](markers.md) — hover, fixação e fechamento com Escape de marcadores.
- [Demo Web](web-demo.md) — o layout de toque e os controles do host da visualização incorporada.
- [Eventos](events.md) — `CrosshairChanged` e os outros eventos do gráfico.
