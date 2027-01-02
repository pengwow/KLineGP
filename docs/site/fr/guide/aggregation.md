---
title: Agrégation des ticks
description: "Agréger les ticks de transaction en barres OHLCV multi-périodes avec klinegp-agg : seaux fixes et calendaires, fuseaux horaires, problèmes, seed, turnover et instantanés."
---

# Agrégation des ticks

`klinegp-agg` est un crate facultatif et indépendant qui transforme des transactions `TradeTick` individuelles en valeurs OHLCV `Bar` pour une ou plusieurs `Period` configurées. Il est distinct des crates de graphiques : il ne rend rien, n’ouvre aucune connexion réseau et n’écrit rien dans `Series` ; l’hôte décide comment utiliser sa sortie.

## Vue d’ensemble

`TickAggregator` applique atomiquement chaque tick valide à toutes les périodes configurées et renvoie un `AggregationBatch` contenant un `PeriodUpdate` par période, dans l’ordre configuré. Chaque mise à jour porte la nouvelle barre en formation, son turnover accumulé et la barre précédente clôturée par un basculement (`closed`). Un tick ignoré rapporte un `TickIssue` et ne modifie aucun état.

- Déterministe : les mêmes ticks, la même configuration et le même fuseau horaire produisent toujours les mêmes barres et les mêmes problèmes.
- Multi-périodes : un tick peut mettre à jour ou faire basculer plusieurs périodes à la fois.
- Seaux fixes et calendaires : les durées nominales fixes s’alignent sur l’époque UTC ; les semaines, mois et années suivent les frontières locales du calendrier dans une `ChartTimeZone`.
- Problèmes explicites : les ticks invalides, hors session, en double ou hors ordre ont zéro effet de bord.
- Seed et instantané : chargez l’historique clôturé avec `seed` avant le premier `push`, et lisez la barre en formation ou la dernière barre clôturée avec `snapshot`.
- Le turnover est suivi séparément de `Bar` ; aucun champ n’est ajouté à `Bar`.

## Installation

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

Les dépendances directes du crate sont `klinegp-core` et `thiserror`. Sa compilation par défaut n’entraîne ni GPUI, ni TUI, ni `jiff`, ni aucune autre dépendance de fuseau horaire ; les dépendances transitives de `klinegp-core` elle-même (comme `serde`) s’appliquent toujours.

## Démarrage rapide

```rust
use std::sync::Arc;

use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick, TradingSession};
use klinegp_core::Period;

struct RegularSession;

impl TradingSession for RegularSession {
    fn is_open(&self, utc_ms: i64) -> bool {
        const OPEN: i64 = 9 * 3_600_000 + 30 * 60_000;
        const CLOSE: i64 = 16 * 3_600_000;
        let time_of_day = utc_ms.rem_euclid(24 * 3_600_000);
        (OPEN..CLOSE).contains(&time_of_day)
    }
}

fn main() {
    let config = AggregationConfig::new([Period::Min1, Period::Min5, Period::Hour1])
        .with_session(Arc::new(RegularSession));
    let mut agg = TickAggregator::new(config).expect("valid periods");

    let batch = agg.push(TradeTick {
        ts_ms: 1_704_188_400_000, // 2024-01-02T09:40:00Z
        price: 102.0,
        volume: 10.0,
        turnover: None, // falls back to price * volume
    });
    assert_eq!(batch.updates.len(), 3);
    let min5 = batch
        .updates
        .iter()
        .find(|update| update.period == Period::Min5)
        .expect("Min5 is configured");
    println!("Min5 ts={} close={} turnover={}", min5.bar.ts, min5.bar.close, min5.turnover);
}
```

`AggregationConfig::new(periods)` utilise par défaut `ChartTimeZone::fixed(TimeZoneOffset::UTC)` et aucune session ; utilisez `with_timezone` pour changer les seaux calendaires et `with_session` pour filtrer les horodatages des ticks. L’exemple du dépôt couvre le basculement multi-périodes, l’historique amorcé, un tick hors session rejeté et la semaine IANA avec changement d’heure :

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

Tous les éléments publics sont exportés depuis la racine du crate (`klinegp_agg`).

| Élément | Type | Rôle |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | struct | Une transaction. `ts_ms` est en millisecondes UTC ; `price` et `volume` doivent être finis et non négatifs ; `turnover: Some(_)` doit être fini et non négatif, et `None` retombe sur `price * volume`. |
| `TradingSession` | trait | `is_open(&self, utc_ms: i64) -> bool` filtre les horodatages des ticks ; `None` signifie toujours ouvert. Il ne modifie pas les frontières des seaux. |
| `AggregationConfig` | struct | Champs publics `periods`, `timezone` et `session` ; `new(periods)` utilise UTC par défaut sans session, avec les constructeurs `with_timezone` et `with_session`. |
| `TickAggregator` | struct | `new(config)` valide les périodes ; `config()`, `seed(period, bars)`, `push(tick)` et `snapshot(period)`. |
| `AggregationBatch` | struct | `updates: Vec<PeriodUpdate>` dans l’ordre configuré (vide si ignoré) et `issued: TickDisposition`. |
| `PeriodUpdate` | struct | `period`, la `bar` en formation courante, son `turnover`, et `closed: Option<ClosedBar>`. |
| `ClosedBar` | struct | La `bar` finale et le `turnover` d’une barre clôturée par un basculement. |
| `TickDisposition` | enum | `Applied` ou `Ignored(TickIssue)`. |
| `TickIssue` | enum | `OutOfOrder`, `Duplicate`, `NotTradingTime` ou `InvalidTick(TickField)`. |
| `TickField` | enum | `Price`, `Volume` ou `Turnover`. |
| `AggregationConfigError` | enum | `EmptyPeriods`, `DuplicatePeriod(period)` ou `InvalidPeriod(period)` issus de `TickAggregator::new`. |
| `SeedError` | enum | `UnknownPeriod`, `AlreadyStarted`, `AlreadySeeded`, `InvalidBar`, `NotAligned` ou `NotIncreasing`. |

