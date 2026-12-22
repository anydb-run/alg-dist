# auto_conc

Scheduler di concorrenza adattivo per chiamate concorrenti multi-interfaccia e multi-token, eseguito sul runtime asincrono single-core [hio](https://docs.rs/hio).

La soglia reale di rate limiting dei servizi upstream cambia spesso dinamicamente nel tempo e con la quota della chiave; un numero fisso di concorrenza o spreca throughput o attiva ripetutamente il rate limiting.

`auto_conc` sonda indipendentemente il limite di concorrenza per ogni slot partendo da `1`, regola gradualmente la finestra in base all'andamento della latenza al primo byte e ai risultati delle risposte, e cambia e isola gli slot in caso di rate limiting o invalidamento permanente.

## Utilizzo

Linux abilita di default `hio/uring`. Se un'applicazione abilita contemporaneamente `hio/epoll` e il kernel o il container disabilitano `io_uring`, durante l'esecuzione si effettua automaticamente un fallback a `epoll`. Quando si utilizza esclusivamente `epoll`, l'applicazione deve disabilitare le funzionalità predefinite di questa libreria e di `hio`, e abilitare `hio/epoll`.

```rust
//! Demo di scheduling adattivo a singolo slot:acquisizione del lease, report del tempo al primo byte, gestione del raffreddamento per rate limit e lettura dello snapshot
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

  // Richiedi il primo slot disponibile con priorità New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Segnala tempestivamente il TTFT al ricevimento del primo dato di risposta valido
    lease.on_first_byte(Duration::from_millis(120));
    // Simula il rate limit 429 su questo slot e ottieni la durata di raffreddamento consigliata
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // In caso di retry, salta gli slot in raffreddamento e pianifica immediatamente su un altro slot sano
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

Esecuzione dell'esempio:

```bash
cargo run -p auto_conc --example sim
```

## Interfaccia

### Hub

Centro di scheduling adattivo della concorrenza multi-slot.

- `Hub::new(slot_cnt, max_conc)`:crea lo scheduler con parametri predefiniti, numero di slot specificato e limite globale di concorrenza
- `Hub::with_cfg(slot_cnt, cfg)`:crea lo scheduler usando il `Cfg` personalizzato
- `acquire(prio, avoid)`:richiede una lease di slot disponibile in base alla priorità, salta gli slot in `avoid` e restituisce `Acquire`
- `snap()`:restituisce lo snapshot aggregato globale `HubSnap` (concorrenza attuale, numero di richieste entrate in volo, finestra attuale e `cap`, picco storico, numero in coda, numero di slot vivi, token cumulativi)
- `slot_snap(slot)`:restituisce lo snapshot `SlotSnap` dello slot specificato

### Cfg e DEFAULT_MAX

Configurazione dei parametri dello scheduler:

- `DEFAULT_MAX`:limite globale di concorrenza predefinito `4096` (un singolo slot parte comunque da `1` per la probe)
- `max_conc`:limite globale massimo di concorrenza
- `probe_step`: intervallo minimo di espansione della finestra quando i dati sono confermati e il sistema è sano (predefinito `1s`; impostato a `0` si espande puramente in base al ritmo di arrivo del primo byte)
- `base_cool` / `max_cool`:durata base e massima del raffreddamento per rate limit (predefinito da `1s` a `30s`)
- `pace_gap`:intervallo minimo tra invii consecutivi sullo stesso slot (predefinito `25ms`)

### Acquire e Lease

- `Acquire::Lease(lease)`: lease dello slot acquisito; `slot()` restituisce l'indice dello slot, `on_first_byte(ttft)` aggiorna la baseline di latenza e sblocca l'espansione del fast-start al ricevimento del primo dato di risposta, `settle(outcome)` chiude la presente richiesta e restituisce l'indicazione del cooldown
- `Acquire::Exhausted`:esistono ancora slot vivi, ma sono tutti coperti da `avoid`
- `Acquire::AllDead`:tutti gli slot sono stati disattivati in modo permanente (oppure il numero di slot è `0`)

`Lease`, se scartato prima di chiamare `settle`, restituisce automaticamente la quota secondo `Outcome::Abort`.

### Outcome

Feedback di conclusione della richiesta:

- `Outcome::Ok { tok }`:richiesta riuscita con accumulo del numero di token
- `Outcome::Congest { severity, retry_after, tok }`:rate limit, sovraccarico o jitter di rete, attiva la riduzione della finestra e il raffreddamento
- `Outcome::Abort`:annullamento locale o errore non da congestione, restituisce solo lo slot senza ridurre la finestra
- `Outcome::Dead { code }`:autenticazione o quota permanentemente non valide (ad es. HTTP 401–403), isola permanentemente questo slot

### Prio, Phase e SlotSet

- `Prio`:tre livelli di priorità rigorosa per la coda delle richieste, nell'ordine `Retry` (retry), `Cont` (continuazione multi-round) e `New` (nuovo task)
- `Phase`: fase di congestione dello slot, include `Idle`, `Fast` (avvio rapido), `Probe`, `Cruise`, `Cool`, `Recover` e `Dead`
- `SlotSet`:bitmap compatto che registra gli slot già tentati per una singola richiesta; con `<= 64` slot è tutto inline senza allocazione heap

## Meccanismo

- Fast-start guidato dai dati: ogni slot, dopo aver emesso la prima richiesta da `Idle`, entra nella fase `Fast` partendo da `1`, mantenendo al massimo `1` richiesta in-flight non ancora confermata con dati validi; si incrementa di `1` e si rilascia la successiva concorrenza solo dopo aver ricevuto il primo dato di risposta e dopo almeno `probe_step` (predefinito `1` s, impostabile a `0`) dall'ultima espansione, fino al primo episodio di congestione o errore
- Backoff ancorato in-stream: qualsiasi errore transitorio o congestione successiva durante la fase `Fast` interrompe immediatamente il fast-start e applica il backoff; gli errori concorrenti nella stessa generazione riducono la finestra solo una volta, il pavimento è ancorato al numero di richieste in-flight che hanno già ricevuto il primo dato di risposta, per evitare crolli a valanga in cascata
- Recupero con singola sonda: dopo il cooldown si entra nella fase `Recover`, si rilascia solo `1` richiesta non confermata per verificare il ripristino upstream; al ricevimento del primo dato di risposta si passa a `Cruise` e si sblocca l'intera finestra
- Coda a tre livelli O(1) e singolo timer:usa uno slab di slot e un singolo waker temporizzato; quando un task viene annullato o scartato per timeout del Future, la rimozione è O(1), senza leak in background
