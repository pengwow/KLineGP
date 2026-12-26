---
title: Intégration
description: Monter KLineChartView dans un hôte GPUI, configurer les panneaux et les thèmes, injecter des données, écouter les événements du graphique et persister les Overlays.
---

# Intégration

KLineGP s’intègre sous forme d’entité GPUI dans une application qui possède la fenêtre. L’hôte crée l’`Entity<KLineChartView>`, la conserve dans son propre état et la monte dans sa disposition depuis `Render`. KLineGP dessine le graphique dans les limites qui lui sont attribuées.

## Hôte minimal

L’hôte crée la fenêtre et l’`Entity`, puis monte l’entité de graphique dans sa disposition au sein de `Render`. Exemple de montage minimal :

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

Cet exemple ne fait que monter l’entité. Une vraie application crée toujours sa fenêtre de plateforme et son application dans `gpui_platform::application()`, puis place l’hôte dans sa disposition. Pour une fenêtre exécutable qui procède ainsi, voir [l’exemple `basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs).

## Configuration

`ChartConfig::default()` construit la disposition d’analyse à quatre panneaux : graphique principal, volume, MACD et RSI. `ChartConfig::single_pane()` conserve les autres valeurs par défaut mais utilise un seul panneau principal sans indicateur lié.

La même configuration contrôle le style du graphique, les indicateurs initiaux, la barre d’outils d’Overlay facultative et le panneau de style de l’Overlay sélectionné, le formatage d’affichage, la langue, les formateurs de ticks et d’infobulles, les surcharges de thème et les raccourcis clavier. De nombreux champs peuvent aussi être modifiés par les méthodes d’exécution de la vue.

## Données

L’hôte fournit toutes les données de marché. Pour partir de données vides, construisez un `Series` vide, passez-le à `KLineChartView::new`, puis injectez les barres chargées avec `set_data` lorsqu’elles sont prêtes.

`Series` prend en charge les barres clôturées, une barre en formation, une colonne latérale de chiffre d’affaires facultative et des résumés à mise à l’échelle automatique. `Period` fournit les périodes fixes, tous les horodatages étant exprimés en millisecondes UTC.

Pour le chargement incrémentiel de l’historique, `DataLoader` effectue un chargement asynchrone avec des tickets de requête et des générations pour rejeter les réponses obsolètes, des demandes automatiques de pages plus anciennes à l’approche de la limite gauche, des états de chargement, d’échec et de nouvelle tentative, ainsi que le changement de symbole et de période. `push_tick` fusionne un tick poussé par l’hôte dans la barre en formation ou le reporte dans une nouvelle barre ; c’est le flux amont qui est chargé d’aligner les ticks sur les intervalles de période. KLineGP ne fournit aucun flux de données de marché ni cycle de vie d’abonnement : l’hôte intègre le sien et appelle les API du chargeur et de poussée de ticks.

## Thème et langue

L’argument `Theme` choisit la palette du graphique : `Theme::dark()` ou `Theme::light()`. `Locale` choisit les chaînes de l’interface propre au graphique : `Locale::ZhCn` pour le chinois simplifié ou `Locale::EnUs` pour l’anglais. Les deux appartiennent au graphique et sont contrôlés par l’hôte — par exemple en appelant `set_theme` ou `set_locale` à l’exécution. `ThemeOverrides` applique des surcharges partielles de jetons et permet de les réinitialiser ; `DisplayOptions` couvre la précision d’affichage, le groupement des milliers et les décalages de fuseau horaire.

## Événements du graphique

`ChartEvent` et `ChartEventListener` couvrent sept types de changements d’état : la plage visible (`VisibleRangeChanged`), le réticule (`CrosshairChanged`), la liste des Overlays (`OverlaysChanged`), la sélection courante (`SelectionChanged`), l’outil de dessin actif (`OverlayToolChanged`), la liste des marqueurs (`MarkersChanged`) et l’interaction avec les marqueurs (`MarkerInteractionChanged`). Les cinq événements d’origine conservent leur ordre relatif ; les deux événements de marqueurs sont ajoutés après `OverlayToolChanged`, et l’état de référence d’un nouvel écouteur est l’état courant (l’historique n’est pas rejoué). Un écouteur prend en charge la diffusion synchrone partagée à plusieurs fonctions de rappel dans l’ordre d’inscription, la suppression par identifiant d’abonnement et l’effacement ; la vue expose des API d’abonnement dynamiques avec une sémantique d’état de référence.

Sur `main`, pour la prochaine version 0.2.0 (non publiée), la vue accepte aussi une couche de marqueurs d’événements en lecture seule sur le panneau de prix principal. Appelez `KLineChartView::replace_markers` avec une liste complète de valeurs `ChartMarker` (validation transactionnelle via `ChartMarker::validate` / `validate_markers` ; une liste identique est sans effet), `clear_markers` pour la retirer, et `markers()` pour la relire dans l’ordre de l’hôte. Les marqueurs utilisent `MarkerAnchor::Bar` ou `MarkerAnchor::Point` avec `MarkerSide::Above` / `MarkerSide::Below` ; un `MarkerDetail` facultatif ajoute un résumé au survol et une carte de détail épinglée au clic, et une carte de marqueur ouverte masque l’infobulle OHLC jusqu’à sa fermeture. Les marqueurs sont uniquement destinés à l’affichage et distincts des `Overlay`, de la barre d’outils de dessin et d’`overlay_store` ; voir [Fonctionnalités](capabilities.md) pour le comportement complet et les limites.

## Persistance des Overlays

`klinegp::overlay_store` transforme une liste d’Overlays en JSON versionné. `serialize_overlays` valide et écrit la version courante `OVERLAY_FORMAT_VERSION` (1) ; `deserialize_overlays` rejette les versions inconnues, les Overlays invalides et les identifiants en double. Les Overlays conservent leurs ancrages en coordonnées de données et leurs styles dans le document.

## Étapes suivantes

- [Fonctionnalités](capabilities.md) — la liste complète des fonctionnalités et les limites connues.
- [Démo Web](web-demo.md) — l’aperçu dans le navigateur et sa compilation locale.
- [Guide de la prévisualisation Web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) et [Guide de la prévisualisation bureau](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — les deux aperçus du dépôt et leurs contrôles.
