---
title: Demo Web
description: Explore a Demo Web do KLineGP e os controles do terminal da página inicial para a prévia incorporada.
---

# Demo Web

A Demo completa está em `/KLineGP/preview-web/`: uma prévia estática, baseada no navegador, construída com o mesmo código de gráficos Rust/GPUI da biblioteca. Abra a <a href="../../preview-web/" target="_blank" rel="noopener">Demo Web completa</a> em uma nova aba ou inicie-a pelo terminal da página inicial para uma sessão guiada e incorporada.

## O que você pode explorar

- **Um gráfico Rust/GPUI de quatro painéis** — interaja com o gráfico principal e seus painéis de indicadores, desloque a visualização, aplique zoom e use as ferramentas de desenho do gráfico.
- **Nove períodos e vários símbolos sintéticos** — alterne entre `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` e `1M`, e entre os símbolos sintéticos `KLINE-DEMO`, `ALPHA` e `BETA`.
- **Indicadores, incluindo o indicador CHANNEL em Rust de tempo de compilação** — escolha entre MA, EMA, BOLL, VOL, MACD, RSI, KDJ, WR e `CHANNEL`; o indicador CHANNEL é definido em Rust e compilado na prévia.
- **Reprodução de ticks e linha do último preço** — reproduza ticks sintéticos a 1×, 4× ou 16× e veja a linha do último preço acompanhar o último fechamento.
- **Livro de ofertas sintético e negociações recentes** — acompanhe o livro de ofertas simulado e as negociações recentes ao lado do gráfico.
- **Marcadores de eventos sintéticos de exemplo** — a área de trabalho de gráfico único exibe marcadores de exemplo de propriedade do host, rotulados como "Marcadores de exemplo · não são sinais de estratégia". Passe o mouse sobre um balão para ver um cartão de resumo ou clique nele para fixar o cartão de detalhes; são ilustrações sintéticas, não sinais de estratégia.
- **Demos 0.4 de extensão e estilo** — monte o catálogo compartilhado de indicadores (`CHANNEL` e o canal em degraus/faixa STEPBAND), reestilize as saídas do STEPBAND, experimente o painel de estilo v2 com cores hex personalizadas, salve e recarregue desenhos (incluindo o caminho de atualização v1), use atalhos personalizados (`b` / `Ctrl+L`) para alternar estilos ou limpar desenhos desbloqueados, e veja a formatação de números grandes do host e a exportação de instantâneos de indicadores.
- **Controles e visualizações** — alterne o tema, exporte o canvas atual como PNG, entre em tela cheia, altere o idioma e abra a visualização Matrix separada para observar o desempenho no navegador.

## Requisitos e dados

A Demo foi projetada para navegadores de desktop e exige WebGPU ou WebGL2. Todos os dados de mercado são dados sintéticos determinísticos gerados para a prévia: não são uma fonte real de dados de mercado nem um mecanismo real de correspondência de ordens. A página não precisa de backend nem de chave de API.

## Controles do terminal da página inicial

Na página inicial, o terminal controla uma cópia incorporada da Demo. O painel de controle usa as seguintes legendas (em português / em inglês).

| Controle | O que faz |
| --- | --- |
| ENERGIA / POWER | Carrega a prévia incorporada, cancela uma inicialização pendente ou desliga o terminal; ao ligá-lo novamente, uma nova sessão é aberta. |
| REPRODUZIR/PAUSAR / PLAY/PAUSE | Define o destino de reprodução do aplicativo incorporado. |
| TEMA / THEME | Alterna somente a prévia entre o tema escuro e o claro; não altera o tema da documentação. |
| PERÍODO / TIME | Percorre 1m, 5m, 15m, 30m, 1h, 4h, 1d, 1w e 1M. Alterar o período mantém o estado atual de reprodução. |
| VELOCIDADE / SPEED | Percorre 1×, 4× e 16× e mantém o estado atual de reprodução. |
| REINICIAR / RESET | Reinicia os dados mantendo o estado atual de reprodução, o período, a velocidade e o tema. |
| DEMO COMPLETA / FULL DEMO | Abre a Demo completa e não incorporada em uma nova aba. |

As leituras vêm do aplicativo incorporado real, não de suposições otimistas locais, e cada comando aguarda confirmação antes que os controles ao vivo se estabilizem. Se a inicialização ou um comando expirar, o terminal exibe o erro localizado "Prévia indisponível" com as ações **Tentar novamente** e **Abrir demo completa** (em inglês: "Preview unavailable", **Retry**, **Open full demo**).

## Telas estreitas e alternativas

Em larguras abaixo de 960 px, ou com ponteiro grosseiro, a página inicial usa um layout de toque. Ela mantém o pôster até que o botão "Iniciar prévia ao vivo" seja pressionado e, em seguida, carrega a prévia incorporada sob demanda; os controles grandes do host abaixo da tela cuidam de reproduzir/pausar, tema, período, velocidade e reinício. O iframe mantém seu tamanho lógico fixo de 1280 × 596 e é escalado para caber, de modo que a entrada por toque não opera o gráfico dentro do quadro. Abra a Demo completa para interagir diretamente com o gráfico.

Dispositivos desktop com 960 px ou mais e ponteiro fino mantêm o painel de controle desktop e a interação direta com o iframe. A página continua funcionando sem JavaScript: exibe o pôster e um link direto para a Demo completa, e nunca cria um iframe. Larguras de 960 a 1180 px permanecem em uma coluna; desktops mais largos usam duas colunas.

## URL incorporada

A página inicial incorpora a prévia em `/preview-web/?embed=1&lang=en|zh` (`en` para o site em inglês, `zh` para chinês), enquanto a Demo completa permanece em `/preview-web/`. A URL incorporada oculta o cabeçalho da prévia e força a visualização de gráfico. Para etapas de compilação, comportamento de incorporação e detalhes do protocolo, consulte o [Guia da prévia Web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) para mantenedores.
