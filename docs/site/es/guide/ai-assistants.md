---
title: Asistentes de IA y LLM
description: "Puntos de entrada legibles por máquina para grandes modelos de lenguaje y asistentes de código con IA: llms.txt, Markdown completo, Markdown por página y el skill de KLineGP."
---

# Asistentes de IA y LLM

Esta página reúne los puntos de entrada legibles por máquina para grandes modelos de lenguaje y asistentes de código con IA. Todos los artefactos se generan a partir de las guías existentes y se publican con la misma versión.

## Artefactos disponibles

| Artefacto | URL | Público |
|---|---|---|
| Índice | `https://pengwow.github.io/KLineGP/llms.txt` | LLM y agentes web |
| Texto completo | `https://pengwow.github.io/KLineGP/llms-full.txt` | Modelos de contexto largo |
| Markdown por página | `https://pengwow.github.io/KLineGP/llms/getting-started.md` | Obtención bajo demanda |
| Skill | `https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md` | Asistentes de código en el IDE |

## Para modelos de lenguaje grandes

- Lee primero el índice <a href="../../llms.txt">llms.txt</a> y obtén una página de `llms/` solo cuando sea necesario; usa <a href="../../llms-full.txt">llms-full.txt</a> solo con modelos de contexto largo.
- En la raíz del sitio se publica un único conjunto común en inglés, compartido por todas las páginas localizadas. Por ejemplo, <a href="../../llms/getting-started.md">getting-started.md</a> es el mismo archivo para todos los idiomas.
- El índice sigue la estructura de llmstxt.org: título, resumen, enlaces agrupados con descripciones y una sección Optional opcional.

```text
https://pengwow.github.io/KLineGP/llms.txt
https://pengwow.github.io/KLineGP/llms-full.txt
https://pengwow.github.io/KLineGP/llms/getting-started.md
```

## Para asistentes de código con IA

- La capa de comportamiento del skill es <a href="../../ai/skills/klinegp/SKILL.md">SKILL.md</a>: condiciones de activación, ley de hierro, enrutamiento de tareas, patrones mínimos, contraejemplos y pasos de verificación. La carpeta `references/` contiene 24 páginas técnicas en inglés para uso sin conexión. Es Markdown puro, sin scripts.
- Instalación: copia el directorio en la carpeta skills del asistente (`~/.claude/skills/klinegp` o en el proyecto `.claude/skills/klinegp`), o descárgalo desde la ruta del sitio `ai/skills/klinegp`. Otros asistentes pueden cargarlo como reglas del proyecto o skill.
- Datos de versión: SKILL.md y llms.txt derivan la versión exacta de KLineGP del manifiesto Cargo del workspace, y estas páginas siguen esa versión. Las versiones fijadas del conjunto de herramientas siguen siendo `gpui = "=0.3.0"` y Rust `1.100.0` (edition 2024).

```sh
mkdir -p ~/.claude/skills
cp -R docs/site/skills/klinegp ~/.claude/skills/klinegp
```

## Plantilla de prompt

Copia el prompt siguiente en un chat o asistente de código para que lea el índice o el skill antes de escribir código:

```text
Before writing or changing any KLineGP code, read https://pengwow.github.io/KLineGP/llms.txt (or the local skill at skills/klinegp/SKILL.md and its references/). Do not invent KLineGP types, signatures or configuration fields; use only what those files document. KLineGP uses the version listed in SKILL.md and requires gpui = "=0.3.0" with Rust 1.100.0. After editing, run cargo check and the relevant tests, and report any remaining errors.
```

## Versión y límites de confianza

- La documentación y los artefactos generados siguen la versión de KLineGP declarada en el manifiesto Cargo y registrada en SKILL.md; las firmas de API se rigen por docs.rs y las referencias del skill. Para diferencias de versión, consulta [Versiones y compatibilidad](migration.md).
- El código generado por IA debe verificarse con `cargo check` y las pruebas correspondientes antes de darlo por bueno.
- La documentación y la demo usan datos sintéticos deterministas; KLineGP no ofrece fuentes de mercado reales ni un motor de emparejamiento.

## Mantenimiento

- Los artefactos llms se generan a partir del Markdown de las páginas durante `docs:build`; las referencias del skill se generan con `npm --prefix docs/site run ai:sync`. No edites a mano los archivos generados; tras cambiar una guía, vuelve a ejecutar la sincronización y confirma el resultado.
