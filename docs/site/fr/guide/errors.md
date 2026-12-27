---
title: Erreurs et validation
description: Énumérations d’erreurs publiques, points d’entrée de validation, drapeaux de nouvelle tentative et règles de repli lorsque les callbacks ou les données de l’hôte sont invalides.
---

# Erreurs et validation

Cette page est une référence rapide des types d’erreur publics et des points d’entrée de validation. KLineGP exprime les échecs par des valeurs de retour `Result`, `bool` et `Option` ; il n’y a pas de rappel d’erreur global ni de système de journalisation au niveau de la bibliothèque. L’hôte enregistre ou affiche l’erreur et réessaie quand l’erreur est marquée comme réessayable. Pour les définitions de types complètes et leur documentation, voir [docs.rs/klinegp](https://docs.rs/klinegp) et [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Points d’entrée de validation

| Point d’entrée | Type d’erreur |
|---|---|
| `Bar::validate()` et `Tick::validate()` | `BarError`, `TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` et `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` et `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`, `serialize_overlays`, `deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register` ; `IndicatorRegistry::build` et création ou mise à jour d’indicateurs personnalisés de la vue (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError` ; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |

## Types d’erreur par domaine

### Barres, ticks et séries

| Type d’erreur | Variantes |
|---|---|
| `BarError` | `NonFinite { field }`, `InvalidOhlc { open, high, low, close }`, `NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`, `NonFiniteVolume`, `NegativeVolumeDelta` |
| `SeriesError` | `Bar`, `NonIncreasingTimestamp { previous, got }`, `PrependNotOlder { existing_ts, got_ts }`, `InvalidTick`, `TurnoverLength { expected, got }`, `InvalidTurnover { index }` |

`BarError::NonFinite { field }` nomme le champ fautif (`open`, `high`, `low`, `close` ou `volume`). `InvalidOhlc` signale les quatre prix quand `high < max(open, close)` ou `low > min(open, close)`. `SeriesError` enveloppe `Bar` et `InvalidTick` de manière transparente et signale les incohérences d’horodatage et de montant avec les valeurs fautives.

### Indicateurs

| Type d’erreur | Variantes |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`, `NonFinite`, `NotInteger { index }`, `OutOfRange { index }`, `InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`, `Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`, `Invalid(String)` |

Les contraintes de relation portées par `InvalidRelation` incluent MACD `fast < slow`, SMA `weight <= period`, AO `short < long` et un facteur de départ SAR ne dépassant pas le facteur maximal. Appelez `IndicatorParamError::localized_message(locale)` pour obtenir un message localisé affichable dans le dialogue de paramètres.

### Overlays et persistance

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` rejette les valeurs hors de `0.5..=8.0`, et `InvalidColorIndex` rejette les indices de 8 ou plus.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`, et `OVERLAY_FORMAT_VERSION = 1`. `InvalidOverlay` porte l’`index` basé sur zéro et le `OverlayError` du cœur comme `source` ; les versions inconnues sont signalées au lieu d’être mises à niveau silencieusement.

### Marqueurs

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}` ; `validate_markers` vérifie aussi l’unicité des identifiants sur toute la liste.
- Limites de texte des marqueurs : `label` au plus 32 caractères, `title` de détail au plus 64, `summary` au plus 120, au plus 8 lignes de détail de 160 caractères chacune, et `color_index` inférieur à 8. Le texte n’est pas rogné ; un texte composé uniquement d’espaces et les caractères de contrôle sont rejetés.

### Chargement, échelles et SVG

- `LoadError { message, retryable }` ; la même paire apparaît dans `LoadStatus::Error { message, retryable }`. `retry_load` ne réessaie que quand `retryable` est vrai, et une nouvelle tentative est refusée sans chargeur.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}` ; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Les avertissements sont renvoyés avec l’échelle dégradée plutôt qu’en erreur.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}` ; `NotRendered` n’est produit par le point d’entrée de la vue que lorsqu’aucun cache de scène peint n’existe encore.

## Règles de dégradation et de repli

- **Formateurs :** un rappel d’étiquette d’axe qui renvoie un texte vide, uniquement composé d’espaces ou de caractères de contrôle revient à l’étiquette intégrée. Un `TooltipFormatter` qui renvoie une liste vide masque l’infobulle ; si une ligne conservée est vide ou contient des caractères de contrôle, tout le résultat revient aux sept lignes intégrées ; au plus les `MAX_TOOLTIP_LINES = 32` premières lignes sont conservées.
- **Marqueurs :** une ancre Bar qui n’est pas exactement touchée, une ancre Point hors de la zone de tracé, une bulle plus large que la zone de tracé ou un côté sans espace d’évitement font que ce marqueur est ignoré pour l’image courante seulement ; la liste de l’hôte reste inchangée. Les identifiants de survol ou épinglés périmés sont effacés automatiquement.
- **Chargement :** un conflit de génération écarte toute la réponse comme `LoadApply::Stale` ; une réponse dupliquée ou forgée sans requête en cours correspondante est `LoadApply::Ignored` sans effets de bord ; `Failed { retryable }` détermine si `retry_load` peut réessayer.
- **Axes :** un `AxisRange::Fixed` invalide revient à `Auto` ; une borne inférieure Log non positive ou une échelle Percent sans référence positive se dégrade en Linear avec un `ScaleWarning`. `add_y_axis` renvoie `false` pour un identifiant en double ou un panneau inconnu ; `create_indicator_on_axis` normalise un identifiant d’axe inconnu vers l’axe principal ; `convert_*_on_axis` renvoie `None` pour un axe inconnu sans repli.
- **Persistance :** `overlay_store` rejette les versions inconnues, les Overlays invalides, les identifiants en double et le JSON mal formé. `replace_overlays` et `replace_markers` valident d’abord toute la liste, de sorte qu’un échec laisse l’ancien état intact.
- **Points d’entrée sans `Result` :** `set_overlay_style`, `set_overlay_text` et les setters similaires renvoient `bool` et laissent l’état inchangé en cas d’échec ; `create_indicator` renvoie `None` pour une clé invalide ou un panneau inconnu.

## Conseils de gestion côté hôte

- Vérifiez `retryable` avant de proposer un nouvel essai ; un `LoadError` non réessayable doit être affiché comme une erreur permanente.
- Utilisez `IndicatorParamError::localized_message(locale)` pour afficher les erreurs de paramètres dans le dialogue de paramètres de l’indicateur.
- Sur `UnsupportedVersion`, n’écrasez pas silencieusement l’ancien fichier de l’utilisateur ; signalez les versions trouvée et attendue.
- Enregistrez le contexte de l’erreur (`index`, `id`, `field`, `kind`) pour pouvoir identifier l’élément fautif.
- Traitez les erreurs de données de l’hôte comme des échecs de validation d’entrée : rejetez le lot avant de le valider. Ne vous fiez pas à la journalisation de la bibliothèque ni aux hooks de panique.

## Limites

- Cette page ne liste que les types d’erreur publics et les conventions de validation ou de repli ; elle ne remplace pas la documentation API sur docs.rs.
- Certaines API d’exécution renvoient `bool` ou `Option` au lieu d’une erreur typée.
- `LoadError` ne porte que `message` et `retryable`.
- La bibliothèque ne fournit ni énumération de codes d’erreur ni système de journalisation centralisé.

## Voir aussi

- [Types de données de base](api-types.md) — `Bar`, `Tick`, `Series`, `Overlay`, `ChartMarker` et les types d’enveloppe.
- [Référence de l’API View](api-view.md) — types de retour des méthodes d’exécution.
- [Intégration des données](data-integration.md) — chargement, tickets de génération et issues de `LoadApply`.
- [Marqueurs d’événements](markers.md) — limites de texte et validation des marqueurs.
- [Dessin et Overlays](overlays.md) — validation des Overlays et persistance d’`overlay_store`.
