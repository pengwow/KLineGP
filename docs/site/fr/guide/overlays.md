---
title: Dessin et Overlays
description: Les 18 Overlays intégrés, la sémantique des ancrages, l’édition et l’aimantation, les options de style, les barres d’outils et la persistance JSON versionnée d’overlay_store.
---

# Dessin et Overlays

KLineGP fournit 18 outils Overlay intégrés pour dessiner sur le graphique. Chaque Overlay est stocké sous forme d’ancrages en coordonnées de données (temps en millisecondes UTC plus prix en unités brutes), jamais en pixels d’écran, de sorte qu’il reste attaché aux bonnes barres lors du défilement, du zoom, du redimensionnement et du préfixage d’historique. La barre d’outils de dessin et le panneau de style de l’Overlay sélectionné s’activent explicitement via `ChartConfig` et sont désactivés par défaut. Les marqueurs d’événements sont une couche séparée en lecture seule et ne sont pas des Overlays ; ils ne sont jamais écrits dans `overlay_store`.

## Outils intégrés

`OverlayKind::ALL` liste les 18 outils dans l’ordre de la barre d’outils. Les nombres d’ancrages correspondent à `OverlayKind::anchor_count()` ; `Brush` est de longueur variable (`is_freehand()`), les autres sont fixes.

| Kind | Ancrages | Description |
|---|---|---|
| `TrendLine` | 2 | Segment de tendance entre deux ancrages. |
| `Ray` | 2 | Rayon démarrant au premier ancrage et se prolongeant par le second. |
| `HorizontalLine` | 1 | Ligne horizontale au prix de l’ancrage sur toute la zone de tracé principale. |
| `VerticalLine` | 1 | Ligne verticale au temps de l’ancrage à travers la zone de tracé principale. |
| `Rect` | 2 | Rectangle aligné sur les axes ; prend en charge `fill`. |
| `Fibonacci` | 2 | Niveaux d’extension de Fibonacci (0, 0.618, 1, 1.272, 1.618, 2.618) ; prend en charge `fill` et les étiquettes en pourcentage. |
| `FibRetracement` | 2 | Niveaux de retracement de Fibonacci (0, 0.236, 0.382, 0.5, 0.618, 0.786, 1) ; prend en charge `fill` et les étiquettes en pourcentage. |
| `HorizontalRay` | 2 | Rayon horizontal : démarre au premier ancrage, le second ancrage choisit gauche ou droite. |
| `HorizontalSegment` | 2 | Segment horizontal : prix du premier ancrage, étendue horizontale couvrant les temps des deux ancrages. |
| `VerticalRay` | 2 | Rayon vertical : démarre au premier ancrage, le second ancrage choisit haut ou bas. |
| `VerticalSegment` | 2 | Segment vertical : temps du premier ancrage, étendue verticale couvrant les prix des deux ancrages. |
| `StraightLine` | 2 | Ligne infinie dans les deux directions, limitée à la zone de tracé principale. |
| `PriceLine` | 1 | Ligne de prix sur la zone de tracé principale avec une étiquette de valeur formatée sur l’axe des prix. |
| `ParallelChannel` | 3 | Canal parallèle : les deux premiers ancrages fixent la ligne de base, le troisième fixe la ligne parallèle ; prend en charge `fill`. |
| `ParallelStraightLine` | 3 | Lignes droites parallèles : les deux premiers ancrages fixent la première ligne infinie, le troisième fixe la parallèle. |
| `Brush` | 1..=1024 | Pinceau à main levée : suite continue d’ancrages temps/prix, sans poignées par point ; le trait entier peut être glissé, verrouillé, masqué ou supprimé. |
| `SimpleAnnotation` | 1 | Annotation texte : point d’ancrage, ligne de rappel et texte sans fond ; une seule ligne, jusqu’à 160 caractères. |
| `SimpleTag` | 1 | Étiquette : point d’ancrage, ligne de rappel et étiquette arrondie à fond de couleur du thème ; une seule ligne, jusqu’à 160 caractères. |

Pour `HorizontalRay` et `VerticalRay`, le second ancrage ne choisit que la direction (à droite ou confondu signifie droite pour les rayons horizontaux ; en dessous ou confondu signifie bas pour les rayons verticaux). `ParallelChannel` et `ParallelStraightLine` prennent leurs trois ancrages dans l’ordre : les deux premiers définissent la direction, le troisième place la ligne parallèle.

## Création et édition

### Interrupteurs de barre d’outils