`TickIssue`, `TickField`, `TickDisposition`, `AggregationConfigError` et `SeedError` sont `#[non_exhaustive]`, donc les correspondances externes nécessitent une branche joker.

## Sémantique des seaux

### Durées nominales fixes

Les périodes à durée nominale positive (`Second1`/`Second5`/`Second15`/`Second30`, `Min1`/`Min5`/`Min15`/`Min30`, `Hour1`/`Hour4`, `Day1` et les plages `Custom` en secondes/minutes/heures/jours) s’alignent sur l’époque UTC : le début du seau est `ts_ms.div_euclid(nominal_ms) * nominal_ms`. Le fuseau horaire configuré ne change jamais ces seaux. `Day1` est un seau UTC fixe de 24 heures, pas un jour local ni un jour de bourse.

### Périodes calendaires

`Week1`, `Month1`, `Year1` et les plages `Custom` de semaine/mois/année d’au moins une unité suivent les frontières locales du calendrier dans la `ChartTimeZone` configurée (UTC fixe par défaut). Les semaines commencent le lundi à 00:00 local, les mois le jour 1 à 00:00 local et les années le 1er janvier à 00:00 local.

### DST et instant le plus précoce

Le `bar.ts` d’un seau calendaire est l’instant UTC le plus précoce dont l’heure murale locale tombe dans le seau. Lorsqu’un début de seau n’existe pas localement à cause d’un saut en avant, le seau commence au premier instant après le saut ; lorsqu’une heure locale se répète lors d’un retour en arrière, l’occurrence la plus précoce est utilisée. Un seau `Week1` peut donc durer 167 ou 169 heures autour d’une transition.

### Ancrages personnalisés

Les plages calendaires `Custom` regroupent des unités consécutives à partir d’ancrages fixes : les semaines comptent depuis le 1969-12-29 (le lundi de la semaine contenant le 1970-01-01), les mois depuis 1970-01 et les années depuis 1970. Une plage de `0`, une plage fixe qui déborde ou une période sans sémantique fixe ou calendaire est rejetée avec `AggregationConfigError::InvalidPeriod`.

L’arithmétique des seaux utilise des intermédiaires `i128` et est bornée à la plage `i64`, ainsi des horodatages `i64` arbitraires ne paniquent ni ne débordent. Les seaux vides ne produisent pas de barres : une barre n’est créée que lorsqu’un tick atterrit pour la première fois dans ce seau.

## Problèmes

`push` vérifie dans un ordre fixe : validation des champs, session, doublon, hors ordre ou seau clôturé, puis application. Toute défaillance renvoie `TickDisposition::Ignored(issue)` avec des `updates` vides et laisse chaque composant d’état intact, y compris le dernier horodatage et le dernier tick appliqués, les barres en formation et le turnover. Les ticks valides suivants continuent de fonctionner normalement.

| Problème | Quand |
| --- | --- |
| `InvalidTick(TickField)` | Un champ n’est pas fini ou est négatif. Le premier champ invalide dans l’ordre `Price`, puis `Volume`, puis `Turnover` est signalé. |
| `NotTradingTime` | Le `TradingSession::is_open` configuré a renvoyé `false` pour l’horodatage du tick. |
| `Duplicate` | Le tick répète exactement le tick appliqué précédent pour `ts_ms`, `price`, `volume` et `turnover`. Des ticks dans la même milliseconde avec des champs différents sont des transactions distinctes. |
| `OutOfOrder` | `ts_ms` est antérieur au dernier horodatage appliqué, ou le seau d’une période configurée est antérieur au dernier seau de cette période, ou égale à son seau clôturé ou amorcé alors qu’aucune barre en formation n’existe. |

Tout `push`, même ignoré, démarre l’agrégateur : un `seed` ultérieur renvoie `SeedError::AlreadyStarted`.

## Seed

`seed(period, bars)` charge des barres historiques clôturées avant le premier `push`, au plus une fois par période configurée. Chaque barre est validée dans l’ordre : `Bar::validate`, puis un `ts` strictement croissant, puis `ts == bucket_start` pour la période et le fuseau horaire configurés. La première défaillance renvoie une `SeedError` et n’écrit rien.

