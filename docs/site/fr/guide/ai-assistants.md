---
title: Assistants IA et LLM
description: "Points d'entrée lisibles par machine pour les grands modèles de langage et les assistants de code IA : llms.txt, Markdown complet, Markdown par page et le skill KLineGP."
---

# Assistants IA et LLM

Cette page répertorie les points d'entrée lisibles par machine pour les grands modèles de langage et les assistants de code IA. Tous les artefacts sont générés à partir des guides existants et publiés avec la même version.

## Artefacts disponibles

| Artefact | URL | Public |
|---|---|---|
| Index | `https://pengwow.github.io/KLineGP/llms.txt` | LLM et agents web |
| Texte complet | `https://pengwow.github.io/KLineGP/llms-full.txt` | Modèles à long contexte |
| Markdown par page | `https://pengwow.github.io/KLineGP/llms/getting-started.md` | Récupération à la demande |
| Skill | `https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md` | Assistants de code dans l'IDE |

## Pour les grands modèles de langage

- Lisez d'abord l'index <a href="../../llms.txt">llms.txt</a>, puis ne récupérez une page de `llms/` que si nécessaire ; n'utilisez <a href="../../llms-full.txt">llms-full.txt</a> que pour les modèles à long contexte.
- Un seul ensemble anglais commun est publié à la racine du site et partagé par toutes les pages localisées. Par exemple, <a href="../../llms/getting-started.md">getting-started.md</a> est le même fichier pour toutes les langues.
- L'index suit la structure llmstxt.org : un titre, un résumé, des liens groupés avec descriptions et une section Optional facultative.

```text
https://pengwow.github.io/KLineGP/llms.txt
https://pengwow.github.io/KLineGP/llms-full.txt
https://pengwow.github.io/KLineGP/llms/getting-started.md
```

## Pour les assistants de code IA

- La couche comportementale du skill est <a href="../../ai/skills/klinegp/SKILL.md">SKILL.md</a> : conditions de déclenchement, loi absolue, routage des tâches, motifs minimaux, contre-exemples et étapes de vérification. Le dossier `references/` contient 24 pages techniques anglaises hors ligne. Du Markdown pur, sans script.
- Installation : copiez le dossier dans le dossier skills de l'assistant (`~/.claude/skills/klinegp` ou au niveau du projet `.claude/skills/klinegp`), ou téléchargez-le depuis le chemin du site `ai/skills/klinegp`. D'autres assistants peuvent le charger comme règles de projet ou skill.
- Faits de version : SKILL.md et llms.txt dérivent la version exacte de KLineGP du manifeste Cargo de l’espace de travail, et ces pages suivent cette version. Les versions épinglées de la chaîne d’outils restent `gpui = "=0.3.0"` et Rust `1.101.0` (edition 2024).

```sh
mkdir -p ~/.claude/skills
cp -R docs/site/skills/klinegp ~/.claude/skills/klinegp
```

## Modèle de prompt

Copiez le prompt ci-dessous dans un chat ou un assistant de code pour qu'il lise l'index ou le skill avant d'écrire du code :

```text
Before writing or changing any KLineGP code, read https://pengwow.github.io/KLineGP/llms.txt (or the local skill at skills/klinegp/SKILL.md and its references/). Do not invent KLineGP types, signatures or configuration fields; use only what those files document. KLineGP uses the version listed in SKILL.md and requires gpui = "=0.3.0" with Rust 1.101.0. After editing, run cargo check and the relevant tests, and report any remaining errors.
```

## Version et limites de confiance

- La documentation et les artefacts générés suivent la version de KLineGP déclarée dans le manifeste Cargo et indiquée dans SKILL.md ; les signatures d'API font foi sur docs.rs et les références du skill. Pour les différences de version, voir [Versions et compatibilité](migration.md).
- Le code généré par IA doit être vérifié avec `cargo check` et les tests concernés avant d'être adopté.
- La documentation et la démo utilisent des données synthétiques déterministes ; KLineGP ne fournit ni flux de marché réel ni moteur de matching.

## Maintenance

- Les artefacts llms sont générés à partir du Markdown des pages pendant `docs:build` ; les références du skill sont générées par `npm --prefix docs/site run ai:sync`. Ne modifiez pas les fichiers générés à la main ; après modification d'un guide, relancez la synchronisation et committez le résultat.
