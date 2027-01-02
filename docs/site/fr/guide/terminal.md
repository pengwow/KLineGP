---
title: TUI terminal
description: "Analyse terminal en lecture seule avec klinegp-tui et la CLI klinegp : installation, commandes, Overlays et Marker fournis par l’hôte, mises à jour tick/bar, compatibilité et limites."
---

# TUI terminal

`klinegp-tui` est le second moteur de rendu : il projette la même scène `klinegp-core` dans un `ratatui_core::Buffer`. Activez la fonctionnalité `app` pour obtenir `TuiApp`, `Input`, `PointerInput`, l’état de lecture et les utilitaires de données déterministes ; le crate `klinegp-cli` du dépôt enveloppe cet état dans une boucle de terminal crossterm installée sous le binaire `klinegp`. Aucune sémantique de graphique n’est réimplémentée dans le terminal : viewport, échelles d’axes, légendes, réticule, Overlays, Marker et tests de collision proviennent de `ChartState`, `compose_chart_scene` et des fonctions de collision du core.

## Matrice de prise en charge en lecture seule

| Domaine | Pris en charge | Limite |
| --- | --- | --- |
| Rendu de scène | Même scène core : deux panneaux (principal + volume), MA(20)/MA(60)/VOL, bougies, axes, légendes, LOD, palettes truecolor/256/16/mono et texte compatible CJK | Moteur en lecture seule ; aucune sémantique de graphique spécifique au terminal |
| Réticule et infobulle | Clavier `H`/`L`/`K`/`J` et `c`, survol du pointeur ; valeurs de légende et infobulle issues de la scène partagée | Lecture seule ; aucune infobulle épinglée |
| Fuseaux horaires | `TuiApp::time_zone()` / `set_time_zone(zone)` au niveau du graphique (par défaut `ChartTimeZone::fixed(TimeZoneOffset::UTC)`) ; les libellés d’axes, les bulles et les heures d’infobulle se résolvent par horodatage avec un décalage fixe, un `TimeZoneResolver` hôte ou le résolveur IANA conditionné par la feature | Ni sélecteur de fuseau interactif, ni drapeau CLI, ni persistance d’espace de travail ; l’image rendue suivante reconstruit sa scène avec le nouveau fuseau |
| Overlays | Liste fournie par l’hôte via `replace_overlays` ; sélection par clic ou `set_selected_overlay` | Aucune création, aucun glisser, aucune édition d’ancre ou de texte ni persistance dans le terminal |
| Marker d’événement | Liste fournie par l’hôte via `replace_markers` ; 0.8.0 dispose et teste au ciblage les marqueurs sur chaque panneau effectif via `layout_marker_frame_panes`, rend les formes `Bubble`/`Dot`/`Flag` et les couleurs de palette ou RGBA personnalisées via la scène core partagée, et met à jour l’état de survol pour les marqueurs avec `detail` (aucun résumé de survol ni carte visibles) | Aucune carte de détail fixe, aucun épinglage, aucune édition ni navigation clavier des marqueurs |
| Navigation clavier des Marker et chaînage de vues | Non pris en charge | `PreviousMarker`/`NextMarker` et `ChartLinkGroup` sont réservés à GPUI ; la TUI n’a ni navigation de marqueur par `HotkeyAction` ni chaînage de groupe |
| Persistance des Marker | Côté hôte uniquement : le JSON `klinegp::marker_store` v1 est disponible pour l’hôte | Non relié à la CLI/TUI ; l’hôte valide, stocke et soumet à nouveau les marqueurs avec `replace_markers` |
| Souris | Le déplacement survole le réticule ou une forme de Marker (un Dot est aussi touché quand son rectangle de 8 px chevauche la cellule) ; clic gauche sélectionne un Overlay | Pas d’édition par glisser, de zoom molette ni d’interaction souris complète |
| Commandes | Lecture/pause, vitesse 1×/4×/16×, thème sombre/clair, cycle des neuf périodes, réinitialisation, déplacement, zoom, suivi | Lecture synthétique uniquement dans la CLI ; les données réelles appartiennent à l’hôte |
| Mises à jour hôte | `apply_tick` et `apply_bar` délèguent à `Series` et resynchronisent les indicateurs | L’hôte aligne les ticks sur les seaux de barre et possède le flux |
| Instantanés | `--once` et `--ansi` conservent les octets de 0.5.0 avec les options par défaut | `--play`/`--speed` sont refusés avec `--csv` |

