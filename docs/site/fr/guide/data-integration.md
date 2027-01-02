---
title: Intégration des données
description: Modèle de données, périodes, pagination asynchrone avec DataLoader, push_tick, abonnements en temps réel, changement de symbole et de période, et pièges courants.
---

# Intégration des données

Toutes les données de marché sont fournies par l’hôte. KLineGP stocke, valide, agrège et dessine les barres et les ticks, mais n’inclut aucun flux de données de marché ni client réseau. `DataLoader` peut implémenter facultativement `subscribe` pour les mises à jour temps réel ; la vue gère alors la session d’abonnement et applique les ticks et les barres complètes reçus. Cette page couvre le modèle de données (`Bar`, `Tick`, `Series`, `Period`), le chargement asynchrone de l’historique via `DataLoader`, `push_tick` et les abonnements en temps réel, le changement de symbole et de période, et les pièges qui bloquent le plus souvent les intégrations hôtes. Pour monter la vue elle-même, commencez par [Intégration](embedding.md).

## Modèle de données

### Bar

Un `Bar` est une barre OHLCV en unités numériques brutes ; sa disposition mémoire est fixée à 48 octets.

| Champ | Type | Unité et règle |
|---|---|---|
| `ts` | `i64` | Heure de début de la barre en millisecondes UTC. La stricte croissance est vérifiée par `Series`, pas par `Bar` seul. |
| `open` | `f64` | Prix d’ouverture en unités de prix brutes. |
| `high` | `f64` | Prix le plus haut en unités de prix brutes. |
| `low` | `f64` | Prix le plus bas en unités de prix brutes. |
| `close` | `f64` | Prix de clôture en unités de prix brutes. |
| `volume` | `f64` | Volume en unités de volume brutes ; doit être non négatif. |

`Bar::validate` (exécuté aussi dès qu’une barre entre dans `Series`) impose :

- chaque champ flottant (`open`, `high`, `low`, `close`, `volume`) doit être fini ;
- `volume >= 0` ;
- `high >= max(open, close)` et `low <= min(open, close)`.

Les prix ne sont pas tenus d’être positifs. `ts` doit être strictement croissant au sein d’une série ; cette règle appartient à `Series`, de sorte qu’une barre seule peut être construite avant que ses voisines soient connues.

### Tick

Un `Tick` est un incrément de marché que le flux amont a déjà aligné sur un intervalle de barre.

| Champ | Type | Unité et règle |
|---|---|---|
| `ts` | `i64` | Heure de début de l’intervalle de barre en millisecondes UTC, alignée en amont. |
| `price` | `f64` | Prix de transaction en unités de prix brutes ; doit être fini. |
| `volume_delta` | `f64` | Incrément de volume de ce tick ; doit être fini et non négatif. |

`Tick::validate` rejette les prix non finis, les incréments de volume non finis et les incréments négatifs. La bibliothèque n’arrondit jamais l’horodatage d’un tick sur une frontière de période ; voir les pièges en fin de page.

### Series

`Series` est le conteneur que la vue dessine : un tableau de barres clôturées strictement croissant dans le temps, plus au plus une barre en formation (la plus récente, encore ouverte).

- Construction : `Series::new(symbol, period)` crée une série vide (`revision = 0`, `epoch = 0`) ; `Series::from_closed(symbol, period, bars)` la construit à partir de barres clôturées ; `Series::from_closed_with_turnover(symbol, period, bars, turnover)` attache en plus la colonne de chiffre d’affaires alignée. Les deux constructeurs sont atomiques : toute barre ou valeur de chiffre d’affaires invalide fait échouer l’appel entier et aucune série partielle n’est renvoyée.
- Lecture : `len()` compte les barres clôturées et la barre en formation, `len_closed()` ne compte que les barres clôturées, `is_empty()` est vrai quand ni l’une ni l’autre n’existe ; `get(index)` indexe d’abord les barres clôturées puis la barre en formation, `last()` privilégie la barre en formation, `closed()` renvoie la tranche des barres clôturées et `forming()` la barre en formation facultative.
- Colonne latérale de chiffre d’affaires : une colonne facultative par barre, alignée sur chaque barre (clôturées + en formation). Les positions inconnues sont stockées en `NaN` ; les valeurs connues se lisent avec `turnover_at(index)`, qui renvoie `None` pour un indice hors limites, une colonne absente ou une position inconnue. `set_turnover(Option<Vec<f64>>)` définit ou efface la colonne ; les valeurs fournies doivent être finies et non négatives, et la longueur doit correspondre au nombre de barres.
- Versionnage : `revision()` s’incrémente à chaque mutation effective (ajout, mise à jour de tick, préfixage, changement de chiffre d’affaires). `epoch()` est l’origine historique : il s’incrémente lorsque de l’historique plus ancien est préfixé ou lorsque la colonne de chiffre d’affaires change (y compris le premier appel `append_closed_with_turnover` qui établit la colonne latérale), ce qui signale aux indicateurs de tout reconstruire. L’ajout de barres plus récentes seul ne change jamais `epoch()`, sauf si cet ajout est le premier appel `append_closed_with_turnover` établissant la colonne latérale.
- La période est une métadonnée : `Series` stocke `Period` uniquement pour l’affichage et la sémantique des requêtes ; elle n’agrège pas les ticks en intervalles.

