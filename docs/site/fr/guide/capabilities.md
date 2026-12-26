---
title: Fonctionnalités
description: Chargement des données, styles de graphique, indicateurs, Overlays, axes, événements, persistance et limites connues de KLineGP 0.1.0.
---

# Fonctionnalités

Cette page décrit la surface publique de KLineGP `0.1.0`, ainsi que la couche de marqueurs d’événements en lecture seule présente sur `main` pour la prochaine version 0.2.0 (pas encore publiée sur crates.io). Pour l’installation et une première fenêtre, commencez par [Premiers pas](getting-started.md) ; pour les détails de câblage, voir [Intégration](embedding.md).

## Données et chargement

- **`Series`** contient les barres clôturées, une barre en formation, une colonne latérale facultative de chiffre d’affaires et des résumés à mise à l’échelle automatique.
- **`Period`** fournit neuf périodes fixes — `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` et `1M` — avec tous les horodatages en millisecondes UTC.
- **`DataLoader`** effectue un chargement asynchrone de l’historique avec des tickets de requête et des générations pour rejeter les réponses obsolètes. À l’approche de la limite gauche, la vue demande automatiquement une page plus ancienne, expose les états de chargement, d’échec et de nouvelle tentative, et prend en charge le changement de symbole et de période.
- **`push_tick`** fusionne les ticks poussés par l’hôte dans la barre en formation ou les reporte dans une nouvelle barre. C’est le flux amont qui est chargé d’aligner les ticks sur les intervalles de période.
- L’hôte fournit toutes les données de marché ; la bibliothèque n’inclut aucun flux de données de marché. Voir « Limites connues » ci-dessous.

## Graphiques, indicateurs et dessin

- Six styles de graphique principal : `CandleSolid`, `CandleStroke`, `CandleUpStroke`, `CandleDownStroke`, `Ohlc` et `Area` ; `KLineChartView::set_chart_style` permet de les changer à l’exécution.
- `ChartConfig::default()` utilise la disposition d’analyse à quatre panneaux (graphique principal, volume, MACD, RSI) ; `ChartConfig::single_pane()` passe à un seul panneau. Les panneaux prennent en charge le glissement des séparateurs, l’activation ou la désactivation des sorties d’indicateurs depuis la légende, ainsi que les boîtes de dialogue de paramètres des indicateurs.
- `ChartConfig::show_last_price_line` (désactivé par défaut) trace une ligne horizontale en pointillés au niveau de la dernière clôture, avec une étiquette de prix correspondante sur l’axe de droite. Elle suit les mises à jour de `push_tick` et `set_data`, se masque lorsque le prix sort de la plage visible et constitue une primitive d’affichage plutôt qu’un Overlay modifiable.
- 27 indicateurs intégrés : `Ma`, `Ema`, `Vol`, `Macd`, `Boll`, `Kdj`, `Rsi`, `Sma`, `Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Sar`, `Ao`, `Roc`, `Pvt`, `Emv` et `Avp`. Les primitives de sortie sont des lignes, des histogrammes et des cercles.
- 18 Overlays intégrés : `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation` et `SimpleTag`.
- Les Overlays utilisent des ancrages en coordonnées de données et prennent en charge la création, le test de ciblage, la sélection, le glissement de l’objet entier, l’édition des ancrages, l’aimantation, le verrouillage, la visibilité, les changements de style à l’exécution et une barre d’outils configurable. `ParallelChannel` et `ParallelStraightLine` prennent trois ancrages dans l’ordre : les deux premiers fixent la direction et le troisième place la ligne parallèle. Avec `style.fill = true`, le canal est rempli d’une bande translucide limitée à la zone de tracé principale. `Brush` conserve de 1 à 1024 ancrages de tracé à main levée en un seul objet ; `SimpleAnnotation` et `SimpleTag` sont des outils de texte à ancrage unique, avec un texte sur une seule ligne d’au plus 160 caractères.
- Facultatifs et désactivés par défaut : le panneau de style de l’Overlay sélectionné (`ChartConfig::overlay_style_editor`) et la barre d’outils groupée (`ChartConfig::overlay_toolbar_groups`), qui regroupe les 18 outils de dessin en quatre menus déroulants. La barre d’outils fixe à plat reste celle par défaut.
- `klinegp::overlay_store` enregistre et restaure les Overlays au format JSON versionné : `serialize_overlays` / `deserialize_overlays` imposent `OVERLAY_FORMAT_VERSION` (1), valident chaque Overlay et rejettent les versions inconnues ainsi que les identifiants en double.

## Axes, affichage et intégration dans l’hôte