## Installation et exécution

`klinegp-tui` est publié sur crates.io. `klinegp-cli` est `publish = false` ; exécutez-le depuis un clone du dépôt (binaire `klinegp`).

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>` choisit le thème du graphique ; `--color` choisit indépendamment la palette du terminal. `--play` et `--speed <1x|4x|16x>` ne s’appliquent qu’aux données synthétiques et sont refusés avec `--csv` ; `--once` et `--ansi` n’impriment toujours que l’image initiale. Une session interactive ne démarre que si stdin et stdout sont tous deux des terminaux.

## Touches et souris

- `Space` bascule la lecture synthétique ; `s` fait défiler 1× → 4× → 16× ; `t` bascule sombre/clair ; `p` fait défiler les neuf périodes d’affichage ; `r` réinitialise les données et le viewport.
- `h`/`l`, `a`/`d` ou les flèches déplacent ; `+`/`=` et `-`/`_` zooment par pas d’une cellule ; `f` suit la dernière barre ; `q`, `Esc` ou `Ctrl-C` quitte.
- `H`/`L`/`K`/`J` déplacent le réticule d’une barre visible à gauche/droite ou d’une cellule en haut/bas ; `c` l’efface. Déplacement, zoom, réinitialisation, changement de période et mises à jour hôte effacent le focus obsolète.
- Le déplacement de la souris projette le centre de cellule sur le panneau principal : une forme de Marker avec `detail` prime sur le réticule, sinon le réticule s’aligne sur la barre la plus proche. Les markers Dot ne font que 8 px de large, donc quand la collision au centre de cellule ne trouve aucun marqueur, la TUI correspond aussi à tout Dot dont le rectangle de collision de 8 px chevauche strictement la cellule survolée — chaque point visiblement dessiné a une cellule survolable, tandis que les zones de collision Bubble/Flag restent limitées au centre de cellule. Le clic gauche sélectionne l’Overlay le plus haut sous le pointeur ; un clic dans une zone vide efface la sélection. Quitter la zone ou perdre le focus du terminal efface l’état du pointeur.

## Overlays et Marker fournis par l’hôte

L’hôte possède les deux listes ; l’application terminal ne fait que les valider, les stocker et les rendre. `replace_overlays` délègue à `ChartState`, `replace_markers` valide avec `validate_markers` ; une entrée refusée laisse la liste précédente et l’état de survol inchangés. Remplacer une liste de Marker supprime le survol d’un id qui n’existe plus ou n’a pas de `detail`. Les marqueurs peuvent cibler n’importe quel panneau de la disposition effective (par défaut `PaneId(0)`) ; la TUI les dispose avec l’entrée core multipanneau et teste au ciblage la disposition finale, de sorte qu’un panneau masqué par la maximisation d’un autre panneau n’a pas de survol de marqueur dans cette image. Les trois formes et les couleurs RGBA personnalisées sont rendues via la même scène core ; les terminaux à faible nombre de couleurs quantifient le RVB personnalisé selon les règles existantes des modes de couleur. La TUI suit l’état de survol des marqueurs (`hovered_marker()`) mais ne dessine aucun résumé de survol visible ; les cartes de détail épinglées, la navigation clavier des marqueurs et le chaînage de vues ne sont pas implémentés dans la TUI.

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide,
    MarkerStyle, Overlay, OverlayColor, OverlayId, OverlayKind, PaneId, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        pane: PaneId(0),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color: OverlayColor::Palette(0), shape: MarkerShape::Flag },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## Mises à jour pilotées par l’hôte

L’hôte pilote les données en direct sans flux intégré. `apply_tick` accepte un `Tick` déjà aligné sur un seau de barre, et `apply_bar` remplace ou fait rouler la barre en formation avec un `Bar` OHLCV complet ; tous deux renvoient le résultat `Series` du core inchangé. Seule une vraie modification met en pause la lecture synthétique, resynchronise les indicateurs et efface le réticule et le survol de Marker, tout en conservant les Overlays, les Marker et l’Overlay sélectionné de l’hôte. Les erreurs et résultats `Dropped` laissent la révision de série, les indicateurs, le focus et l’état de lecture inchangés. La CLI n’ajoute pas d’entrée stdin, FIFO ou réseau ; `playback.ticks`/`rolled_bars` ne comptent que les ticks synthétiques.

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## Taille, palettes et compatibilité

- La taille minimale du terminal est `30x12` ; les zones plus petites affichent `terminal too small (need at least 30x12)` au lieu de dessiner. Les libellés CJK larges sont tronqués au bord de découpe et les cellules de continuation des glyphes larges sont ignorées dans les instantanés texte et ANSI.
- Couleurs des marqueurs : `OverlayColor::Custom` s’affiche directement en truecolor ; dans les modes 256 couleurs, 16 couleurs et monochrome, il est quantifié selon les règles existantes de la palette du terminal. Les formes des marqueurs, la sélection de panneau et l’évitement par panneau proviennent de la disposition core partagée.
- `TuiApp` ne crée jamais de terminal, ne lit jamais d’événements et ne touche jamais de fichiers, et ne dépend jamais de GPUI ni de crossterm. Seul `klinegp-cli` possède le cycle de vie du terminal, la capture de la souris et la boucle d’événements crossterm.
- Compatibilité : `Input` est désormais `#[non_exhaustive]` et gagne `CursorLeft`, `CursorRight`, `CursorUp`, `CursorDown`, `ClearCursor`, `TogglePlayback`, `CycleSpeed`, `ToggleTheme` et `CyclePeriod` ; `PointerInput` est une nouvelle énumération publique. Un `match` en aval sur `Input` doit avoir une branche générique. Depuis 0.8.0, les littéraux `ChartMarker` ont besoin de `pane` et `MarkerStyle` utilise `{ color: OverlayColor, shape: MarkerShape }` ; voir [Versions et compatibilité](migration.md). Les octets de sortie par défaut de `--once`/`--ansi` restent identiques à 0.5.0. Depuis 0.9.0, `TuiApp` gagne `time_zone()` et `set_time_zone(zone) -> bool` ; `ChartConfig` et les vues GPUI exposent le même réglage au niveau du graphique. Il n’y a ni sélecteur de fuseau ni drapeau CLI, et la sortie par défaut en UTC fixe reste inchangée.