## Périodes

`Period` est une enum `#[non_exhaustive]`. Outre les variantes d’origine `Min1`, `Min5`, `Min15`, `Min30`, `Hour1`, `Hour4`, `Day1`, `Week1` et `Month1`, elle définit `Second1`, `Second5`, `Second15`, `Second30`, `Year1` et `Custom(PeriodSpec)`. Tous les horodatages de la bibliothèque sont en millisecondes UTC. `Period` n’est qu’une métadonnée pour la sémantique des requêtes et de l’affichage : `Series` n’aligne pas les ticks sur les limites de période et ne les agrège pas en barres ; l’hôte fournit des barres déjà regroupées pour la période demandée.

`PeriodSpec { unit: PeriodUnit, span: u32 }` associe une plage à `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}`. Par exemple, `Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()` renvoie `2m`, tandis que `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })` formate les libellés d’heure UTC en `HH:mm:ss`.

| Variantes | Exemples de `label()` | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d` | `Some(...)` avec des longueurs fixes en millisecondes |
| `Week1`, `Month1`, `Year1` | `1w`, `1M`, `1Y` | `None` ; dépend du calendrier |
| `Second1`, `Second5`, `Second15`, `Second30` | `1s`, `5s`, `15s`, `30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}` suivi du suffixe d’unité (`s`, `m`, `h`, `d`, `w`, `M`, `Y`) | `Some(...)` uniquement pour Second/Minute/Hour/Day avec une plage non nulle et sans débordement ; `None` pour Week/Month/Year, une plage nulle ou un débordement |

`nominal_ms()` renvoie `None` pour `Week1` / `Month1` / `Year1`, ainsi que pour les unités personnalisées `Week` / `Month` / `Year`, une plage nulle ou un débordement. `is_intraday()` est vrai pour toutes les variantes en secondes, minutes et heures, et pour les plages personnalisées dont l’unité est Second, Minute ou Hour avec `span >= 1`. `label()` renvoie le libellé court indiqué dans le tableau, par exemple `15s`, `1Y` ou `2m`. Les périodes personnalisées sont sérialisées dans la forme externe étiquetée par défaut `{"Custom":{"unit":"Minute","span":2}}` ; les valeurs JSON existantes telles que `"Min1"` restent lisibles.

## Chargement de l’historique

### Le trait DataLoader

```rust
pub trait DataLoader: Send + Sync {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>;

    // Optional: the default returns None, meaning real-time subscription is unsupported.
    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        None
    }
}
```

`BoxFuture<T>` est `Pin<Box<dyn Future<Output = T> + Send + 'static>>`. La bibliothèque ne dépend d’aucune exécution asynchrone : l’hôte peut implémenter `load` avec un pool de threads, un minuteur d’exécuteur ou un faux synchrone renvoyant un futur déjà prêt.

`LoadRequest` décrit une page :

| Champ | Type | Signification |
|---|---|---|
| `symbol` | `SymbolId` | Symbole à charger. |
| `period` | `Period` | Période de barre à charger. |
| `before_ts` | `Option<i64>` | Ne demander que les barres strictement antérieures à cet horodatage en millisecondes UTC ; `None` demande la page la plus récente. |
| `limit` | `usize` | Nombre maximal de barres sur cette page. |