```rust
use klinegp_agg::{AggregationConfig, TickAggregator};
use klinegp_core::{Bar, Period};

let mut agg = TickAggregator::new(AggregationConfig::new([Period::Min5]))
    .expect("valid aggregation config");
agg.seed(
    Period::Min5,
    &[Bar {
        ts: 1_704_188_100_000, // 2024-01-02T09:35:00Z, aligned to a 5-minute bucket
        open: 100.5,
        high: 102.0,
        low: 100.0,
        close: 101.5,
        volume: 120.0,
    }],
)
.expect("aligned seed bars");
```

Après un seed réussi, la dernière barre est traitée comme la barre clôturée la plus récente. `snapshot(period)` la renvoie jusqu’à ce qu’une nouvelle barre en formation s’ouvre, et les ticks dans ce seau amorcé sont `OutOfOrder` ; un tick dans un seau plus récent ouvre une barre en formation avec `closed = None`. Une tranche vide marque la période comme amorcée sans modifier son état.

`snapshot(period)` renvoie la barre en formation courante, sinon la barre clôturée ou amorcée la plus récente. Une période inconnue ou non amorcée renvoie `None`.

## Turnover et câblage Series

Chaque tick contribue à hauteur de `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)` à la barre en formation de chaque période configurée. `PeriodUpdate.turnover` est le total courant de la barre en formation et `ClosedBar.turnover` est le total final de la barre clôturée ; une nouvelle barre en formation repart du tick qui l’a ouverte.

Les valeurs de turnover sont non négatives et jamais NaN. Elles sont finies pour des grandeurs normales, mais des entrées finies extrêmes dont le produit ou la somme cumulée déborde `f64` donnent `+infinity` sans paniquer ; la finitude n’est pas une garantie stricte.

`Bar` conserve ses champs existants. Le crate n’appelle jamais les API GPUI, TUI ou `Series` : l’hôte décide d’écrire ou non `PeriodUpdate.bar` dans sa `Series` et de stocker `turnover` dans la colonne latérale de chiffre d’affaires (turnover) de `Series` (par exemple avec `Series::set_turnover`). Les barres et le turnover appartiennent sinon à l’hôte.

## Fonctionnalité `iana-timezone`

La fonctionnalité `iana-timezone` est désactivée par défaut et transmet `klinegp-core/iana-timezone` ; le crate lui-même ne dépend pas de `jiff`. Activez-la lorsque les seaux calendaires doivent suivre les zones IANA et les règles DST :

```sh
cargo add klinegp-agg --features iana-timezone
```

```rust
use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick};
use klinegp_core::{ChartTimeZone, Period};

let zone = ChartTimeZone::iana("America/New_York").expect("bundled IANA zone");
let mut agg = TickAggregator::new(
    AggregationConfig::new([Period::Week1]).with_timezone(zone),
)
.expect("valid aggregation config");
let batch = agg.push(TradeTick {
    ts_ms: 1_710_054_000_000, // 2024-03-10T07:00:00Z, Sunday 03:00 EDT
    price: 100.0,
    volume: 1.0,
    turnover: None,
});
assert_eq!(batch.updates[0].bar.ts, 1_709_528_400_000);
```

Dans la semaine DST du 2024-03-10, le premier tick ci-dessus atterrit dans un seau `Week1` qui commence le lundi local 2024-03-04 à 00:00 EST, soit 2024-03-04T05:00:00Z (`1_709_528_400_000`). La semaine suivante commence le lundi local 2024-03-11 à 00:00 EDT, 2024-03-11T04:00:00Z (`1_710_129_600_000`), la semaine dure donc 167 heures. Les transitions passées/futures utilisent la même règle de l’instant le plus précoce.

Sans la fonctionnalité, les décalages fixes et les implémentations `TimeZoneResolver` personnalisées pilotent toujours les seaux calendaires, mais `ChartTimeZone::iana` est indisponible et les compilations par défaut n’ajoutent aucune dépendance `jiff`.

## Limites et non-objectifs

- Aucun calendrier de bourse, table de jours fériés, attribution de jour de bourse ou découpage de sessions nocturnes intégré. `TradingSession` filtre uniquement les horodatages individuels des ticks et ne redéfinit jamais les frontières des seaux.
- Aucun flux de données de marché, client réseau, protocole d’échange ni mise à jour en ligne de la base de données des fuseaux horaires.
- Aucune persistance, sérialisation ni point de contrôle de l’état de l’agrégateur, et aucun routage multi-symbole ou multi-flux.
- Aucune intégration GPUI/TUI, aucun rendu ni interface ; l’agrégateur est sans affichage.
- Aucune écriture dans `Series` : l’hôte possède le stockage des barres et du turnover.
- Aucun appariement d’ordres, aucune position ni contrôle de risque.
- Les seaux vides ne sont pas remplis de barres synthétiques, et chaque période n’expose qu’une barre en formation ; `snapshot` renvoie une barre sans turnover.

Voir aussi : [Fonctionnalités](capabilities.md), [Premiers pas](getting-started.md), [Intégration des données](data-integration.md), [Axes et formatage](axes-and-formatting.md), [Versions et compatibilité](migration.md).
