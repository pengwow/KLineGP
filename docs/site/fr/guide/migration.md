---
title: Versions et compatibilité
description: Politique de versions, changements cassants de ChartEvent et Layer dans 0.2.0, nouvelles API de marqueurs d’événements et étapes de mise à niveau.
---

# Versions et compatibilité

KLineGP suit le versionnage sémantique. La version actuelle est `0.2.0` (2026-12-25) ; la première version publique était `0.1.0` (2026-12-22). Comme la version reste inférieure à 1.0, une version mineure peut inclure des changements d’API cassants. Cette page liste ce qui a changé dans `0.2.0`, quels changements cassent le code source et comment mettre à niveau un hôte.

## Politique de versions

- Les versions suivent `SemVer`. Avant `1.0.0`, les versions mineures peuvent inclure des changements d’API cassants, et les versions correctives sont réservées aux corrections.
- La version courante est `0.2.0` (publiée le 2026-12-25) ; la première version publique est `0.1.0` (publiée le 2026-12-22).
- L’historique des versions et les notes par version se trouvent dans le [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) du dépôt.
- Les signatures d’API de la version publiée sont publiées sur [docs.rs/klinegp](https://docs.rs/klinegp) et [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Changements cassants de 0.2.0

La version `0.2.0` ajoute la couche de marqueurs d’événements en lecture seule, ce qui introduit deux changements cassants au niveau source pour le code en aval qui filtre de manière exhaustive :

- `ChartEvent` gagne deux nouvelles variantes, `MarkersChanged` et `MarkerInteractionChanged`. Un `match` exhaustif en aval sur `ChartEvent` doit ajouter des branches pour les deux variantes ou une branche générique.
- `Layer` gagne une nouvelle variante `Marker`. Un `match` exhaustif en aval sur `Layer` doit ajouter une branche `Layer::Marker`. Les bulles de marqueur sont dessinées sur `Layer::Marker`, tandis que les lignes de rappel restent sur `Layer::Overlay` et les cartes de détail sur `Layer::Tooltip`.
- L’ordre de diffusion des événements est étendu, pas réordonné : les cinq types d’événements d’origine conservent leur ordre relatif, et les deux événements de marqueurs sont ajoutés après `OverlayToolChanged`, d’abord `MarkersChanged` puis `MarkerInteractionChanged`. L’instantané d’événements ne stocke que la révision des marqueurs et les ids d’interaction de marqueur.

## Ajouts de 0.2.0

- Types et assistants de marqueurs en lecture seule exportés à la fois par `klinegp-core` et par la façade `klinegp` : `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` et `Point`), `MarkerSide` (`Above` et `Below`), `MarkerStyle` (index de palette de thème 0..8), `MarkerDetail` et `MarkerError`, plus `validate_markers` et les assistants de disposition et de test de collision pour bulles, cartes et images.
- Nouvelles API de marqueurs de la vue :

| Méthode de la vue | Comportement |
|---|---|
| `markers` | Renvoie les marqueurs courants dans l’ordre de l’hôte ; vide tant que l’hôte n’a pas soumis de liste. |
| `replace_markers` | Valide et remplace de manière transactionnelle la liste complète de marqueurs ; une liste identique ne fait rien. |
| `clear_markers` | Efface les marqueurs ainsi que l’état de survol et de détail épinglé. |
| `hovered_marker` | Id de marqueur affichant actuellement un résumé au survol, s’il existe. |
| `active_marker` | Id de marqueur dont la carte de détail est épinglée, s’il existe. |
| `dismiss_marker_detail` | Ferme uniquement la carte de détail épinglée sans changer la liste de marqueurs. |

- L’atelier à graphique unique de `preview-web` affiche des marqueurs d’exemple synthétiques appartenant à l’hôte, étiquetés « Example markers · not strategy signals » / « 示例标记，非策略信号 ». La vue matricielle et l’aperçu de bureau sont inchangés.
- `0.2.0` ajoute aussi des éléments publics pour l’axe des prix à viewport étroit, dont `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` et des assistants de construction de scène avec le suffixe `_with_style`. La liste complète se trouve dans le CHANGELOG et sur docs.rs.

## Étapes de mise à niveau

1. Mettez à jour les versions des dépendances. Utilisez `klinegp = "0.2.0"` et fixez `gpui = "=0.3.0"` ; un hôte qui n’a besoin que du noyau de calcul peut dépendre uniquement de `klinegp-core = "0.2.0"`.
2. Corrigez les matchs exhaustifs sur `ChartEvent` en ajoutant les deux variantes de marqueur (ou une branche générique), et ajoutez une branche `Layer::Marker` à tout match exhaustif sur `Layer`.
3. Si vous n’utilisez pas les marqueurs d’événements, aucune autre modification n’est requise : vous ne recevez aucun nouvel événement ni primitive de scène, et le comportement existant de `SimpleAnnotation` / `SimpleTag`, des outils de dessin, de l’éditeur de style, de la barre d’outils groupée, du JSON `overlay_store` v1 et de `TooltipFormatter` reste inchangé.
4. Si vous voulez adopter les marqueurs, lisez [Marqueurs d’événements](markers.md) et [Événements](events.md), soumettez les données avec `replace_markers` et rappelez-vous que les marqueurs sont des données d’affichage en lecture seule qui ne sont pas écrites dans `overlay_store`.
5. Consultez le CHANGELOG et docs.rs pour la liste complète des ajouts. Le JSON `overlay_store` v1 ne nécessite aucune migration.

La correction du match exhaustif pour `ChartEvent` ressemble à ceci :

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilité et plateforme

- Chaîne d’outils : Rust 1.100.0 avec edition 2024. GPUI est fixé à `gpui = "=0.3.0"`.
- Vérification de l’environnement de version : macOS arm64 uniquement ; les autres plateformes n’ont pas été vérifiées.
- Licence : Apache-2.0.
- Persistance : le JSON `overlay_store` v1 est inchangé et ne nécessite aucune migration.

## Avant 0.1.0

Il n’existait aucune API publique antérieure, il n’y a donc aucun engagement de migration pour les versions antérieures à `0.1.0`.

## Voir aussi

- [Premiers pas](getting-started.md) — installer `0.2.0` et s’aligner sur la chaîne d’outils fixée.
- [Fonctionnalités](capabilities.md) — la surface complète des fonctionnalités et les limites connues.
- [Marqueurs d’événements](markers.md) — modèle de données, validation, interaction et limites des marqueurs.
- [Événements](events.md) — charges utiles de `ChartEvent`, ordre de diffusion et abonnements.