`LoadResponse` renvoie la page :

| Champ | Type | Signification |
|---|---|---|
| `bars` | `Vec<Bar>` | Une page de barres clôturées, strictement croissantes dans le temps. |
| `turnover` | `Option<Vec<f64>>` | Colonne de chiffre d’affaires facultative, de même longueur que `bars`, chaque valeur finie et non négative ; `None` signifie que cette page ne porte pas de colonne. |
| `has_more_older` | `bool` | Indique s’il existe un historique plus ancien pour continuer la pagination. |

`LoadError { message, retryable }` distingue les échecs de transport réessayables des échecs définitifs (par exemple un symbole inconnu). `LoadResponse::new(bars, has_more_older)` est un raccourci pour une réponse sans chiffre d’affaires.

### Génération, tickets, statut et résultats d’application

- `LoadKind` vaut `Latest` (la page la plus récente remplace toute la série) ou `Older` (une page plus ancienne est préfixée à la tête de la série).
- Un `RequestTicket { generation, kind, request }` est émis pour chaque requête. La réponse doit être renvoyée avec le même ticket.
- `LoadStatus` vaut `Idle` (aucune requête encore émise), `Loading`, `Loaded` ou `Error { message, retryable }` ; `is_loading()` et `error()` sont des accesseurs de commodité.
- `LoadApply` est le résultat de l’application d’une réponse : `Stale` (génération différente : la réponse entière est écartée et rien ne change), `Ignored` (génération identique mais aucune requête en cours correspondante, par exemple une réponse en double ou forgée : aucun effet de bord), `Replaced { has_more_older }`, `Prepended { count, has_more_older }` ou `Failed { retryable }`.
- Sémantique de génération : `load_latest`, `switch_symbol`, `switch_period` et une nouvelle tentative Latest avancent chacun la génération. Une nouvelle tentative Older conserve la génération lorsqu’elle peut réessayer la même page ancienne. Toute réponse dont la génération du ticket ne correspond plus est écartée comme `Stale`, de sorte qu’une page tardive d’un symbole ou d’une période précédente ne peut jamais reparaître sur le graphique. Une réponse dont la génération correspond mais sans requête en cours est ignorée sans effet de bord.

Les hôtes ne doivent jamais appeler eux-mêmes `DataLoader::load` et pousser les barres dans `Series`. Laissez la vue piloter la requête et renvoyez le résultat via `apply_load_result`, le seul endroit qui respecte les tickets et met à jour ensemble série, indicateurs, statut et fenêtre d’affichage. Pour une réponse Latest, `Series` est reconstruite à partir de la page (avec `turnover` s’il est fourni) ; des barres invalides font échouer le chargement en `Error` réessayable et laissent la série existante intacte. Pour une réponse Older, seules les barres strictement plus anciennes que la barre la plus ancienne actuelle sont conservées et préfixées ; préfixer `count` barres décale la fenêtre d’affichage de `count` vers la droite pour que le contenu visible reste en place.

### Pagination, nouvelle tentative et méthodes de la vue

- `DEFAULT_LOAD_LIMIT = 500` barres par page. `ChartConfig::load_page_size` le remplace ; `0` revient à la valeur par défaut.
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0` : lorsque le bord droit de la fenêtre d’affichage arrive à moins d’une barre de la position de défilement la plus à gauche autorisée, la vue demande automatiquement une page plus ancienne, à condition que le statut soit `Loaded`, que `has_more_older` soit vrai, qu’aucune requête plus ancienne ne soit en cours et que le suivi automatique soit désactivé. La demande automatique est réarmée dès que la fenêtre d’affichage quitte à nouveau le bord gauche.
- Méthodes de la vue : `set_loader(Arc<dyn DataLoader>)` installe le chargeur ; `load_latest(cx)` demande la page la plus récente ; `load_older(cx)` demande une page plus ancienne ; `retry_load(cx)` réessaie le dernier échec réessayable ; `switch_symbol(symbol, cx)` et `switch_period(period, cx)` changent la session ; `has_more_older()`, `load_status()`, `loader_generation()`, `is_loading_latest()` et `is_loading_older()` rapportent l’état du contrôleur.
- `load_latest` renvoie `false` quand aucun chargeur n’est installé. `load_older` renvoie `true` uniquement quand le statut est `Loaded`, que `has_more_older` est vrai, que la série n’est pas vide et qu’aucune requête plus ancienne n’est en cours. `retry_load` renvoie `false` quand aucun chargeur n’est installé ou que l’erreur courante n’est pas réessayable.
- Tant qu’une requête Latest est en cours, le graphique dessine une bannière de chargement. Un échec réessayable dessine une bannière de nouvelle tentative ; `load_retry_rect()` et `load_banner_layout()` exposent sa géométrie (la zone cliquable de nouvelle tentative n’est pas `None`). Cliquer sur la bannière appelle `retry_load`.

### Exemple minimal de chargeur

```rust
use std::sync::Arc;
use klinegp_core::Bar;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};

