---
title: Assistentes de IA e LLMs
description: "Pontos de entrada legíveis por máquina para grandes modelos de linguagem e assistentes de código com IA: llms.txt, Markdown completo, Markdown por página e o skill do KLineGP."
---

# Assistentes de IA e LLMs

Esta página reúne os pontos de entrada legíveis por máquina para grandes modelos de linguagem e assistentes de código com IA. Todos os artefatos são gerados a partir dos guias existentes e publicados com a mesma versão.

## Artefatos disponíveis

| Artefato | URL | Público |
|---|---|---|
| Índice | `https://pengwow.github.io/KLineGP/llms.txt` | LLMs e agentes web |
| Texto completo | `https://pengwow.github.io/KLineGP/llms-full.txt` | Modelos de contexto longo |
| Markdown por página | `https://pengwow.github.io/KLineGP/llms/getting-started.md` | Obtenção sob demanda |
| Skill | `https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md` | Assistentes de código na IDE |

## Para grandes modelos de linguagem

- Leia primeiro o índice <a href="../../llms.txt">llms.txt</a> e busque uma página de `llms/` somente quando necessário; use <a href="../../llms-full.txt">llms-full.txt</a> apenas com modelos de contexto longo.
- Na raiz do site é publicado um único conjunto comum em inglês, compartilhado por todas as páginas localizadas. Por exemplo, <a href="../../llms/getting-started.md">getting-started.md</a> é o mesmo arquivo para todos os idiomas.
- O índice segue a estrutura do llmstxt.org: título, resumo, links agrupados com descrições e uma seção Optional opcional.

```text
https://pengwow.github.io/KLineGP/llms.txt
https://pengwow.github.io/KLineGP/llms-full.txt
https://pengwow.github.io/KLineGP/llms/getting-started.md
```

## Para assistentes de código com IA

- A camada de comportamento do skill é <a href="../../ai/skills/klinegp/SKILL.md">SKILL.md</a>: condições de acionamento, lei de ferro, roteamento de tarefas, padrões mínimos, contraexemplos e etapas de verificação. A pasta `references/` contém 24 páginas técnicas em inglês para uso offline. É Markdown puro, sem scripts.
- Instalação: copie o diretório para a pasta skills do assistente (`~/.claude/skills/klinegp` ou no projeto `.claude/skills/klinegp`), ou baixe pelo caminho do site `ai/skills/klinegp`. Outros assistentes podem carregá-lo como regras do projeto ou skill.
- Dados de versão: SKILL.md e llms.txt derivam a versão exata do KLineGP do manifesto Cargo do workspace, e estas páginas acompanham essa versão. Os pins do toolchain continuam `gpui = "=0.3.0"` e Rust `1.101.0` (edition 2024).

```sh
mkdir -p ~/.claude/skills
cp -R docs/site/skills/klinegp ~/.claude/skills/klinegp
```

## Modelo de prompt

Copie o prompt abaixo em um chat ou assistente de código para que ele leia o índice ou o skill antes de escrever código:

```text
Before writing or changing any KLineGP code, read https://pengwow.github.io/KLineGP/llms.txt (or the local skill at skills/klinegp/SKILL.md and its references/). Do not invent KLineGP types, signatures or configuration fields; use only what those files document. KLineGP uses the version listed in SKILL.md and requires gpui = "=0.3.0" with Rust 1.101.0. After editing, run cargo check and the relevant tests, and report any remaining errors.
```

## Versão e limites de confiança

- A documentação e os artefatos gerados acompanham a versão do KLineGP declarada no manifesto Cargo e registrada no SKILL.md; as assinaturas de API seguem o docs.rs e as referências do skill. Para diferenças de versão, veja [Versões e compatibilidade](migration.md).
- Código gerado por IA deve ser verificado com `cargo check` e os testes relevantes antes de ser confiável.
- A documentação e a demonstração usam dados sintéticos determinísticos; o KLineGP não fornece feed de mercado real nem mecanismo de correspondência.

## Manutenção

- Os artefatos llms são gerados a partir do Markdown das páginas durante `docs:build`; as referências do skill são geradas por `npm --prefix docs/site run ai:sync`. Não edite os arquivos gerados à mão; após alterar um guia, execute a sincronização novamente e faça o commit do resultado.
