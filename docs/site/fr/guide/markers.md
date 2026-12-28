---
title: Marqueurs d’événements
description: Marqueurs d’événements en lecture seule appartenant à l’hôte — modèle de données ChartMarker, validation, disposition, interaction et limites.
---

# Marqueurs d’événements

La couche de marqueurs d’événements dessine des annotations facultatives en lecture seule que l’hôte possède et fournit. Les marqueurs sont des données d’affichage dessinées sur le panneau de prix principal. Ils sont totalement distincts d’`Overlay`, de la barre d’outils de dessin et d’`overlay_store`, et ne portent aucune sémantique intégrée d’achat, de vente, d’ordre ou de stratégie.

## Positionnement

- L’hôte possède les données de marqueurs et transmet une liste complète à la vue. Rien n’est affiché tant que l’hôte n’appelle pas `replace_markers`.
- Les marqueurs sont des données d’affichage pures et n’entrent jamais dans la liste d’`Overlay`, les outils de dessin ni `overlay_store`.
- Les marqueurs sont dessinés uniquement sur le panneau de prix principal. Les panneaux d’indicateurs, les panneaux de volume et les autres panneaux ne rendent pas de marqueurs.
- La vue n’attribue jamais d’ids de marqueur, ne réécrit pas la liste, ne la trie pas et ne la persiste pas ; l’hôte attribue les ids et conserve son propre ordre.

## Modèle de données

`ChartMarker` est l’unité de données. Ses champs sont :

| Champ | Type | Signification |
|---|---|---|
| `id` | `MarkerId` | Identifiant stable attribué par l’hôte (`MarkerId(pub u64)`) ; il doit être unique dans la liste. |
| `anchor` | `MarkerAnchor` | Point d’attache de la bulle : le point haut ou bas d’une barre, ou un point exact de temps et de prix. |
| `label` | `String` | Texte court affiché dans la bulle. |
| `style` | `MarkerStyle` | Sélection de couleur dans la palette du thème. |
| `detail` | `Option<MarkerDetail>` | Texte structuré facultatif pour le résumé au survol et le détail épinglé ; les marqueurs sans détail ne sont pas interactifs. |

`MarkerAnchor` choisit l’un des deux modes d’attache :

| Variante | Champs | Signification |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | S’attache au plus haut ou au plus bas de la barre dont l’horodatage vaut exactement `time_ms`. Si aucune barre de la `Series` courante n’a exactement cet horodatage, le marqueur est ignoré pour cette image seulement. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | S’attache à un point exact de temps continu et de prix en utilisant l’échelle de prix principale. |

Types de support :