struct StaticLoader {
    bars: Vec<Bar>,
}

impl DataLoader for StaticLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // Move the request parameters and data into the `'static` future first;
        // a real implementation queries the feed by symbol/period/before_ts.
        let mut bars = self.bars.clone();
        let limit = req.limit;
        let has_more_older = req.before_ts.is_some();
        Box::pin(async move {
            bars.truncate(limit);
            Ok(LoadResponse::new(bars, has_more_older))
        })
    }
}

// Inside a host update closure once the view exists:
view.set_loader(Arc::new(StaticLoader { bars }));
view.load_latest(cx);
```

La vue lance la requête, conserve le ticket et applique la réponse lorsque le futur se résout. Si l’hôte change plus tard de symbole ou de période pendant que cette requête est en cours, la réponse arrive avec une génération obsolète et est écartée comme `Stale`.

## Ticks en temps réel

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>` transmet à `Series::apply_tick` :

| `TickOutcome` | Signification |
|---|---|
| `UpdatedForming` | Même intervalle que la barre en formation actuelle : `high = max`, `low = min`, `close = price`, `volume += volume_delta` ; `open` et `ts` restent inchangés. |
| `RolledForming` | Le tick est plus tardif que la barre en formation actuelle : l’ancienne barre en formation se clôt et passe dans le tableau des barres clôturées, et le tick démarre une nouvelle barre en formation avec `open = high = low = close = price`. |
| `StartedForming` | Il n’y avait pas de barre en formation et le tick est plus tardif que la dernière barre clôturée (ou il n’y a aucune barre clôturée) : le tick crée la première barre en formation. |
| `Dropped(DropReason)` | Le tick est écarté et la série est inchangée. |

`DropReason` explique l’écartement :

- `StaleLowerTs { tick_ts, forming_ts }` : l’horodatage du tick est antérieur à l’heure de début de l’intervalle en formation actuel.
- `AlreadyClosed { tick_ts, last_closed_ts }` : il n’y a pas de barre en formation et l’horodatage du tick n’est pas plus tardif que l’heure de début de la dernière barre clôturée.

Deux règles comptent pour les hôtes :

1. **`push_tick` ne redessine pas.** Un tick valide marque seulement la vue comme sale et incrémente le compteur de mises à jour temps réel en attente ; il n’appelle pas `cx.notify()`. L’hôte déclenche lui-même le redessin, typiquement en appelant `cx.notify()` sur sa propre entité juste après avoir poussé des ticks dans le même rappel de mise à jour ou de minuteur. Le paint préparatoire suivant consomme l’indicateur de saleté, synchronise les indicateurs de façon incrémentielle et reconstruit la scène seulement si nécessaire. `is_realtime_dirty()` expose cet indicateur.
2. **Les ticks écartés ou invalides ne changent rien.** Un tick écarté laisse `revision` et toutes les données de barres intactes. Un tick avec un prix non fini, ou un `volume_delta` non fini ou négatif, renvoie `Err(SeriesError::InvalidTick)` et laisse aussi la série intacte.