Toute l’interface de barre d’outils et de panneaux s’active explicitement via `ChartConfig` :

| Champ | Défaut | Effet |
|---|---|---|
| `overlay_toolbar` | `false` | Dessine la barre d’outils Overlay à retour automatique au-dessus du graphique (30 px logiques par ligne). |
| `overlay_toolbar_groups` | `false` | Avec `overlay_toolbar`, replie les 18 outils de dessin en quatre groupes déroulants. |
| `theme_toggle` | `false` | Avec `overlay_toolbar`, ajoute un bouton de bascule de thème à la fin de la barre d’outils. |
| `overlay_style_editor` | `false` | Affiche le panneau d’édition de style en haut à droite de la zone du graphique pendant qu’un Overlay est sélectionné. |

### API programmatique

| Méthode | Comportement |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | Crée un Overlay terminé avec des ancrages de données, attribue un nouvel identifiant, utilise le style par défaut (non verrouillé, visible) et renvoie l’identifiant. Un échec de validation ne change rien. |
| `overlays() -> &[Overlay]` | Tous les Overlays dans l’ordre de dessin. |
| `overlay(id) -> Option<&Overlay>` | Recherche un Overlay par identifiant. |
| `selected_overlay() -> Option<OverlayId>` | Identifiant de l’Overlay actuellement sélectionné. |
| `select_overlay(id, cx) -> bool` | Sélectionne un Overlay visible. |
| `delete_selected_overlay(cx) -> bool` | Supprime l’Overlay sélectionné à moins qu’il ne soit verrouillé. |
| `remove_overlay(id, cx) -> bool` | Supprime l’Overlay ayant l’identifiant donné s’il n’est pas verrouillé. Un identifiant inconnu ou un objet verrouillé renvoie `false` sans effet de bord. Supprimer l’Overlay sélectionné efface la sélection ; l’outil de dessin actif est conservé, tout brouillon de dessin en cours est abandonné, les états transitoires du pointeur et le réticule sont réinitialisés et le menu groupé ouvert se ferme. Le reste du nettoyage est identique à `delete_selected_overlay`. |
| `set_overlay_locked(id, locked, cx) -> bool` | Verrouille ou déverrouille ; les objets verrouillés ne peuvent être glissés, restylés ni supprimés. |
| `set_overlay_visible(id, visible, cx) -> bool` | Affiche ou masque ; les objets masqués ne sont ni dessinés ni testés au ciblage. Masquer l’objet sélectionné efface la sélection. |
| `clear_overlays(cx) -> bool` | Supprime de force tous les Overlays (y compris verrouillés) et efface la sélection et l’outil actif. |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | Remplace atomiquement la liste entière (le chemin d’import) ; un échec de validation laisse l’état courant inchangé. |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | Active un outil de dessin à usage unique, ou `None` pour revenir au mode sélection. |
| `active_overlay_tool() -> Option<OverlayKind>` | L’outil de dessin actif, s’il y en a un. |

### Interaction

- Un outil de dessin se place ancrage par ancrage : choisissez un outil, placez chaque ancrage à son tour, et l’Overlay est créé quand le nombre requis d’ancrages est atteint. Changer ou annuler l’outil abandonne tout brouillon inachevé.
- Le test de ciblage vérifie d’abord les poignées d’ancrage de l’Overlay sélectionné, puis les corps d’objet dans l’ordre inverse de dessin. Le glissement de l’objet entier déplace tous les ancrages ensemble, et les poignées d’ancrage permettent d’éditer un ancrage individuel (le pinceau n’a pas de poignées par point ; le trait entier se déplace ensemble).
- Les objets verrouillés peuvent encore être sélectionnés et ciblés sur leur corps, mais ne peuvent être glissés, restylés ni supprimés.
- Les objets masqués ne sont ni dessinés ni pris en compte par le test de ciblage.
- `overlay_hit_at(position)` et `overlay_handle_rects()` exposent le test de ciblage et la géométrie des poignées pour les hôtes qui dessinent leurs propres contrôles ou pilotent une entrée automatisée.

### Aimantation

Lors du placement ou du glissement d’ancrages, la vue aimante les positions d’écran dans les coordonnées de données à l’aide de `SnapOptions` :