- Un même panneau peut définir plusieurs axes Y indépendants : placement à gauche ou à droite, inversion, plages fixes, liaison d’indicateurs par axe, mise à l’échelle automatique indépendante et conversion des coordonnées par axe.
- Textes d’interface localisés en chinois et en anglais (`Locale`), thèmes sombre et clair, surcharges partielles de jetons et réinitialisation via `ThemeOverrides`, ainsi que des options de précision d’affichage, de groupement des milliers et de décalage de fuseau horaire.
- `AxisTickFormatters` injectables pour les graduations des axes de prix et de temps, et un `TooltipFormatter` pour le contenu de l’infobulle OHLC, plus des options d’exécution pour la taille des axes et l’espacement des panneaux dans `AxisLayoutOptions`.
- **Marqueurs d’événements (non publiés, cible 0.2.0) :** une couche de marqueurs facultative en lecture seule dessine les données `ChartMarker` fournies par l’hôte sur le panneau de prix principal. `MarkerAnchor::Bar` ancre une bulle de texte au plus haut ou au plus bas d’une barre, du côté `MarkerSide::Above` ou `MarkerSide::Below` ; `MarkerAnchor::Point` l’ancre à un point exact de temps et de prix. Les bulles d’un même côté sont disposées de manière déterministe dans l’ordre de l’hôte et ignorées pour la trame lorsqu’il ne reste plus de place.
- L’hôte soumet la liste complète avec `KLineChartView::replace_markers` (validation transactionnelle via `ChartMarker::validate` / `validate_markers` ; une liste identique est sans effet), la retire avec `clear_markers` et la relit dans l’ordre de l’hôte avec `markers()`. Le survol d’un marqueur doté d’un `MarkerDetail` affiche une carte récapitulative ; un clic gauche épingle la carte de détail complète, et un clic à l’extérieur ou la touche Échap la referme. Tant qu’une carte de marqueur est visible, l’infobulle OHLC est supprimée et le `TooltipFormatter` d’origine réapparaît à la fermeture de la carte. Les marqueurs sont de pures données d’affichage, distinctes des `Overlay`, de la barre d’outils de dessin et d’`overlay_store`, sans aucune sémantique d’achat ou de vente, d’ordre ou de stratégie. Les nouveaux types et utilitaires sont exportés depuis `klinegp::core` et réexportés à la racine de la façade `klinegp`.
- `ChartEvent` et `ChartEventListener` couvrent sept types de changements d’état : la plage visible (`VisibleRangeChanged`), le réticule (`CrosshairChanged`), la liste des Overlays (`OverlaysChanged`), la sélection courante (`SelectionChanged`), l’outil de dessin actif (`OverlayToolChanged`), la liste des marqueurs (`MarkersChanged`) et l’interaction avec les marqueurs (`MarkerInteractionChanged`). Les cinq événements d’origine conservent leur ordre relatif ; les deux événements de marqueurs sont ajoutés dans cet ordre après `OverlayToolChanged`, et l’état de référence d’un nouvel écouteur est l’état courant (l’historique n’est pas rejoué).
- `HotkeyKey`, `HotkeyAction`, `HotkeyBinding` et `HotkeyBindings` permettent de redéfinir les touches dans un graphique ayant le focus, de désactiver les touches intégrées et d’exécuter des actions de graphique prédéfinies. `ChartConfig.hotkeys` fournit les valeurs par défaut ; `hotkeys()` et `set_hotkeys()` remplacent les liaisons à l’exécution.
- `KLineChartView::export_svg` exporte une scène résolue sous forme de chaîne SVG sans dépendre d’une capture de fenêtre.
- Accessibilité de base : parcours du focus avec la touche Tab, utilisation au clavier et texte de `accessibility_summary()`.

## Grands volumes et performances

- Quatre niveaux de LOD, des résumés Series par blocs de 64 barres, une synchronisation incrémentielle des indicateurs et une agrégation exacte par colonne prennent en charge l’interaction et le rendu en vue complète de 100k à 1M de barres.
- La méthodologie de mesure, les charges de travail et les limites sont décrites dans [Performances](performance.md) ; cette page ne répète pas les tableaux de référence.

## Indicateurs Rust personnalisés définis à la compilation

Implémentez et compilez un indicateur personnalisé dans le crate Rust propre à l’hôte. `IndicatorDefinition` fournit un identifiant stable, un nom d’affichage, des métadonnées de paramètres et la fabrique `build` paramétrée ; `Indicator` / `IndicatorState` fournissent les métadonnées de sortie, la longueur de préchauffage, l’étape incrémentielle `step` et un `snapshot` de taille constante. `Indicator::recompute_all` dispose d’une implémentation par défaut qui rejoue la même machine à états depuis un état vide ; ne la redéfinissez que lorsqu’une référence mathématique indépendante est nécessaire.

