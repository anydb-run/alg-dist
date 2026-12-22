# auto_conc

Un planificator adaptiv de concurență pentru apeluri concurente pe mai multe interfețe și cu mai multe token-uri, care rulează pe runtime-ul asincron cu un singur nucleu [hio](https://docs.rs/hio).

Pragurile reale de limitare a traficului la serviciile din amonte variază dinamic în funcție de timp și de cotele de chei; un număr fix de concurență fie risipește lățimea de bandă, fie declanșează repetat limitarea.

`auto_conc` explorează independent pragul de concurență pentru fiecare slot, pornind de la `1`, ajustează fluid fereastra pe baza tendinței latenței primului octet și a rezultatelor răspunsurilor, iar în caz de limitare sau invalidare permanentă comută și izolează sloturile.

## Utilizare

Linux activează implicit `hio/uring`. După ce o aplicație activează simultan `hio/epoll`, dacă nucleul sau containerul dezactivează `io_uring`, la rulare se va reveni automat la `epoll`. Când se utilizează doar `epoll`, aplicația trebuie să dezactiveze funcționalitățile implicite ale acestei biblioteci și ale `hio` și să activeze `hio/epoll`.

```rust
//! Demo de programare adaptivă pentru un singur slot: obținere leasing, raportare latență prim octet, procesare răcire la limitare și citire instantanee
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

  // Solicit primul slot disponibil cu prioritate New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Raportează prompt timpul primului octet la primirea primelor date valide de răspuns
    lease.on_first_byte(Duration::from_millis(120));
    // Simulează declanșarea limitării 429 pentru acest slot și obține durata recomandată de răcire
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // La reîncercare, sare peste sloturile deja răcîte și programăm imediat pe alt slot sănătos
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

Rulare exemplu:

```bash
cargo run -p auto_conc --example sim
```

## Interfață

### Hub

Centru de programare adaptivă a concurenței pentru multiple sloturi.

- `Hub::new(slot_cnt, max_conc)`: creează programatorul cu parametrii impliciti, numărul specificat de sloturi și plafonul global de concurență
- `Hub::with_cfg(slot_cnt, cfg)`: creează programatorul folosind un `Cfg` personalizat
- `acquire(prio, avoid)`: solicită un leasing pentru un slot disponibil conform priorității, ignoră sloturile din `avoid` și returnează `Acquire`
- `snap()`: returnează instantaneul global `HubSnap` (concurență curentă, numărul de solicitări în flux, fereastra curentă și `cap`, vârf istoric, număr de elemente în coadă, număr de sloturi active, total token-uri acumulat)
- `slot_snap(slot)`: returnează instantaneul `SlotSnap` pentru slotul specificat

### Cfg și DEFAULT_MAX

Configurarea parametrilor programatorului:

- `DEFAULT_MAX`: plafonul implicit de concurență globală `4096` (un singur slot pornește totuși de la `1` pentru explorare)
- `max_conc`: plafonul global total de concurență
- `probe_step`: intervalul minim de extindere a ferestrei când datele sunt confirmate și sănătoase (implicit `1s`; dacă se setează la `0`, extinderea se face exclusiv în ritmul sosirii primelor octeți)
- `base_cool` / `max_cool`: durata de bază și plafonul pentru răcirea la limitare (implicit de la `1s` la `30s`)
- `pace_gap`: distanța minimă între trimiteri consecutive pe același slot (implicit `25ms`)

### Acquire și Lease

- `Acquire::Lease(lease)`: leasingul slotului obținut; `slot()` returnează indicele slotului, `on_first_byte(ttft)` actualizează linia de bază a latenței și deblochează extinderea start-ului rapid la primirea primelor date de răspuns, `settle(outcome)` finalizează cererea curentă și returnează un indiciu de cooldown
- `Acquire::Exhausted`: există sloturi active, dar toate sunt acoperite de `avoid`
- `Acquire::AllDead`: toate sloturile sunt dezactivate permanent (sau numărul de sloturi este `0`)

Dacă un `Lease` este eliminat înainte de apelarea `settle`, cota este returnată automat ca `Outcome::Abort`.

### Outcome

Feedback pentru finalizarea solicitării:

- `Outcome::Ok { tok }`: solicitare reușită, token-urile sunt acumulate
- `Outcome::Congest { severity, retry_after, tok }`: limitare, supraîncărcare sau instabilitate de rețea, declanșând retragerea ferestrei și răcirea
- `Outcome::Abort`: anulare locală sau eșec non-congestionist, se returnează doar slotul fără reduceri de fereastră
- `Outcome::Dead { code }`: autentificare sau cotă invalidate permanent (de ex. HTTP 401–403), slotul este izolat permanent

### Prio, Phase și SlotSet

- `Prio`: trei niveluri stricte de prioritate pentru coada de solicitări, în ordinea `Retry` (reîncercare), `Cont` (continuire multi-rund) și `New` (sarcină nouă)
- `Phase`: fazele de congestie ale slotului, incluzând `Idle`, `Fast` (pornire rapidă), `Probe`, `Cruise`, `Cool`, `Recover` și `Dead`
- `SlotSet`: hartă de biți compactă care înregistrează sloturile deja încercate pentru o solicitare, cu `<= 64` sloturi total inline, fără alocare pe heap

## Mecanism

- Start rapid dirijat de date: fiecare slot, după ce emite prima cerere din starea `Idle`, intră în faza `Fast`, pornind de la `1`, menținând simultan maximum `1` cerere în curs care nu a primit încă date valide; doar la primirea primelor date de răspuns și la o distanță de cel puțin `probe_step` (implicit `1` secundă, configurabil la `0`) de la ultima extindere, fereastra crește cu `1` și se lasă să treacă următorul concurent, până la prima congestie sau eroare
- Backoff ancorat în flux: orice eroare tranzitorie sau congestie ulterioară în faza `Fast` termină imediat startul rapid și declanșează backoff-ul; erorile concurente din aceeași generație scad fereastra o singură dată, limita inferioară fiind ancorată la numărul de cereri în curs care au deja primit primele date de răspuns, pentru a preveni reducerea în avalanșă a ferestrei
- Recuperare prin probă unică: după expirarea cooldown-ului, se intră în faza `Recover`, lăsând să treacă doar `1` cerere neconfirmată pentru a verifica recuperarea upstream; după primirea primelor date de răspuns, se trece în `Cruise` și se deblochează fereastra completă
- Cozi O(1) pe trei niveluri și un singur timer: utilizând slab de sloturi și un singur wake-up programat, eliminarea O(1) la anulare sau expirarea unui Future, fără scurgeri în fundal