```rust
use klinegp_core::{Tick, TickOutcome};

// `ts` must already be aligned to the start of the bar bucket by the feed adapter.
let tick = Tick {
    ts: 1_704_067_260_000,
    price: 101.25,
    volume_delta: 12.0,
};
match view.push_tick(tick) {
    Ok(TickOutcome::UpdatedForming) => { /* same bucket: forming bar merged */ }
    Ok(TickOutcome::RolledForming) => { /* previous forming bar closed, new one started */ }
    Ok(TickOutcome::StartedForming) => { /* first forming bar created */ }
    Ok(TickOutcome::Dropped(reason)) => { /* stale or already-closed tick; state unchanged */ }
    Err(error) => { /* invalid tick; series unchanged */ }
}

// push_tick never notifies the view. The host schedules the repaint itself:
cx.notify();
```

## Abonnements en temps réel

`DataLoader::subscribe` est un contrat temps réel facultatif. Son implémentation par défaut renvoie `None`, de sorte que les chargeurs existants qui n’implémentent que `load` continuent de compiler et se comportent comme avant. Un chargeur qui veut pousser des mises à jour en direct implémente `subscribe` ; la vue l’appelle avec le symbole et la période courants lorsqu’elle a besoin d’un abonnement.

| Type | Rôle |
|---|---|
| `SubscribeRequest` | Paramètres d’abonnement `{ symbol, period }` pour le symbole et la période actuellement affichés. |
| `RealtimeSink` | Émetteur thread-safe créé par la vue. Le chargeur appelle `send(update)` depuis son thread de flux ; `send` ne bloque pas l’interface et renvoie `Err(RealtimeSinkClosed)` une fois l’abonnement arrêté ou remplacé. |
| `RealtimeUpdate` | Une mise à jour : `Tick(Tick)` pour un tick aligné sur l’intervalle, ou `Bar(RealtimeBar)` pour une barre complète. |
| `RealtimeBar` | `{ bar: Bar, turnover: Option<f64> }`. Avec `Some`, le chiffre d’affaires est écrit pour la barre en formation (la colonne est créée si nécessaire) ; avec `None`, la position courante du chiffre d’affaires reste inchangée. |
| `RealtimeSubscription` | Handle renvoyé à la fin du futur d’abonnement. `unsubscribe(&self)` arrête le flux, est idempotent, appelable depuis n’importe quel thread et ne doit pas bloquer sur des E/S réseau. |
| `RealtimeSubscribeFuture` | Futur boxé renvoyé par `subscribe` ; il se résout en `Result<Box<dyn RealtimeSubscription>, LoadError>`. |

`RealtimeStatus` est une énumération `#[non_exhaustive]` à cinq états : `Idle` (aucune session d’abonnement), `Unsupported` (`subscribe` du chargeur a renvoyé `None`), `Subscribing` (le futur d’abonnement est en attente), `Subscribed` (les mises à jour circulent par le sink) et `Error { message, retryable }` (échec de l’abonnement ou canal de mises à jour fermé).

### Contrôle manuel et cycle de vie automatique

`realtime_status()` renvoie le `RealtimeStatus` courant. `restart_realtime(cx)` détruit toute session courante et démarre un nouvel abonnement pour le symbole et la période courants ; il renvoie `true` lorsque le chargeur a accepté la requête. Sans chargeur ou avec une série vide, il aboutit à `Idle` et renvoie `false` ; lorsque le chargeur n’implémente pas `subscribe`, il passe à `Unsupported` et renvoie `false`. `stop_realtime(cx)` arrête la session, libère ses ressources et renvoie si quelque chose a réellement été arrêté.

La vue gère aussi les abonnements automatiquement :

- Un chargement Latest réussi démarre un abonnement pour les nouvelles données dès que la série n’est pas vide et que le chargeur implémente `subscribe`. `load_latest`, `switch_symbol`, `switch_period`, `set_data`, `set_loader`, un `retry_load` Latest et la destruction de la vue détruisent d’abord la session précédente. `load_older` et une nouvelle tentative Older laissent l’abonnement courant intact.
- Un abonnement échoué ou non pris en charge ne modifie jamais `LoadStatus` ni les données de `Series`. Une erreur d’abonnement ou un canal de mises à jour fermé devient `Error { message, retryable }` ; appelez `restart_realtime(cx)` pour vous réabonner.
- Après destruction ou remplacement, les anciens sinks échouent avec `RealtimeSinkClosed` et ne peuvent pas contaminer la nouvelle session. Un futur d’abonnement qui se termine après le remplacement de sa session est immédiatement désabonné et n’écrase pas le statut courant.
- `Unsupported` n’est pas réessayé automatiquement ; appelez `restart_realtime(cx)` après avoir installé un chargeur qui prend en charge `subscribe`.

