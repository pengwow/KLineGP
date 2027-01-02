---
title: Thèmes et apparence
description: Jetons de thème, préréglages sombre et clair, ThemeOverrides, sélection de locale et séparation entre couleurs de thème et styles de graphique.
---

# Thèmes et apparence

Dans KLineGP, le thème est une donnée et non un état global : l’hôte injecte une valeur `Theme` lors de la création de la vue, puis peut la remplacer, basculer entre les deux préréglages ou superposer des `ThemeOverrides` partiels. Le thème colore les axes, les lignes de grille, les bougies, les infobulles et les Overlays ; il est sans rapport avec un thème de site de documentation.

## Positionnement

- `Theme` est injecté par l’hôte et n’est pas un singleton global. Deux vues peuvent utiliser des thèmes différents en même temps.
- `Theme::dark()` et `Theme::light()` sont les deux préréglages intégrés. Tous deux utilisent le rouge pour la hausse et l’égalité, le vert pour la baisse.
- Le thème n’est que des données de couleur. Il ne contrôle ni la forme du graphique, ni la disposition, ni les données, ni la locale.

## Jetons de thème

`Theme` contient exactement douze jetons. Chaque couleur est un `Color { r, g, b, a }` avec des canaux dans `0..=255` et un alpha droit (non prémultiplié).

| Jeton | Type | Signification |
|---|---|---|
| `bg` | `Color` | Couleur d’arrière-plan de la zone de tracé. |
| `grid` | `Color` | Couleur des lignes de grille. |
| `axis_line` | `Color` | Couleur de la ligne d’axe. |
| `axis_text` | `Color` | Couleur du texte des libellés d’axe. |
| `up` | `Color` | Couleur des bougies en hausse et à plat (rouge dans les préréglages). |
| `down` | `Color` | Couleur des bougies en baisse (vert dans les préréglages). |
| `volume_up` | `Color` | Couleur des barres de volume en hausse. |
| `volume_down` | `Color` | Couleur des barres de volume en baisse. |
| `crosshair` | `Color` | Couleur du réticule. |
| `tooltip_bg` | `Color` | Couleur d’arrière-plan de l’infobulle. |
| `tooltip_text` | `Color` | Couleur du texte de l’infobulle. |
| `series_palette` | `[Color; 8]` | Palette de huit couleurs utilisée par les indicateurs, les Overlays et les marqueurs. |

`Color` est le type de couleur central partagé par les thèmes, les styles d’Overlay et les styles de marqueur. `Theme::with_overrides(&ThemeOverrides) -> Theme` renvoie un nouveau thème avec la couche de surcharges appliquée ; il ne modifie pas le thème de base.

## Basculer et surcharger

| Méthode de la vue | Comportement |
|---|---|
| `theme()` | Renvoie le thème actuellement effectif : le thème de base avec la couche de surcharges appliquée. |
| `base_theme()` | Renvoie le thème de base sans surcharges. |
| `theme_overrides()` | Renvoie la couche de surcharges partielle courante. |
| `set_theme(theme, cx)` | Remplace le thème de base et conserve les surcharges existantes appliquées par-dessus. Il vide le cache de texte, invalide le cache de scène et demande un nouveau rendu sans reconstruire l’entité. |
| `set_theme_overrides(overrides, cx)` | Remplace la couche de surcharges partielle. Renvoie `false` quand la valeur est égale ; sinon il reconstruit le thème effectif, vide les caches et redessine. |
| `clear_theme_overrides(cx)` | Efface chaque surcharge et restaure le thème de base ; renvoie `false` quand il n’y a aucune surcharge. |
| `toggle_theme(cx)` | Bascule entre les préréglages : sombre passe à clair, tout autre thème de base passe à sombre. Renvoie si le thème a changé. |
| `is_light_theme()` | Indique si le thème de base est égal à `Theme::light()` ; les surcharges n’affectent pas cette vérification. |

`ThemeOverrides` reflète les douze jetons de thème en champs `Option`, y compris `series_palette: Option<[Color; 8]>`. `ThemeOverrides::new()` crée une couche vide, `is_empty()` indique si chaque champ vaut `None`, et `apply_to(&Theme)` produit un nouveau thème où les jetons non définis gardent la valeur de base. Les constructeurs chaînés `with_*` définissent des champs individuels ; `series_palette` est remplacé comme un tableau entier de huit couleurs plutôt que corrigé index par index.

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