## Non pris en charge (hors objectif)

- Aucune création, aucun glisser, aucune poignée, aucune édition d’ancre ou de texte ni persistance des Overlays dans le terminal ; les Overlays restent la propriété de l’hôte et sont persistés par lui.
- Pas de boîte de dialogue de paramètres, pas de carte de détail Marker épinglée, pas de navigation clavier entre Marker (`[`/`]` sont réservés à GPUI), pas de chaînage de vues `ChartLinkGroup`, pas d’interaction complète glisser/molette et pas de parité pixel avec GPUI. `marker_store` n’est pas relié à la CLI/TUI ; les hôtes peuvent l’utiliser directement avant d’appeler `replace_markers`. La TUI n’a ni sélecteur de fuseau horaire ni drapeau CLI de fuseau (les hôtes définissent un décalage fixe ou un résolveur personnalisé par programme ; voir [Axes et formatage](axes-and-formatting.md)).
- Aucune donnée de marché intégrée, aucun flux temps réel ou protocole de trading, et aucun changement de symbole à l’exécution dans la CLI. La démo TUI navigateur expose le même état d’application en lecture seule via son propre pont hôte.

Voir aussi : [Capacités](capabilities.md), [Premiers pas](getting-started.md), [Dessin et Overlays](overlays.md), [Marqueurs d’événement](markers.md), [Interaction et raccourcis](interaction.md), [Versions et compatibilité](migration.md), [Démo Web](web-demo.md).