`IndicatorDefinition` / `IndicatorRegistry` enregistrent les définitions par `KLineChartView`. Après `register_indicator`, créez des instances avec `create_registered_indicator` ou `create_registered_indicator_on_axis` ; elles réutilisent les bascules de sortie de la légende, les boîtes de dialogue de paramètres et la liaison à l’axe Y.

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal` décrivent les paramètres numériques : une étiquette `&'static str` définie à la compilation, une valeur par défaut, une plage inclusive et une contrainte d’entier. L’enregistrement construit d’abord avec les valeurs par défaut et valide les métadonnées de sortie ; la création ou la mise à jour valide ensuite les paramètres réels. `set_registered_indicator_params` est le point d’entrée de mise à jour hors boîte de dialogue : en cas de succès, le panneau, la liaison d’axe et la visibilité existante des sorties sont préservés ; en cas d’échec, l’ancienne instance reste intacte. L’enregistrement n’affecte que le `KLineChartView` courant. L’exemple complet est [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

Limites de la première version : paramètres numériques uniquement, sémantique de dessin et de couleur Line/Histogram/Circle de l’`OutputSpec` existant, et série du graphique courant uniquement (pas de croisement de symboles ni de périodes). Les scripts/DSL/Python, les bibliothèques dynamiques, le rechargement à chaud, les nouvelles primitives arbitraires ainsi que les protocoles de sérialisation persistants ou tiers ne sont pas pris en charge.

## Limites connues

- **Fuseaux horaires :** seuls les décalages UTC fixes sont pris en charge — pas les zones IANA ni l’heure d’été.
- **Données :** il n’existe ni source réelle de données de marché ni cycle de vie d’abonnement en temps réel ; les hôtes doivent les intégrer eux-mêmes et appeler les API du chargeur et de poussée de ticks.
- **Extensibilité :** les indicateurs personnalisés ne sont disponibles qu’à la compilation. Il n’y a pas de prise en charge des scripts/DSL/Python, des bibliothèques dynamiques, du rechargement à chaud, des graphismes personnalisés, du croisement de symboles ou de périodes, ni des protocoles de sérialisation tiers. L’enregistrement d’Overlays ou de graphismes personnalisés n’est pas disponible. Les raccourcis clavier ne font correspondre que des actions prédéfinies — pas d’enregistrement de fonction de rappel arbitraire ni de raccourcis globaux. La barre d’outils groupée facultative n’ajoute ni groupement personnalisé, ni réordonnancement, ni recherche.
- **Export :** la bibliothèque exporte uniquement une chaîne SVG au niveau de la scène via `export_svg`. Elle ne propose ni export bitmap PNG/JPEG/BMP, ni copie dans le presse-papiers, ni contrôle du facteur d’échelle de l’appareil. Le bouton PNG de l’aperçu Web capture le canevas de l’hôte ; il s’agit d’un comportement de l’hôte de l’aperçu, pas d’une API de la bibliothèque.
- **Événements :** `ChartEventListener` couvre sept types d’événements d’état (les cinq d’origine plus `MarkersChanged` et `MarkerInteractionChanged`). Il n’offre pas de domaines d’événements plus fins pour les interactions, les thèmes ou les indicateurs, ni de files avec priorité, filtrage par condition ou asynchrones. Les écouteurs diffusent de manière synchrone dans l’ordre d’inscription.
- **Marqueurs d’événements (non publiés, cible 0.2.0) :** la première version est en lecture seule et ne dessine que sur le panneau de prix principal. Elle ne prend pas en charge la création, l’édition, le glissement ou la suppression des marqueurs ; les icônes ou images ; les formes personnalisées ; les couleurs RVB arbitraires ; le texte enrichi ; les marqueurs sur les panneaux d’indicateurs ; la navigation au clavier marqueur par marqueur, le focus Tab ou la sémantique d’accessibilité ; les animations ; l’ouverture ou la sélection par programme ; ni la persistance dans `overlay_store`. Les bulles n’évitent que les autres bulles (elles peuvent chevaucher les chandeliers, les lignes d’indicateurs, les axes ou la légende) ; les marqueurs denses peuvent être ignorés au bord de la zone de tracé. Le texte des cartes utilise des largeurs estimées, avec retour à la ligne et troncature, sans défilement. Après un changement de `Series`, les hôtes doivent fournir à nouveau les marqueurs selon la sémantique temporelle ; les ancrages obsolètes sont ignorés pour la trame et les états de survol ou actifs obsolètes sont effacés sans modifier la liste de l’hôte.
- **Limites d’édition des Overlays :** le panneau de style propose les couleurs du thème, des lignes pleines ou en pointillés, des largeurs prédéfinies, le remplissage, les étiquettes en pourcentage et la réinitialisation ; il ne propose ni RVB ou opacité arbitraires, ni largeur de ligne arbitraire, ni sélection multiple, ni copie de style, ni pile d’annulation. Les outils de texte utilisent du texte brut sur une seule ligne à une taille fixe de 12px (jusqu’à 160 caractères), sans éditeur intégré au canevas, composition IME, contrôles de police ou de taille, texte enrichi ni rotation. `Brush` conserve au plus 1024 ancrages et ne propose ni poignées par point, ni pression, ni gomme, ni pile d’annulation.