### Application des mises à jour et sémantique des barres

La vue vide les mises à jour en attente par lots sur l’exécuteur de l’interface. Dans un lot, les mises à jour sont appliquées dans l’ordre d’arrivée via `Series::apply_tick` ou `Series::apply_bar` ; seules les mises à jour valides et non écartées marquent la vue comme sale et incrémentent le compteur de mises à jour temps réel en attente. Un lot se termine par une seule émission d’événements et au plus une notification de redessin ; les mises à jour invalides, obsolètes ou écartées ne changent rien et ne paniquent pas. Le sink ne bloque jamais l’interface : les envois sont mis en file sans attendre une image, l’hôte contrôle le débit d’envoi, et un envoi réussi n’est pas silencieusement perdu.

`push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError>` transmet à `Series::apply_bar` et, comme `push_tick`, ne notifie pas la vue ; l’hôte planifie le prochain redessin. Sémantique de `Series::apply_bar` :

- Avec une barre en formation : une barre de même `ts` remplace entièrement la barre en formation (`UpdatedForming`, sans fusion `max`/`min`) ; une barre plus tardive clôture l’ancienne barre en formation telle quelle et en démarre une nouvelle (`RolledForming`) ; une barre plus ancienne est écartée avec `StaleLowerTs { bar_ts, forming_ts }`.
- Sans barre en formation : une barre dont le `ts` n’est pas plus tardif que la dernière barre clôturée est écartée avec `AlreadyClosed { bar_ts, last_closed_ts }` ; sinon elle démarre la première barre en formation (`StartedForming`).
- `BarOutcome` est `UpdatedForming`, `RolledForming`, `StartedForming` ou `Dropped(BarDropReason)`. La barre et le `turnover` explicite sont validés avant toute mutation ; une barre écartée ou invalide laisse la série et sa `revision` inchangées.
- La colonne latérale de chiffre d’affaires suit la barre en formation : la première valeur `Some` crée la colonne pour les barres historiques (les positions inconnues valent `NaN`) et avance `epoch` ; les valeurs `Some` suivantes écrasent la position de formation courante, `None` conserve la valeur existante, et une nouvelle barre en formation ajoute une position inconnue. Les barres clôturées ne sont jamais réécrites.

Une implémentation minimale de `subscribe` sans aucune runtime asynchrone :

```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use klinegp_core::loader::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeSink,
    RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate, SubscribeRequest,
};
use klinegp_core::{Bar, RealtimeBar};

struct DemoLoader;

struct DemoSubscription {
    stop: Arc<AtomicBool>,
}

impl RealtimeSubscription for DemoSubscription {
    fn unsubscribe(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl DataLoader for DemoLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // A non-empty Latest page lets the view start the subscription automatically.
        let bars = vec![Bar {
            ts: 1_704_067_200_000,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        }];
        Box::pin(async move { Ok(LoadResponse::new(bars, false)) })
    }

    fn subscribe(
        &self,
        _req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let mut ts = 1_704_067_260_000_i64;
            while !thread_stop.load(Ordering::SeqCst) {
                let update = RealtimeUpdate::Bar(RealtimeBar {
                    bar: Bar {
                        ts,
                        open: 100.0,
                        high: 101.0,
                        low: 99.0,
                        close: 100.5,
                        volume: 10.0,
                    },
                    turnover: Some(1_000.0),
                });
                if sink.send(update).is_err() {
                    break; // Unsubscribed or replaced: the sink is closed.
                }
                ts += 60_000;
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let subscription: Box<dyn RealtimeSubscription> = Box::new(DemoSubscription { stop });
        Some(Box::pin(async move { Ok(subscription) }))
    }
}
```

Avec ce chargeur installé, `view.set_loader(Arc::new(DemoLoader)); view.load_latest(cx);` charge la première page et démarre automatiquement l’abonnement dès que la réponse Latest réussit avec une série non vide. Le thread de flux envoie les mises à jour via le sink jusqu’à ce que `unsubscribe` pose l’indicateur d’arrêt ou que `send` renvoie `RealtimeSinkClosed`.

## Changement de symbole et de période