| Champ | Défaut | Signification |
|---|---|---|
| `snap_ohlc` | `true` | Aimante verticalement sur l’open/high/low/close de la barre la plus proche dans `tolerance_px`. |
| `price_step` | `Some(1.0)` | Aimante le prix sur le multiple le plus proche du pas ; `Some(1.0)` signifie des prix entiers, `None` le désactive. |
| `bar_center` | Selon le type d’outil | Aimante le temps sur le `ts` de début de la barre la plus proche ; la famille des lignes horizontales/verticales vaut `true` par défaut, les autres outils `false` (mappage temporel continu). |
| `crosshair` | `None` | Cible de réticule facultative ; priorité la plus élevée dans la tolérance, en adoptant à la fois son temps et son prix. |
| `tolerance_px` | `8.0` | Tolérance de distance à l’écran partagée pour l’aimantation OHLC, au pas de prix et au réticule, en px logiques. |

`SnapOptions::for_kind(kind)` construit les valeurs par défaut par outil : les outils à ancrages fixes reçoivent l’aimantation OHLC plus des pas de prix entiers (avec `bar_center = true` pour la famille des lignes horizontales et verticales), tandis que `Brush` désactive à la fois l’aimantation OHLC et l’aimantation au pas de prix pour que le trait glissé conserve son tracé brut. La priorité d’aimantation est réticule (dans la tolérance) → valeur OHLC la plus proche → pas de prix le plus proche → prix brut.

### Données structurées

`Overlay` est le modèle sérialisable stocké dans l’état du graphique :

| Champ | Type | Signification |
|---|---|---|
| `id` | `OverlayId` | Identifiant stable ; les nouveaux Overlays reçoivent des identifiants croissants à partir de 1. |
| `kind` | `OverlayKind` | Type d’outil, qui détermine le nombre d’ancrages et la géométrie. |
| `anchors` | `SmallVec<[DataPoint; 2]>` | Ancrages en coordonnées de données (`DataPoint { time_ms: f64, price: f64 }`, tous deux finis) ; les outils fixes exigent exactement `anchor_count()` ancrages, `Brush` accepte de 1 à 1024. |
| `text` | `Option<String>` | Requis pour `SimpleAnnotation` et `SimpleTag` (une seule ligne non vide, au plus 160 caractères) ; doit être absent pour tous les autres outils. |
| `style` | `OverlayStyle` | Apparence (voir ci-dessous). |
| `locked` | `bool` | État de verrouillage. |
| `visible` | `bool` | Visibilité. |

### Exemple de création

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay` valide le nombre d’ancrages, leur finitude et le style avant d’insérer quoi que ce soit ; en cas d’échec, l’état, la sélection et l’outil actif restent inchangés. Les outils textuels (`SimpleAnnotation`, `SimpleTag`) démarrent avec le texte d’espace réservé `"Text"` puis sont mis à jour avec `set_overlay_text`.

## Style

`OverlayStyle` contrôle l’apparence de chaque Overlay :

| Champ | Type | Règle et défaut |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)` (`0..8` dans la `series_palette` de 8 couleurs, défaut `Palette(0)`) ou `Custom(Color)` (tout RVBA sRGB). JSON : `{"palette":0}` ou `{"custom":{"r":1,"g":2,"b":3,"a":128}}`. |
| `line_width` | `f64` | Largeur de ligne en px logiques, `0.5..=8.0` ; défaut `1.5`. |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` (`Solid` par défaut ; JSON `"solid"` / `"dashed"` / `"dotted"`, lecture acceptant aussi `"Solid"` / `"Dashed"` / `"Dotted"`). `Dotted` trace `Dash { on: 1.5, off: 3.0 }` (SVG `stroke-dasharray="1.5 3"`). Tout `match` externe sur cet énum `#[non_exhaustive]` exige une branche `_`. |
| `fill` | `bool` | Défaut `true` ; seuls `Rect`, `Fibonacci`, `FibRetracement` et `ParallelChannel` l’utilisent. |
| `show_labels` | `bool` | Défaut `true` ; seuls `Fibonacci` et `FibRetracement` l’utilisent. |

`set_overlay_style(id, style, cx) -> bool` valide et applique un nouveau style ; un style invalide, un identifiant inconnu ou un objet verrouillé renvoie `false` sans modifier l’état. `set_overlay_text(id, text, cx) -> bool` met à jour le texte d’un Overlay textuel non verrouillé ; le texte doit être non vide, sur une seule ligne et compter au plus 160 caractères.