L’adaptateur GPUI convertit les couleurs centrales en couleurs GPUI en un seul endroit : `rgba(color: Color)` renvoie un `Rgba` GPUI (canaux 0.0..=1.0 sans prémultiplication) et `hsla(color: Color)` renvoie un `Hsla` GPUI, utilisé pour les couleurs de segments de texte cuites.

## Locale et polices

- `Locale::{ZhCn, EnUs}` liste les deux langues d’interface prises en charge. `Locale::ALL` renvoie les deux dans un ordre stable, et la valeur par défaut est `ZhCn`.
- `locale()` renvoie la langue courante et `set_locale(locale, cx)` la change. Un vrai changement traduit à nouveau une boîte de dialogue de paramètres ouverte, vide le cache de texte, invalide la scène et demande un nouveau rendu ; une valeur égale renvoie `false`. `ChartConfig.locale` définit la langue initiale.
- La locale n’affecte que le texte affiché ; les formats numériques sont contrôlés par `DisplayOptions` et les formats temporels par la `ChartTimeZone` du graphique (`DisplayOptions.show_timezone_suffix` contrôle le suffixe de l’infobulle), pas par la locale.
- `font_family: Option<SharedString>` définit la famille de polices dans `ChartConfig`. `None` utilise la valeur GPUI par défaut `.SystemUIFont`. Il n’y a pas de setter à l’exécution pour `font_family`.

## Couleurs de thème et style de graphique

`ChartStyle` choisit le mode de dessin de la série principale et est distinct des couleurs de thème. `ChartConfig.chart_style` définit la forme initiale, `chart_style()` la lit et `set_chart_style(style, cx)` la change à l’exécution ; un vrai changement invalide seulement le cache de scène et demande un nouveau rendu.

| Style | Dessin |
|---|---|
| `ChartStyle::CandleSolid` | Bougies pleines avec mèches sur toute la hauteur ; le défaut et le rendu historique. |
| `ChartStyle::CandleStroke` | Toutes les bougies sont des contours creux avec des mèches dessinées autour du corps. |
| `ChartStyle::CandleUpStroke` | Les bougies en hausse (`close > open`) sont creuses, les autres sont pleines. |
| `ChartStyle::CandleDownStroke` | Les bougies en baisse (`close < open`) sont creuses, les autres sont pleines. |
| `ChartStyle::Ohlc` | Barres verticales haut-bas avec traits d’ouverture à gauche et de clôture à droite, sans remplissage du corps. |
| `ChartStyle::Area` | Ligne de clôture avec remplissage translucide jusqu’au bas de la zone de tracé ; les points isolés dessinent un petit point. |

Le thème fournit les couleurs : `up` et `down` colorent les bougies (`close >= open` est traité comme une hausse, y compris les barres à plat), et `Area` utilise `series_palette[0]` pour sa ligne. Le style de graphique n’affecte que la série principale, pas les sorties d’indicateurs, les axes, le panneau de volume ni les données.

## Limites

- Seuls les douze jetons de `Theme` / `ThemeOverrides` existent ; il n’y a pas de jetons de thème supplémentaires arbitraires.
- Le thème n’est pas global ; il appartient à chaque vue et est injecté par l’hôte.
- `OverlayStyle.color` et `MarkerStyle.color` utilisent tous deux `OverlayColor` : `Palette(index)` pour la `series_palette` de 8 couleurs (`0..8`) ou `Custom(Color)` pour tout RGBA ; `MarkerStyle` porte aussi `shape: MarkerShape`.
- `set_theme` et `toggle_theme` conservent la couche de surcharges courante. Pour revenir complètement à un préréglage, effacez les surcharges séparément avec `clear_theme_overrides`.
- `is_light_theme()` compare le thème de base avec `Theme::light()` ; les thèmes de base personnalisés sont traités comme sombres par `toggle_theme`.

## Voir aussi

- [Configuration et mise en page](api-config.md) — champs `ChartConfig` dont `chart_style`, `locale`, `theme_overrides` et `font_family`.
- [Dessin et Overlays](overlays.md) — styles d’Overlay avec palette du thème ou couleurs RVBA personnalisées.
- [Marqueurs d’événements](markers.md) — styles de marqueur qui indexent la palette du thème.
- [Axes et formatage](axes-and-formatting.md) — formatage d’affichage distinct des couleurs de thème.