- `MarkerSide::{Above, Below}` place la bulle au-dessus ou au-dessous de l’ancrage ; un ancrage `Bar` utilise le plus haut de la barre pour `Above` et son plus bas pour `Below`.
- `MarkerStyle { color_index: u8 }` indexe la `series_palette` de 8 couleurs du thème et doit être dans `0..8` ; la valeur par défaut est 0.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` contient le texte de la carte. Un `title` absent revient sur le `label` du marqueur ; un `summary` absent utilise la première entrée de `lines` ; au moins un élément de texte doit être présent.

`ChartMarker::new(id, anchor, label)` construit et valide un marqueur avec un style par défaut et sans détail. `with_style` et `with_detail` attachent le style et le détail ; `validate()` vérifie chaque champ.

## Limites de validation

| Règle | Limite |
|---|---|
| Id de marqueur | Unique dans la liste ; les ids en double échouent avec `MarkerError::DuplicateId`. |
| Libellé de bulle | Texte sur une seule ligne, non vide et sans caractères de contrôle, au plus 32 caractères. |
| Titre du détail | Au plus 64 caractères. |
| Résumé du détail | Au plus 120 caractères. |
| Lignes du détail | Au plus 8 entrées, chacune au plus 160 caractères. |
| Index de couleur | `color_index < 8` ; sinon `MarkerError::InvalidColorIndex`. |
| Nombres d’ancrage | `time_ms` et `price` doivent être finis ; sinon `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` valide chaque marqueur et rejette les ids en double, en renvoyant la première erreur. Les erreurs peuvent désigner les champs par `MarkerTextField::{Label, Title, Summary, DetailLine}` et `MarkerAnchorField::{TimeMs, Price}`.

| Variante `MarkerError` | Signification |
|---|---|
| `DuplicateId { id }` | Le même `MarkerId` apparaît plus d’une fois dans la liste. |
| `InvalidLabel` | Le libellé est vide, composé uniquement d’espaces, sur plusieurs lignes ou contient des caractères de contrôle. |
| `InvalidDetail` | Le détail ne contient aucun texte, une ligne vide ou avec caractère de contrôle, ou trop de lignes. |
| `TextTooLong { field, max_chars }` | Un champ de texte dépasse sa limite de caractères. |
| `InvalidColorIndex { color_index }` | L’index de palette est supérieur ou égal à 8. |
| `NonFiniteAnchor { field }` | Une coordonnée d’ancrage n’est pas finie. |

## Soumission et validation

| Méthode de la vue | Comportement |
|---|---|
| `replace_markers(markers, cx)` | Valide d’abord la liste complète avec `validate_markers` et renvoie `Result<(), MarkerError>`. En cas d’échec, les anciens marqueurs, l’état d’interaction, le cache et les événements restent inchangés. Une liste identique ne fait rien. En cas de succès, la révision des marqueurs augmente ; les ids survolés ou épinglés ne survivent que si l’id existe encore et possède encore un `MarkerDetail`, et un marqueur épinglé existant efface le marqueur survolé. |
| `clear_markers(cx)` | Efface tous les marqueurs ainsi que l’état de survol et d’épinglage ; renvoie `false` quand la liste est déjà vide. |
| `markers()` | Renvoie les marqueurs courants dans l’ordre de l’hôte ; vide tant que `replace_markers` n’est pas appelé. |
| `hovered_marker()` | Id de marqueur affichant actuellement un résumé au survol, ou `None`. |
| `active_marker()` | Id de marqueur dont la carte de détail est épinglée, ou `None`. |
| `dismiss_marker_detail(cx)` | Ferme uniquement la carte de détail épinglée ; renvoie `false` quand aucun marqueur n’est épinglé. Elle ne modifie pas la liste de marqueurs et ne définit pas de marqueur survolé. |

- La validation est transactionnelle : la vue calcule et valide toute la liste avant de toucher à un état, ainsi un seul marqueur invalide rejette la soumission entière.
- La vue conserve l’ordre de l’hôte et ne réattribue ni ne réordonne jamais les ids.
- Une soumission réussie invalide le cache de scène, demande un nouveau rendu et émet les événements de marqueur appropriés.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_style(MarkerStyle { color_index: 3 })
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## Disposition et évitement des collisions

- Les métriques de bulle sont fixes : police 12 px, hauteur 22 px, marge intérieure gauche et droite 8 px, rayon d’arrondi 11 px, espace de 8 px jusqu’à l’ancrage, espacement d’empilement de 4 px du même côté, retrait de 4 px par rapport aux bords de la zone de tracé et ligne de rappel de 1 px.
- Les bulles du même côté sont disposées de manière déterministe dans l’ordre de l’hôte ; quand une bulle entrerait en collision, les bulles suivantes de la liste s’éloignent davantage vers l’extérieur.
- Un marqueur est ignoré pour l’image courante quand il n’y a pas de position valide, que la barre exacte n’existe pas, que l’ancrage tombe hors de la zone de tracé ou que la bulle est plus large que la zone de tracé. L’ignorance ne modifie jamais la liste de l’hôte.
- Les bulles n’évitent que les autres bulles. Elles peuvent recouvrir des bougies, des lignes d’indicateur, des graduations d’axe ou la légende.
- La carte de détail utilise des largeurs de texte estimées avec retour à la ligne et troncature ; elle ne défile pas. Sa largeur maximale est `MARKER_CARD_MAX_WIDTH` (320 px logiques), en outre limitée par la largeur de la zone de tracé.

## Interaction

- Seuls les marqueurs dotés d’un `MarkerDetail` sont interactifs. Les marqueurs sans détail dessinent quand même leur bulle mais ignorent le survol et le clic.
- Survoler une bulle interactive affiche une carte de résumé. Un clic gauche épingle le marqueur et ouvre la carte complète avec le titre, le résumé et chaque ligne de détail.
- Cliquer sur une autre bulle interactive bascule le marqueur épinglé. Cliquer sur la bulle actuellement épinglée la désépingle et revient au survol.
- Un clic à l’intérieur de la carte est consommé et garde la carte ouverte. Un clic à l’extérieur ou `Escape` ferme la carte épinglée.
- Tant qu’une carte de marqueur est visible, l’infobulle OHLC est supprimée ; après la fermeture de la carte, le `TooltipFormatter` d’origine revient.
- Quitter le pointeur ou perdre le focus efface uniquement le survol et conserve le marqueur épinglé.
- Quand un marqueur est supprimé, perd son détail ou ne peut pas être dessiné, l’état de survol ou d’épinglage invalide est effacé sans réécrire la liste de l’hôte.

## Règles de cession

L’interaction des marqueurs cède devant les interactions plus prioritaires :

- Un outil de dessin actif, des objets ou poignées d’Overlay et toute session active de dessin ou de glissement.
- Le glissement d’un séparateur entre panneaux, une boîte de dialogue de paramètres ouverte et le panneau de style des Overlays.
- Un menu groupé de la barre d’outils déployé.

Tant que l’une de ces interactions est active, le survol est effacé et les clics passent par le chemin normal de test de collision.

## Événements

Les changements de marqueurs sont rapportés par deux variantes de `ChartEvent` :

- `MarkersChanged { markers: Vec<ChartMarker> }` est émis quand `replace_markers` ou `clear_markers` change réellement la liste.
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` est émis quand l’état de survol ou d’épinglage change.

