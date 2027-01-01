---
title: Intégration
description: Monter KLineChartView dans un hôte GPUI, configurer ses panneaux et son thème, injecter des données, écouter les événements et persister les Overlays, avec des liens vers les guides thématiques.
---

# Intégration

KLineGP est intégré comme une entité GPUI dans une application propriétaire de la fenêtre. L’hôte crée l’`Entity<KLineChartView>`, la conserve dans son propre état et la monte dans sa disposition depuis `Render` ; KLineGP dessine le graphique dans les limites qui lui sont attribuées.

## Hôte minimal

L’hôte crée la fenêtre et l’`Entity`, puis monte l’entité graphique dans sa disposition au sein de `Render`. Exemple de montage minimal :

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

La même configuration contrôle le style du graphique, les indicateurs initiaux, la barre d’outils d’Overlay et le panneau de style facultatifs, le formatage d’affichage, la langue, les formateurs, les surcharges de thème et les raccourcis clavier. Tous les champs et leurs valeurs par défaut sont listés dans [Configuration et mise en page](api-config.md) ; les méthodes d’exécution dans [Référence de l’API View](api-view.md).

## Données

L’hôte fournit toutes les données de marché. Pour partir de données vides, construisez un `Series` vide, passez-le à `KLineChartView::new`, puis injectez les barres chargées avec `set_data` lorsqu’elles sont prêtes.

Pour le chargement incrémentiel de l’historique, `DataLoader` effectue un chargement asynchrone avec des tickets de requête et des générations, des demandes automatiques de pages plus anciennes à l’approche de la limite gauche, et des états de chargement, d’échec et de nouvelle tentative. `push_tick` fusionne un tick poussé par l’hôte dans la barre en formation ou le reporte dans une nouvelle barre. KLineGP ne fournit aucun flux de données de marché ni client réseau. L’hôte intègre son propre flux et appelle les API du chargeur, de poussée de ticks et de poussée de barres ; il peut aussi implémenter `DataLoader::subscribe`, après quoi la vue gère automatiquement la session d’abonnement temps réel. Les API du chargeur, des ticks, de poussée de barres et de pagination sont décrites dans [Intégration des données](data-integration.md).

## Thème et langue

L’argument `Theme` choisit la palette du graphique : `Theme::dark()` ou `Theme::light()`. `Locale` choisit les chaînes de l’interface propre au graphique : `Locale::ZhCn` pour le chinois simplifié ou `Locale::EnUs` pour l’anglais. Les deux appartiennent au graphique et sont contrôlés par l’hôte — par exemple en appelant `set_theme` ou `set_locale` à l’exécution.

`ThemeOverrides`, `DisplayOptions`, `ChartStyle` et les formateurs sont décrits dans [Thèmes et apparence](theming.md) et [Axes et formatage](axes-and-formatting.md).

## Indicateurs et Overlays

Les indicateurs ont leurs propres guides : [Indicateurs](indicators.md) traite les 27 indicateurs intégrés, les commutateurs de sortie de la légende, les boîtes de dialogue de paramètres et la liaison aux axes Y ; [Indicateurs personnalisés](custom-indicators.md) traite les indicateurs Rust à la compilation. Les Overlays, la barre d’outils de dessin, le panneau de style et `overlay_store` sont décrits dans [Dessin et Overlays](overlays.md).

## Événements et marqueurs

`ChartEvent` compte 16 variantes : `ChartEventListener` livre les dix événements du lot d’état (y compris `HistoryChanged`) et les événements de geste/action, plus `CustomHotkey` autonome et les deux événements d’édition de texte par fenêtre modale de l’hôte, avec diffusion synchrone dans l’ordre d’inscription, suppression par identifiant d’abonnement et un état de référence pour un nouvel écouteur fixé à l’état courant. La liste des variantes, les charges utiles et l’ordre de diffusion sont dans [Événements](events.md).

Depuis 0.2.0, la vue accepte aussi une couche de marqueurs d’événements en lecture seule, et depuis 0.8.0, `ChartMarker.pane` cible tout panneau de la disposition effective (par défaut `PaneId(0)`, le panneau de prix principal) avec les formes `Bubble`/`Dot`/`Flag` et les couleurs `OverlayColor`. Appelez `KLineChartView::replace_markers` avec une liste complète de valeurs `ChartMarker`, retirez-la avec `clear_markers` et relisez-la avec `markers()` ; `marker_layout_stats()` rapporte les comptes d’ignorance par image. Les marqueurs sont uniquement destinés à l’affichage et distincts des `Overlay`, de la barre d’outils de dessin et d’`overlay_store` ; le modèle de données, la disposition, la persistance `marker_store` et les règles d’interaction sont dans [Marqueurs d’événements](markers.md).

## Persistance des Overlays

`klinegp::overlay_store` transforme une liste d’Overlays en JSON versionné. `serialize_overlays` valide et écrit la version courante `OVERLAY_FORMAT_VERSION` (`2`) ; `deserialize_overlays` accepte les versions `1` et `2` (`1..=2`) et rejette les autres versions, les Overlays invalides et les identifiants en double. Le format JSON est décrit dans [Dessin et Overlays](overlays.md).

## Étapes suivantes

- [Fonctionnalités](capabilities.md) — la carte des fonctionnalités et les limites globales.
- [Démo Web](web-demo.md) — l’aperçu dans le navigateur et sa compilation locale.
- [Guide de la prévisualisation Web](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) et [Guide de la prévisualisation bureau](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — les deux aperçus du dépôt et leurs contrôles.
