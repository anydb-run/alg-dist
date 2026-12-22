# auto_conc

Több interfészű, több tokenes párhuzamos hívásokra tervezett adaptív párhuzamos ütemező, amely a [hio](https://docs.rs/hio) egymagos aszinkron futtatókörnyezeten fut.

A felső szintű szolgáltatások valós sávszabályozási küszöbei idővel és kulcs-kvóták változásával dinamikusan alakulnak; a rögzített párhuzamossági szint akár elpazarolja a teljesítményt, akár ismétlődően kiváltja a sávszabályozást.

Az `auto_conc` minden szlotra külön-külön `1`-től kezdi el a párhuzamossági felsőhatár feltérképezését, az első bájtoszlat-késés trendjét és a válasz eredményeit alapul véve simán állítja az ablakot, és sávszabályozás vagy tartós érvénytelenség esetén átkapcsol és izolálja a szlotokat.

## Használat

Linux alapértelmezés szerint engedélyezi a `hio/uring` funkciót. Ha az alkalmazás egyidejűleg engedélyezi a `hio/epoll` funkciót is, és a kernel vagy a konténer letiltja az `io_uring` funkciót, az alkalmazás futás közben automatikusan visszalép az `epoll` használatára. Ha kizárólag az `epoll` használatos, az alkalmazásnak ki kell kapcsolnia a könyvtár és a `hio` alapértelmezett funkcióit, valamint engedélyeznie kell a `hio/epoll` funkciót.

```rust
//! Adaptív egy-szlotos ütemezési demonstráció: bérlés megszerzése, első bájtoszlat-késés bejelentése, sávszabályozási hűtés kezelése és pillanatkép kiolvasása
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

  // New prioritással az első elérhető szlot bérlésének kérése
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Az első érvényes válaszadat megérkezésekor azonnal jelezze az első bájt idejét
    lease.on_first_byte(Duration::from_millis(120));
    // A szlot 429 sávszabályozási eseményének szimulálása és a javasolt hűtési idő megkapása
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Újrapróbálkodáskor a már hűlt szlotok kihagyása, azonnal ütemezés egy másik, egészséges szlotra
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

Futtatási példa:

```bash
cargo run -p auto_conc --example sim
```

## Interfész

### Hub

Több szlotos adaptív párhuzamossági ütemezési központ.

- `Hub::new(slot_cnt, max_conc)`: predeterminált paraméterekkel, megadott szlot számmal és globális párhuzamossági felsőhatárral létrehozza az ütemezőt
- `Hub::with_cfg(slot_cnt, cfg)`: egyedi `Cfg` használatával létrehozza az ütemezőt
- `acquire(prio, avoid)`: prioritás szerinti elérhető szlot bérlésének kérése, az `avoid`-ban szereplő szlotok kihagyásával, `Acquire` visszatéréssel
- `snap()`: globális összesített pillanatképet ad vissza `HubSnap` (jelenlegi párhuzamosság, folyamatban lévő kéri száma, aktuális ablak és `cap`, historikus csúcs, sorban állók száma, élénk szlotok száma, összesített token száma)
- `slot_snap(slot)`: a megadott szlot `SlotSnap` pillanatképét adja vissza

### Cfg és DEFAULT_MAX

Ütemező paramétereinek konfigurálása:

- `DEFAULT_MAX`: a globális párhuzamossági felsőhatár alapértéke `4096` (egy szlot továbbra is `1`-től indul a feltárásban)
- `max_conc`: globális párhuzamossági összhatár
- `probe_step`: megerősített és működőképes adatok esetén a minimális ablaknövelési intervallum (alapérték: `1s`, `0` beállítása esetén kizárólag az első bájt érkezési ritmusára támaszkodva növeli az ablakot)
- `base_cool` / `max_cool`: sávszabályozási hűtés alap- és felső időtartama (alapértelmezés: `1s` és `30s` között)
- `pace_gap`: ugyanazon szloton egymást követő csomagok közötti minimális időköz (alapértelmezés: `25ms`)

### Acquire és Lease

- `Acquire::Lease(lease)`: a megszerzett slot-bérlet; a `slot()` visszatéríti a slot indexét, az `on_first_byte(ttft)` az első válaszadat megérkezésekor frissíti a késleltetési bázist és feloldja a gyorsindítási ablaknövelést, a `settle(outcome)` lezárja az adott kérést és hűtési figyelmeztetéssel tér vissza
- `Acquire::Exhausted`: élnek szlotok, de mind az `avoid` által lefedve
- `Acquire::AllDead`: minden szlot tartósan kivezetésre került (vagy a szlot száma `0`)

A `Lease` ha `settle` hívása nélkül eldobásra kerül, automatikusan `Outcome::Abort` szerint adja vissza a kvótát.

### Outcome

Kérés lezárásának visszajelzése:

- `Outcome::Ok { tok }`: sikeres kérés, tokenek összegyűjtése
- `Outcome::Congest { severity, retry_after, tok }`: sávszabályozás, túlterhelés vagy hálózati ingadozás, ablakvisszavonást és hűtést indít
- `Outcome::Abort`: helyi lemondás vagy nem zsúfolódási hiba, csak szlotot ad vissza, az ablak nem csökken
- `Outcome::Dead { code }`: hitelesítés vagy kvóta tartós érvénytelenség (pl. HTTP 401–403), a szlotot tartósan izolálja

### Prio, Phase és SlotSet

- `Prio`: kéri-sor háromszintű szigorú prioritása, sorrendben: `Retry` (újrapróbálkozás), `Cont` (több körös folytatás) és `New` (új feladat)
- `Phase`: a slot torlódási fázisa, amely tartalmazza a következőket: `Idle`, `Fast` (gyorsindítás), `Probe`, `Cruise`, `Cool`, `Recover` és `Dead`
- `SlotSet`: egyetlen kérés során már próbált szlotokat rögzítő kompakt bitminta, `<= 64` szlot esetén teljesen inline, heap-megosztás nélkül

## Mechanizmus

- Adatvezérelt gyorsindítás: minden slot az `Idle` állapotból indított első kérés után `Fast` fázisba lép, `1`-től indulva, és egyidejűleg legfeljebb `1` olyan függő kérést tart fenn, amely még nem kapott érvényes adatot; csak akkor emel `1`-et és engedélyezi a következő párhazamosságot, ha megérkezett az első válaszadat és az utolsó ablaknövelés óta legalább `probe_step` (alapérték: `1` másodperc, `0`-ra állítható) telt el, amíg az első torlódás vagy hiba be nem következik
- Folyamhorgonyos backoff: a `Fast` fázisban bekövetkező bármely átmeneti hiba vagy későbbi torlódás azonnal leállítja a gyorsindítást és backoff-ba lép; az azonos generáción belüli párhazamossági hiba csak egyszer csökkenti az ablakot, alsó határként a már első válaszadatot kapott folyamatban lévő kérések számához rögzítve, elkerülve a láncolat-szerű drasztikus ablakcsökkentést
- Egyszeres probe alapú helyreállítás: a hűtési idő befejezése után `Recover` fázisba lép, kizárólag `1` megerősítetlen kérést engedve át a felsőfelforduló helyreállásának ellenőrzésére; az első válaszadat megérkezése után `Cruise` fázisba tér vissza, és feloldja a teljes ablakot
- Háromszintű O(1) sor és egyetlen időzítő: szlot-slab és egyetlen időzített ébresztő használata, feladatmegszüntetés vagy időtúllépéskor Future eldobása O(1) eltávolítással, háttér-szivárgás nélkül
