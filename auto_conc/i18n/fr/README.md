# auto_conc

Ordonnancement concurrentiel adaptatif destiné aux appels simultanés multi-interfaces et multi-jetons, exécuté sur le temps d'exécution asynchrone mono-cœur [hio](https://docs.rs/hio).

Les seuils réels de limitation de débit des services en amont varient dynamiquement avec le temps et les quotas de clés ; un niveau de concurrence fixe gaspille soit le débit, soit provoque à répétition le déclenchement des limitations.

`auto_conc` sonde de manière indépendante le plafond de concurrence de chaque slot à partir de `1`, ajuste la fenêtre de façon progressive selon les tendances de latence du premier octet et les résultats de réponse, et bascule ou isole les slots en cas de limitation de débit ou de défaillance permanente.

## Utilisation

Linux active `hio/uring` par défaut. Si l'application active également `hio/epoll` et que le noyau ou le conteneur désactive `io_uring`, le runtime bascule automatiquement sur `epoll`. Pour n'utiliser que `epoll`, l'application doit désactiver les fonctionnalités par défaut de cette bibliothèque et de `hio`, puis activer `hio/epoll`.

```rust
//! Démonstration de planification adaptative mono-slot : acquisition d'un bail, signalement de la latence du premier octet, gestion du refroidissement de limitation et lecture d'un instantané
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // Demander le premier slot disponible avec la priorité New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Signaler le temps de premier octet dès la réception des premières données de réponse valides
    lease.on_first_byte(Duration::from_millis(120));
    // Simuler le déclenchement d'une limitation 429 sur ce slot et obtenir la durée de refroidissement recommandée
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Lors de la nouvelle tentative, ignorer les slots en refroidissement et planifier immédiatement sur un autre slot sain
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

Exemple d'exécution :

```bash
cargo run -p auto_conc --example sim
```

## Interface

### Hub

Centre de planification de concurrence adaptatif multi-slots.

- `Hub::new(slot_cnt, max_conc)` : crée un planificateur avec les paramètres par défaut, le nombre de slots spécifié et le plafond de concurrence global
- `Hub::with_cfg(slot_cnt, cfg)` : crée un planificateur avec une configuration `Cfg` personnalisée
- `acquire(prio, avoid)` : demande un bail de slot disponible selon la priorité, en sautant les slots de `avoid`, et renvoie `Acquire`
- `snap()` : renvoie un instantané global `HubSnap` (concurrence actuelle, nombre de flux entrants, fenêtre et `cap` actuels, pic historique, nombre d'attente, nombre de slots vivants, total de tokens cumulé)
- `slot_snap(slot)` : renvoie l'instantané `SlotSnap` du slot spécifié

### Cfg et DEFAULT_MAX

Configuration des paramètres du planificateur :

- `DEFAULT_MAX` : plafond de concurrence global par défaut `4096` (un slot unique commence toujours la sonde à `1`)
- `max_conc` : plafond total de concurrence global
- `probe_step` : intervalle minimal d'élargissement de fenêtre lorsque les données sont confirmées et que l'état est sain (par défaut `1s` ; s'il est défini à `0`, l'élargissement suit uniquement le rythme d'arrivée du premier octet)
- `base_cool` / `max_cool` : durée de base et de plafond du refroidissement en cas de limitation de débit (par défaut de `1s` à `30s`)
- `pace_gap` : espacement minimal entre deux paquets consécutifs sur le même slot (par défaut `25ms`)

### Acquire et Lease

- `Acquire::Lease(lease)` : bail de créneau acquis ; `slot()` renvoie l'index du créneau, `on_first_byte(ttft)` met à jour la référence de latence et déverrouille l'élargissement en démarrage rapide dès réception des premières données de réponse, `settle(outcome)` règle la requête courante et renvoie un indicateur de refroidissement
- `Acquire::Exhausted` : des slots vivants existent encore, mais tous sont couverts par `avoid`
- `Acquire::AllDead` : tous les slots sont définitivement désactivés (ou le nombre de slots est `0`)

Si `Lease` est abandonné sans avoir appelé `settle`, le quota est automatiquement restitué selon `Outcome::Abort`.

### Outcome

Retour de solde de requête :

- `Outcome::Ok { tok }` : requête réussie, tokens cumulés
- `Outcome::Congest { severity, retry_after, tok }` : limitation de débit, surcharge ou instabilité réseau, déclenche le repli de fenêtre et le refroidissement
- `Outcome::Abort` : annulation locale ou échec non lié à la congestion, restitue le slot sans réduire la fenêtre
- `Outcome::Dead { code }` : authentification ou quota définitivement expiré (ex. HTTP 401–403), isole définitivement le slot concerné

### Prio, Phase et SlotSet

- `Prio` : trois niveaux de priorité stricts pour la file de requêtes, dans l'ordre : `Retry` (nouvelle tentative), `Cont` (reprise multi-tours) et `New` (nouvelle tâche)
- `Phase` : phase de congestion du slot, comprenant `Idle`, `Fast` (démarrage rapide), `Probe`, `Cruise`, `Cool`, `Recover` et `Dead`
- `SlotSet` : bit-map compacte enregistrant les slots déjà tentés pour une requête donnée, jusqu'à `<= 64` slots entièrement en ligne sans allocation sur le tas

## Mécanismes

- Démarrage rapide piloté par les données : chaque créneau, après émission de sa première requête depuis l'état `Idle`, entre en phase `Fast`, démarre à `1` et ne conserve au plus qu'une seule requête in flight n'ayant pas encore reçu de données valides ; l'incrément de `1` et le lâcher de la prochaine concurrence n'interviennent qu'après réception des premières données de réponse ET qu'un intervalle d'au moins `probe_step` (par défaut `1` s, réglable à `0`) se soit écoulé depuis le dernier élargissement, jusqu'à l'apparition de la première congestion ou erreur
- Retrait ancré aux flux en vol : toute erreur transitoire survenant en phase `Fast` ou toute congestion ultérieure met immédiatement fin au démarrage rapide et déclenche le backoff ; les erreurs concurrentes d'une même génération ne décrémente la fenêtre qu'une seule fois, le plancher étant ancré au nombre de requêtes in flight ayant déjà reçu leurs premières données de réponse, afin d'éviter un effondrement en cascade de la fenêtre
- Récupération par sonde unitaire : à l'issue de la période de refroidissement, passage en phase `Recover` où l'on n'autorise qu'une seule requête non confirmée pour vérifier la récupération de l'amont ; dès réception des premières données de réponse, bascule en `Cruise` et déverroule l'intégralité de la fenêtre
- Files à trois niveaux O(1) et minuterie unique : utilisation de slabs de slots et d'un réveilleur temporel unique, le retrait en O(1) lors de l'annulation d'une tâche ou de l'abandon d'un Future en cas de dépassement de délai, sans fuite en arrière-plan
