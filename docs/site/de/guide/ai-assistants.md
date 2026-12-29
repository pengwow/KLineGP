---
title: KI-Assistenten & LLMs
description: "Maschinenlesbare Einstiegspunkte für große Sprachmodelle und KI-Coding-Assistenten: llms.txt, Volltext-Markdown, Markdown je Seite und der KLineGP skill."
---

# KI-Assistenten & LLMs

Diese Seite listet die maschinenlesbaren Einstiegspunkte für große Sprachmodelle und KI-Coding-Assistenten auf. Alle Artefakte werden aus den bestehenden Leitfäden generiert und mit derselben Version ausgeliefert.

## Verfügbare Artefakte

| Artefakt | URL | Zielgruppe |
|---|---|---|
| Index | `https://pengwow.github.io/KLineGP/llms.txt` | Web-LLMs und Agenten |
| Volltext | `https://pengwow.github.io/KLineGP/llms-full.txt` | Modelle mit langem Kontext |
| Markdown je Seite | `https://pengwow.github.io/KLineGP/llms/getting-started.md` | Bedarfsgesteutes Abrufen |
| Skill | `https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md` | Coding-Assistenten in IDEs |

## Für große Sprachmodelle

- Lies zuerst den Index unter <a href="../../llms.txt">llms.txt</a> und lade einzelne Seiten aus `llms/` nur bei Bedarf; nutze <a href="../../llms-full.txt">llms-full.txt</a> nur für Modelle mit langem Kontext.
- Am Site-Root wird genau ein gemeinsames englisches Set veröffentlicht, das alle Sprachseiten teilen. Zum Beispiel verweist <a href="../../llms/getting-started.md">getting-started.md</a> in jeder Sprache auf dieselbe Datei.
- Der Index folgt dem llmstxt.org-Aufbau: Titel, Zusammenfassung, gruppierte Links mit Beschreibungen und ein optionaler Abschnitt Optional.

```text
https://pengwow.github.io/KLineGP/llms.txt
https://pengwow.github.io/KLineGP/llms-full.txt
https://pengwow.github.io/KLineGP/llms/getting-started.md
```

## Für KI-Coding-Assistenten

- Die Verhaltensschicht des Skills ist <a href="../../ai/skills/klinegp/SKILL.md">SKILL.md</a>: Auslösebedingungen, eisernes Gesetz, Aufgaben-Routing, Minimalmuster, Gegenbeispiele und Verifikationsschritte. Der Ordner `references/` enthält 24 englische technische Seiten für den Offline-Gebrauch. Reines Markdown ohne Skripte.
- Installation: Kopiere das Verzeichnis in den skills-Ordner des Assistenten (`~/.claude/skills/klinegp` oder projektbezogen `.claude/skills/klinegp`) oder lade es vom Site-Pfad `ai/skills/klinegp` herunter. Andere Assistenten können es als Projektregeln oder Skill laden.
- Versionsangaben: SKILL.md und llms.txt leiten die genaue KLineGP-Version aus dem Cargo-Manifest des Workspaces ab, und Dokumentation sowie Skill folgen diesem Release. Die Toolchain-Pins bleiben `gpui = "=0.3.0"` und Rust `1.100.0` (edition 2024).

```sh
mkdir -p ~/.claude/skills
cp -R docs/site/skills/klinegp ~/.claude/skills/klinegp
```

## Prompt-Vorlage

Kopiere den folgenden Prompt in einen Chat oder Coding-Assistenten, damit er vor dem Schreiben von Code den Index oder den Skill liest:

```text
Before writing or changing any KLineGP code, read https://pengwow.github.io/KLineGP/llms.txt (or the local skill at skills/klinegp/SKILL.md and its references/). Do not invent KLineGP types, signatures or configuration fields; use only what those files document. KLineGP uses the version listed in SKILL.md and requires gpui = "=0.3.0" with Rust 1.100.0. After editing, run cargo check and the relevant tests, and report any remaining errors.
```

## Version und Vertrauensgrenzen

- Dokumentation und erzeugte Artefakte folgen der KLineGP-Version aus dem Cargo-Manifest, die auch in SKILL.md steht; API-Signaturen richten sich nach docs.rs und den Skill-Referenzen. Versionsunterschiede stehen unter [Versionen & Kompatibilität](migration.md).
- Von KI erzeugter Code muss mit `cargo check` und den relevanten Tests verifiziert werden, bevor er verlässlich ist.
- Dokumentation und Demo verwenden deterministische synthetische Daten; KLineGP bietet weder echte Marktdaten-Feeds noch eine Matching-Engine.

## Wartung

- Die llms-Artefakte werden bei `docs:build` aus dem Seiten-Markdown generiert; die Skill-Referenzen erzeugt `npm --prefix docs/site run ai:sync`. Generierte Dateien nicht von Hand bearbeiten; nach Änderungen an einem Leitfaden die Synchronisierung erneut ausführen und das Ergebnis committen.