`switch_symbol(symbol, cx)` et `switch_period(period, cx)` exigent un chargeur installé avec `set_loader` ; sans lui, ils renvoient `false` et laissent la vue inchangée. En cas de succès, la vue :

- avance la génération pour que toute réponse en cours soit écartée (aucune réapparition des anciennes données) ;
- remplace immédiatement la série par une `Series::new(symbol, period)` vide — les anciennes barres disparaissent, il n’existe aucun mode « conserver les anciennes données jusqu’à l’arrivée de la nouvelle page » ;
- reconstruit tous les indicateurs sur la série vide ;
- réinitialise la fenêtre d’affichage sur le suivi automatique du bord droit, efface le réticule et l’état transitoire d’interaction, et ferme toute boîte de dialogue de paramètres ouverte ;
- lance la requête Latest pour le nouveau symbole ou la nouvelle période.

Aucune API supplémentaire n’est exposée pour des sélecteurs de symboles élaborés ; l’hôte décide d’où viennent les symboles et les périodes et appelle ces deux méthodes.

## Limites et pièges courants

- **Les ticks ne sont pas alignés sur les intervalles.** `Series` n’arrondit jamais l’horodatage d’un tick sur une frontière de période. Alignez `ts` sur le début de l’intervalle en amont, sinon un tick arrivant quelques secondes après le début d’une barre d’une minute ouvrira un second intervalle.
- **Réponses obsolètes ou désordonnées.** Respectez `generation` et `RequestTicket` ; ne contournez pas `apply_load_result` et n’écrivez pas les résultats directement dans `Series`. Les réponses tardives après un changement sont `Stale` par conception. Les réponses en double ou forgées sans requête en cours sont `Ignored` sans effet de bord.
- **Démarrage depuis une série vide.** Utilisez `Series::new` avec `set_data(series, cx)`, ou démarrez vide et appelez `load_latest`. `set_data` réinitialise le contrôleur de chargement à `Idle` tout en gardant la génération monotone, afin qu’une ancienne réponse en cours ne puisse jamais s’appliquer aux nouvelles données.
- **Les nombres non finis et le volume négatif sont rejetés.** NaN ou infini dans l’OHLCV, volume négatif, incréments de tick négatifs et horodatages non croissants sont refusés plutôt que réparés. Validez les données de l’hôte avant de les confier à la bibliothèque ; les pages Latest invalides apparaissent comme un `Error` réessayable.
- **Fuseau horaire.** `Bar.ts` et `Tick.ts` sont toujours en millisecondes UTC ; les fuseaux n’affectent que le texte affiché et `TimeLabelContext.timezone`. Définissez une `ChartTimeZone` au niveau du graphique (décalage fixe, résolveur hôte ou IANA avec la feature `iana-timezone`) et activez `show_timezone_suffix` dans `DisplayOptions` pour les suffixes d’infobulle. Les libellés et infobulles se résolvent par horodatage, si bien que les changements d’heure et l’heure répétée au retour à l’hiver sont affichés par barre ; il n’y a ni alignement des barres sur l’heure locale ni gestion des sessions de trading.
- **Les pages plus anciennes sont filtrées par le temps.** Une réponse Older n’apporte que des barres strictement plus anciennes que la barre la plus ancienne actuelle. Si rien de plus ancien n’est renvoyé, `has_more_older` devient faux et aucune barre n’est préfixée.
- **Aucun flux, aucun client réseau, aucun minuteur.** La bibliothèque n’ouvre jamais elle-même de socket, ne fait pas de scrutation et ne se réabonne pas. L’hôte possède la connectivité, les nouvelles tentatives au niveau du transport (à exposer comme `LoadError { retryable: true }` pour pouvoir utiliser la nouvelle tentative de la bannière intégrée) et l’implémentation réelle de `subscribe` ; la vue ne pilote la session d’abonnement que lorsque `DataLoader::subscribe` est implémenté.

## Voir aussi

- [Intégration](embedding.md) — monter la vue et le cycle de vie des mises à jour de l’hôte.
- [Indicateurs](indicators.md) — comment les instances d’indicateur sont reconstruites lorsque les données de la série changent.
- [Référence de l’API View](api-view.md) — signatures groupées pour les méthodes de données et de chargement.
