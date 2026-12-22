# auto_conc

Planificador de concurrència adaptatiu per a crides concurrents amb múltiples interfícies i tokens, que s'executa sobre l'entorn d'execució asíncron d'un sol nucli [hio](https://docs.rs/hio).

El llindar real de limitació de velocitat dels serveis upstream sovint varia dinàmicament amb el temps i la quota de claus; una concurrència fixa o bé malbarata el rendiment o bé activa repetidament la limitació.

`auto_conc` sondeja de manera independent el límit de concurrència de cada ranura començant per `1`, ajusta suaument la finestra segons la tendència de la latència del primer byte i els resultats de les respostes, i canvia i aïlla les ranures quan hi ha limitació de velocitat o invalidació permanent.

## Ús

Linux activa per defecte `hio/uring`. Quan l'aplicació activa simultàniament `hio/epoll`, si el nucli o el contenedor desactiva `io_uring`, l'executor tornarà automàticament a `epoll`. Per utilitzar només `epoll`, l'aplicació ha de desactivar les característiques per defecte d'aquesta biblioteca i de `hio`, i activar `hio/epoll`.

```rust
//! Demostració de planificació adaptativa d'una sola ranura: obtenir un arrendament, informar del temps fins al primer byte, gestionar el refredament per limitació de velocitat i llegir una instantània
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

  // Sol·licita la primera ranura disponible amb prioritat New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Notificar puntualment el temps fins al primer byte en rebre el primer da de resposta vàlids
    lease.on_first_byte(Duration::from_millis(120));
    // Simula que aquesta ranura activa una limitació de velocitat 429 i obté la durada de refredament suggerida
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("ranura {slot} en retrocés, refredament={wait:?}");
  }

  // En reintentar, omet les ranures ja refredades i planifica immediatament una altra ranura saludable
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("reintent correcte a la ranura {slot}");
  }

  let snap = hub.snap();
  println!("pic={} capacitat={} tokens={}", snap.peak, snap.cap, snap.tok);
}
```

Executa l'exemple:

```bash
cargo run -p auto_conc --example sim
```

## Interfície

### Hub

Centre de planificació de concurrència adaptativa per a múltiples ranures.

- `Hub::new(slot_cnt, max_conc)`: crea el planificador amb paràmetres predeterminats, el nombre de ranures indicat i el límit global de concurrència
- `Hub::with_cfg(slot_cnt, cfg)`: crea el planificador amb un `Cfg` personalitzat
- `acquire(prio, avoid)`: sol·licita un arrendament de ranura disponible segons la prioritat, omet les ranures de `avoid` i retorna `Acquire`
- `snap()`: retorna una instantània resumida global `HubSnap` (concurrència actual, nombre de fluxos iniciats, finestra actual i `cap`, pic històric, nombre en cua, nombre de ranures vives i nombre acumulat de tokens)
- `slot_snap(slot)`: retorna la instantània `SlotSnap` de la ranura indicada

### Cfg i DEFAULT_MAX

Configuració dels paràmetres del planificador:

- `DEFAULT_MAX`: límit global de concurrència predeterminat `4096` (cada ranura encara comença a sondejar des de `1`)
- `max_conc`: límit global total de concurrència
- `probe_step`: interval mínim d'expansió de finestra quan les dades estan confirmades i són saludables (per defecte `1s`; si es posa a `0`, l'expansió segueix purament el ritme d'arribada del primer byte)
- `base_cool` / `max_cool`: durada base i durada màxima del refredament per limitació de velocitat (per defecte `1s` a `30s`)
- `pace_gap`: espai mínim entre enviaments consecutius en una mateixa ranura (per defecte `25ms`)

### Acquire i Lease

- `Acquire::Lease(lease)`: lloguer de ranura obtingut; `slot()` retorna el subíndex de la ranura, `on_first_byte(ttft)` actualitza la línia base de latència en rebre el primer da de resposta i desbloqueja l'expansió del llançament ràpid, `settle(outcome)` tanca la petició actual i retorna un avís de refredament
- `Acquire::Exhausted`: encara hi ha ranures vives, però totes estan cobertes per `avoid`
- `Acquire::AllDead`: totes les ranures estan desactivades permanentment (o el nombre de ranures és `0`)

Si es descarta un `Lease` abans de cridar `settle`, retorna la quota automàticament com a `Outcome::Abort`.

### Outcome

Retorn de liquidació de la sol·licitud:

- `Outcome::Ok { tok }`: sol·licitud correcta i acumulació del nombre de tokens
- `Outcome::Congest { severity, retry_after, tok }`: limitació de velocitat, sobrecàrrega o fluctuació de xarxa; activa la reducció de la finestra i el refredament
- `Outcome::Abort`: cancel·lació local o fallada no relacionada amb la congestió; només retorna la ranura sense reduir la finestra
- `Outcome::Dead { code }`: autenticació o quota permanentment invàlida (per exemple, HTTP 401–403); aïlla permanentment aquesta ranura

### Prio, Phase i SlotSet

- `Prio`: tres nivells de prioritat estricta a la cua de sol·licituds, en ordre `Retry` (reintent), `Cont` (continuació de diverses rondes) i `New` (tasca nova)
- `Phase`: fase de congestió del slot, inclou `Idle`, `Fast` (inici ràpid), `Probe`, `Cruise`, `Cool`, `Recover` i `Dead`
- `SlotSet`: mapa de bits compacte que registra les ranures provades en una sol·licitud; amb `<= 64` ranures tot és en línia i sense assignació al heap

## Mecanisme

- Llançament ràpid orientat per da: cada ranura, en sortir de `Idle` i emetre la primera petició, passa a la fase `Fast` començant des de `1`, mantenint com a màxim `1` petició en curs que encara no hagi rebut da vàlids; només en rebre el primer da de resposta i que hagin transcorregut almenys `probe_step` des de l'última expansió (per defecte `1` segon, es pot posar a `0`) s'afegeix `1` i es deixa passar el següent nivell de concurrència, fins que aparegui la primera congestió o error
- Retirada ancorada al flux actiu: qualsevol error transitori durant la fase `Fast` o congestió posterior provoca la terminació immediata del llançament ràpid i la retirada; els errors concurrents de la mateixa generació només redueixen la finestra una vegada, amb un llindar inferior ancorat al nombre de peticions en curs que ja han rebut el primer da de resposta, evitant un colapse en cascada de la reducció de finestra
- Recuperació amb sonda individual: un cop acaba el període de refredament, es passa a la fase `Recover`, on només es deixa passar `1` petició no confirmada per verificar la recuperació del proveïdor amunt; en rebre el primer da de resposta es transita a `Cruise` i es desbloqueja la finestra completa
- Cua O(1) de tres nivells i temporitzador únic: utilitza un slab de ranures i un únic despertador temporitzat; quan una tasca es cancel·la o es descarta un Future per temps d'espera, s'elimina en O(1) sense fuites en segon pla
