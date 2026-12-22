# auto_conc

Interfaze anitzeko eta token anitzeko deitu-paraleloan orientatutako eskaria paralelo egokigarria, [hio](https://docs.rs/hio) nukleo bakarreko runtime asinhronoan abiatzen dena.

Upstream zerbitzuen benetako tasa-mugaren atalasea denborarekin eta gakoen kuotarekin aldatzen da sarritan; konkurrentzia-kopuru finkoak edo errendimendua alferrik galtzen du, edo tasa-muga behin eta berriz aktibatzen du.

`auto_conc`-ek slot bakoitzeko konkurrentzia-muga independenteki `1`-etik hasita zundatzen du, lehen bytearen atzerapenaren joeraren eta erantzunen arabera leihoa leunki doitzen du, eta tasa-muga edo behin betiko hutsegitea gertatzean slotak aldatzen eta isolatzen ditu.

## Erabilera

Linux-ek `hio/uring` aktibatzen du lehenbestean. Aplikazioak `hio/epoll` ere aktibatu ondoren, nukleoak edo kontainerrak `io_uring` desgaitzen badu, exekuzioan automatikoki `epoll`-era itzuliko da. `epoll` soilik erabiltzean, aplikazioak liburu honen eta `hio`-ren berezko ezaugarriak desgaitu eta `hio/epoll` aktibatu behar du.

```rust
//! Slot bakarreko planifikazio egokitzailearen demo: leasea eskuratu, lehen bytearen denbora jakinarazi, tasa-mugaren hoztea kudeatu eta snapshot-a irakurri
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

  // New lehentasunarekin erabilgarri dagoen lehen slot-a eskatu
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Lehen erantzun baliozkoa jasota denean, lehen byte-ra iristeko denbora berehalakoz iragartu
    lease.on_first_byte(Duration::from_millis(120));
    // Slot horrek 429 tasa-muga aktibatzen duela simulatu eta hozteko denbora gomendatua lortu
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} atzera egin du, cool={wait:?}");
  }

  // Berriz saiatzean hoztutako slotak saihestu eta berehala beste slot osasuntsu batera planifikatu
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("berriz saiatzeak arrakasta izan du {slot} slotan");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

Adibidea exekutatu:

```bash
cargo run -p auto_conc --example sim
```

## Interfazea

### Hub

Slot anitzeko konkurrentzia egokitzailearen planifikazio-zentroa.

- `Hub::new(slot_cnt, max_conc)`: parametro lehenetsiekin, adierazitako slot-kopuruarekin eta konkurrentzia-muga globalarekin planifikatzailea sortzen du.
- `Hub::with_cfg(slot_cnt, cfg)`: `Cfg` pertsonalizatuarekin planifikatzailea sortzen du.
- `acquire(prio, avoid)`: lehentasunaren arabera erabilgarri dagoen slot baten leasea eskatzen du, `avoid`-eko slotak saihestuz, eta `Acquire` itzultzen du.
- `snap()`: `HubSnap` laburpen-snapshot globala itzultzen du (uneko konkurrentzia, sartutako fluxu-kopurua, uneko leihoa eta `cap`, historikoaren gailurra, ilara-kopurua, bizirik dauden slot-kopurua, metatutako token-kopurua).
- `slot_snap(slot)`: adierazitako slotaren `SlotSnap` snapshot-a itzultzen du.

### Cfg eta DEFAULT_MAX

Planifikatzailearen parametroen konfigurazioa:

- `DEFAULT_MAX`: konkurrentzia-muga global lehenetsia `4096` (slot bakarrak oraindik `1`-etik hasten du zundaketa).
- `max_conc`: konkurrentzia-muga global osoa.
- `probe_step`: datuak egiaztatuta eta osasuntsuak daudenean, leihoa zabaltzeko gutxieneko tarte (lehenetsita `1s`, `0` jartzen bada lehen byte iristeko erritmoaren arabera besterik gabe zabaltzen da)
- `base_cool` / `max_cool`: tasa-mugaren hoztearen oinarrizko iraupena eta gehieneko iraupena (lehenetsia `1s`etik `30s`ra).
- `pace_gap`: slot berean ondoz ondoko paketeak bidaltzeko gutxieneko tartea (lehenetsia `25ms`).

### Acquire eta Lease

- `Acquire::Lease(lease)`: lortutako slotaren mailegua; `slot()` slotaren azpititzailea itzultzen du, `on_first_byte(ttft)` lehen erantzun-datuak jasota atzerapen-oinarria berritzen du eta abiadura-azkarreko leiho-zabalkuntza desblokeatzen du, `settle(outcome)` uneko eskakizuna itxiten du eta hozte-kontsua itzultzen du
- `Acquire::Exhausted`: oraindik bizirik dauden slotak daude, baina guztiak `avoid`-ek estali ditu.
- `Acquire::AllDead`: slot guztiak behin betiko desgaitu dira (edo slot-kopurua `0` da).

`Lease` `settle` deitu aurretik baztertzen bada, automatikoki itzultzen du kuota `Outcome::Abort` gisa.

### Outcome

Eskaeren kitapen-feedbacka:

- `Outcome::Ok { tok }`: eskaerak arrakasta izan du eta token-kopurua metatu du.
- `Outcome::Congest { severity, retry_after, tok }`: tasa-muga, gainkarga edo sare-kizkurdak; leihoaren atzerakada eta hoztea eragiten ditu.
- `Outcome::Abort`: tokiko ezeztapena edo kongestio ez den hutsegitea; slot-a soilik itzultzen du, leihoa murriztu gabe.
- `Outcome::Dead { code }`: autentifikazioa edo kuota behin betiko baliogabetu da (adibidez, HTTP 401–403), eta slot hori behin betiko isolatzen du.

### Prio, Phase eta SlotSet

- `Prio`: eskaeren ilararen hiru mailako lehentasun zorrotza, hurrenkera honetan: `Retry` (berriz saiatzea), `Cont` (hainbat txandako jarraipena) eta `New` (zeregin berria).
- `Phase`: zirrikituen kongestio-fasea da, eta honako hauek barne hartzen ditu: `Idle`, `Fast` (abio azkarra), `Probe`, `Cruise`, `Cool`, `Recover` eta `Dead`.
- `SlotSet`: eskaera bakarrean probatutako slotak erregistratzen dituen bitmap konpaktua; `<= 64` slot guztiz inline dago, heap esleipenik gabe.

## Mekanismoa

- Datuengandako abiadura-azkarreko abiaraztea: slot bakoitzak `Idle`-tik lehen eskakizuna bidaltzean `Fast` fasera sartzen da, `1`-etik hasten delarik, aldi berean gehienez `1` eskakizun bidean mantenduz datu baliozka oraindik jasotakoa ez denik; lehen erantzun-datuak jasota eta azken leiho-zabalkuntzaren denbora `probe_step` (lehenetsita `1` segundoa, `0` ere jar daiteke) baino txikiagoa ez denean `1` gehitzen da eta hurrengo paralelasuna askatzen da, lehen trukea edo akatsa gertatuz gero arte
- Zubi-barruan oinarritutako atzerapena: `Fast` fasean denbora-sakabanaketa edo ondorengo trukea gertatzen bada, abiadura-azkarra berehalakoz gelditzen da eta atzeratzen da; belaunaldi bereko paralelismo-akatsak leihoa behin baino ez du murrizten, muga beherakoa lehen erantzun-datuak jasotako zubi-barruko eskakizunen kopuruari oinarrituta, etengabeko hildako leiho-murrizketak saihesteko
- Probagailu bakarreko berreskuratzea: hoztea amaitzen denean `Recover` fasera sartzen da, goiko mailako berreskuratzea berresteko `1` eskakizun egiaztatugabe askatzen du soilik, lehen erantzun-datuak jasota ondoren `Cruise` fasera pasatzen da eta leiho osoa desblokeatzen du
- Hiru mailako O(1) ilara eta timer bakarra: sloten slab-a eta esnatze-timer bakarra erabiltzen ditu; zeregina ezeztatzean edo denbora-muga gainditzean Future-a baztertzean O(1) kentzen da, atzeko planoko ihesik gabe.