Consultez [Événements](events.md) pour les charges utiles, l’ordre de diffusion et les API d’abonnement. Les hôtes qui n’appellent jamais `replace_markers` ne reçoivent aucun événement de marqueur.

## Limites

- Les marqueurs sont en lecture seule : il n’y a ni création, ni édition, ni glissement, ni suppression de marqueur depuis le graphique.
- Les marqueurs se dessinent uniquement sur le panneau de prix principal ; les panneaux d’indicateurs et les autres panneaux ne sont pas pris en charge.
- Aucune icône ni image, forme personnalisée, couleur RVB arbitraire, texte enrichi ou animation n’est pris en charge ; seul l’index de palette à 8 couleurs est disponible.
- Aucune navigation clavier par marqueur, ni focus Tab, ni sémantique d’accessibilité n’est fournie, et les marqueurs ne peuvent pas être ouverts ni sélectionnés par programme.
- Les marqueurs ne sont pas écrits dans `overlay_store`. Après un changement de `Series`, l’hôte doit soumettre à nouveau les marqueurs selon la sémantique temporelle ; les ancrages périmés sont ignorés pour l’image.
- Le texte des cartes utilise des largeurs estimées et la troncature, sans défilement ; les marqueurs denses peuvent être ignorés aux bords de la zone de tracé.

## Voir aussi

- [Événements](events.md) — les douze événements de graphique et la façon dont les événements de marqueur sont diffusés.
- [Dessin et Overlays](overlays.md) — objets dessinés par l’utilisateur, distincts des marqueurs en lecture seule.
- [Fonctionnalités](capabilities.md) — la surface complète des fonctionnalités et les limites globales.
- [Référence de l’API View](api-view.md) — les méthodes groupées de marqueurs sur `KLineChartView`.