`OverlayColor::resolve(theme)` associe `Palette(index)` à `theme.series_palette[index % 8]` (protégé contre le dépassement) et renvoie `Custom(color)` tel quel. `OverlayColor::validate()` rejette `Palette(index)` pour `index >= 8` via `OverlayError::InvalidColorIndex` ; le RVBA de `Custom` est libre et le remplissage garde sa règle d’alpha fixe. L’ancien `color_index: 0` équivaut à `color: OverlayColor::Palette(0)`. Utilitaires hex : `parse_hex_color(&str) -> Result<Color, HexColorError>` rogne les espaces et n’accepte que `#RRGGBB` (alpha 255) ou `#RRGGBBAA` en hex ASCII, sinon `HexColorError::InvalidFormat` (sûr sur l’UTF-8 multioctet) ; `format_hex_color(Color) -> String` renvoie `#RRGGBB` en majuscules sans l’alpha.

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

Avec `ChartConfig::overlay_style_editor` activé, sélectionner un Overlay affiche le panneau de style en haut à droite. Il mesure `316 × 166` px logiques (`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, hauteur passée de `132` à `166`) avec une marge de `8`, et est masqué sous `332 × 182` de zone disponible ou quand la boîte de paramètres est ouverte.

- Le panneau compte 18 contrôles d’action (`controls.len() == 18`, `Close` en dernier) : 8 pastilles de palette, 3 boutons de style de ligne de même largeur (`Solid` / `Dashed` / `Dotted`), 3 préréglages d’épaisseur (`1.5`, `3.0`, `6.0`), remplissage, étiquettes de pourcentage et réinitialisation. `OverlayStyleEditorAction::SetCustomColor(Color)` applique une couleur personnalisée ; `SetLineWidth(width)` accepte toute valeur finie dans `0.5..=8.0` et renvoie `false` pour NaN ou hors bornes. Les contrôles non applicables ou sur objet verrouillé sont désactivés.
- La zone hex en bas (`OverlayStyleEditorLayout::hex_input_rect`) donne le focus au graphique au clic et part d’un tampon vide. Elle accepte `#RRGGBB` ou `#RRGGBBAA` (Entrée ajoute `#` s’il manque). Entrée valide valide et quitte la saisie ; une saisie invalide passe la bordure en rouge, reste en saisie et ne modifie pas l’Overlay. Backspace efface et réinitialise l’erreur, Échap annule. Pendant la saisie, Delete et les flèches sont consommées pour ne pas supprimer ni déplacer l’Overlay. Cliquer un autre bouton, fermer le panneau, changer la sélection, ouvrir la boîte de paramètres ou réduire la fenêtre jusqu’à masquer le panneau quitte la saisie. Sur un objet verrouillé, la zone hex est translucide et non cliquable.
- Méthodes hôte : `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` renvoie `Err` (sans effet) sur format invalide, `Ok(false)` sans sélection, sur objet verrouillé ou couleur inchangée, et `Ok(true)` après application d’une nouvelle couleur. Les lectures `overlay_style_hex_input_rect()` et `overlay_style_hex_input_state() -> Option<(&str, bool)>` (`(tampon, erreur)`) renvoient `None` quand le panneau est caché, jamais de tampon résiduel.

## Requêtes et suppression par lot

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` a un `Default` tout à `None` ; `matches(&Overlay) -> bool` fait le ET des champs `Some`. `view.overlay_ids(&filter) -> Vec<OverlayId>` renvoie les ids correspondants dans l’ordre de dessin, sans effet de bord.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` déduplique selon la première occurrence et renvoie `OverlayRemoval { removed, skipped_locked, skipped_unknown }`, chaque liste ordonnée par première apparition en entrée et sans doublon. Les objets verrouillés vont dans `skipped_locked` sans jamais être supprimés de force, les ids inconnus dans `skipped_unknown`. Seulement si `removed` n’est pas vide, une seule finalisation émet un seul `OverlaysChanged` et au plus un `SelectionChanged` (sélection vidée uniquement si l’Overlay sélectionné est supprimé), `OverlaysChanged` avant `SelectionChanged`. Entrée vide ou tout ignoré : aucun effet (ni revision, ni `notify`, ni événement, ni effacement du réticule ou du brouillon).
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` appelle `overlay_ids(&filter)` puis `remove_overlays`. Avec `locked: None`, les objets verrouillés correspondants apparaissent dans `skipped_locked` ; pour ne supprimer que les objets non verrouillés, passez `OverlayFilter { locked: Some(false), ..Default::default() }`. Contrairement à ces méthodes, `clear_overlays` supprime toujours de force tous les Overlays, verrouillés inclus.

## Barre d’outils

- Avec `overlay_toolbar = true` et `overlay_toolbar_groups = false` (valeur par défaut), la barre d’outils est une rangée à plat de 21 boutons (22 lorsque `theme_toggle` est activé) : Sélectionner, les 18 outils, Supprimer et Verrouiller, plus la bascule de thème facultative. Les boutons reviennent à la ligne selon la largeur disponible.
- Avec `overlay_toolbar_groups = true`, les 18 outils sont repliés en quatre groupes déroulants (Lignes, Niveaux, Formes, Texte) et le niveau supérieur ne conserve que Sélectionner, les quatre groupes, Supprimer, Verrouiller et le bouton de thème facultatif.
- Dans un menu de groupe déployé, ArrowDown / Tab avancent, ArrowUp / Shift+Tab reculent, Home / End sautent aux extrémités, Enter ou Space valide l’outil en surbrillance et Escape ferme le menu.
- La barre d’outils à plat et la barre d’outils groupée sont toutes deux facultatives ; les hôtes qui dessinent leur propre interface peuvent déclencher les mêmes actions par programme via `apply_overlay_toolbar_action`.

## Persistance avec overlay_store

`klinegp::overlay_store` enregistre et restaure les Overlays au format JSON versionné, qui ne contient que des coordonnées de données et le style, jamais de pixels d’écran ni d’indices de barres.

- `OVERLAY_FORMAT_VERSION` vaut `2` ; `serialize_overlays` écrit `"version": 2`, `"color": {"palette": ...}` (plus de `color_index` en sortie v2) et des styles de ligne snake_case `"solid"` / `"dashed"` / `"dotted"`. Le champ de version appartient à l’enveloppe, pas à chaque Overlay.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` valide d’abord chaque Overlay et produit l’enveloppe JSON ; un échec ne produit aucune sortie partielle.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` accepte les versions `1..=2` (`1` et `2`). La version `0` ou `> 2` renvoie `UnsupportedVersion { found, expected: 2 }`. La lecture v1 convertit `color_index` en `OverlayColor::Palette(...)` et accepte `"Solid"` / `"Dashed"` ; si `color` et `color_index` sont présents, `color` l’emporte. Le prochain `serialize_overlays` enregistre automatiquement au format v2.
- Les erreurs sont `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }` et `DuplicateId { index, id }`, de sorte que les versions inconnues, les Overlays invalides et les identifiants en double sont rejetés plutôt que réparés silencieusement.

En JSON v2, `OverlayId` est un nombre, `kind` garde des noms de variantes comme `"TrendLine"`, `line_style` est en snake_case et `color` est un objet ; `text` n’apparaît que sur les outils textuels :

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

Un aller-retour d’enregistrement/restauration tient en trois appels :

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

La persistance du texte JSON (un fichier, une colonne de base de données, des réglages de l’hôte) incombe à l’hôte ; `overlay_store` n’effectue aucune E/S.

## Limites

- Aucun enregistrement d’Overlay personnalisé : les 18 outils intégrés sont fixes ; les marqueurs d’événements sont une couche séparée et ne sont pas stockés dans `overlay_store`.
- Les outils textuels n’ont pas d’éditeur dans la zone de dessin, pas de prise en charge de la composition IME et aucun contrôle de police ou de taille ; le texte est du texte brut sur une seule ligne, fixé à 12 px, jusqu’à 160 caractères.
- `Brush` contient au plus 1024 ancrages et n’a ni poignées par point, ni sensibilité à la pression, ni gomme.
- Pas de multisélection, copie de style ni pile d’annulation. Les épaisseurs doivent être finies dans `0.5..=8.0` (préréglages 1.5 / 3 / 6 ou toute valeur de la plage via `SetLineWidth` ou le code) ; `OverlayColor::Custom` accepte tout RVBA, l’opacité du remplissage reste fixe et il n’y a pas de contrôle d’opacité globale séparé.
- La barre d’outils groupée n’ajoute ni regroupement personnalisé, ni réordonnancement, ni recherche.
- Les modifications de style, de texte et de verrouillage ne sont pas enregistrées automatiquement ; appelez `serialize_overlays` lorsque l’hôte veut les sauvegarder.

## Voir aussi

- [Fonctionnalités](capabilities.md) — la surface publique complète, y compris la couche séparée des marqueurs d’événements.
- [Indicateurs](indicators.md) — les instances d’indicateur qui partagent les panneaux et les panneaux de style.
- [Référence de l’API View](api-view.md) — tableaux de méthodes groupées pour les API Overlay et barre d’outils.
- [Démo Web](web-demo.md) — l’aperçu navigateur qui exerce interactivement les outils de dessin.
