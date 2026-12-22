# auto_conc

Prilagodljivi raspoređivač konkurentnosti za istodobne pozive putem više sučelja i s više tokena, koji se izvodi na jednojezgrenom asinkronom izvođnom okruženju [hio](https://docs.rs/hio).

Stvarni pragovi ograničavanja brzine na uzvodnim servisima često se dinamički mijenjaju s vremenom i kvotama ključeva; fiksan broj istovremenih zahtjeva ili rasipa propusnost ili stalno aktivira ograničavanje.

`auto_conc` za svaki slot neovisno počinje od `1` i ispituje gornju granicu istovremenosti, glatko prilagođava prozor prema trendu latencije prvog bajta i rezultatima odgovora, te pri ograničavanju brzine ili trajnom neuspjehu prebacuje i izolira slotove.

## Korištenje

Linux zadanice uključuje `hio/uring`. Nakon što aplikacija istodobno uključi `hio/epoll`, ako jezgra ili kontejner onemogući `io_uring`, tijekom rada automatski će se prebaciti na `epoll`. Kada se koristi samo `epoll`, aplikacija mora isključiti zadanice značajke ove biblioteke i `hio` te uključiti `hio/epoll`.

```rust
//! Demo adaptivnog raspoređivanja za jedan slot: dobavljanje leasea, prijava vremena prvog bajta, obrada hlađenja zbog ograničavanja brzine i čitanje snimke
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

  // Zatraži prvi dostupni slot s prioritetom New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Prije primanja prvih validnih podataka odgovora odmah prijavite vrijeme do prvog bajta
    lease.on_first_byte(Duration::from_millis(120));
    // Simuliraj da je taj slot aktivirao ograničavanje brzine 429 i dobavi preporučeno trajanje hlađenja
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Pri ponovnom pokušaju preskoči slotove koji se hlade i odmah rasporedi na drugi zdravi slot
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

Pokretanje primjera:

```bash
cargo run -p auto_conc --example sim
```

## Sučelje

### Hub

Središnji adaptivni raspoređivač istovremenosti za više slotova.

- `Hub::new(slot_cnt, max_conc)`: stvara raspoređivač sa zadanim parametrima, navedenim brojem slotova i globalnom gornjom granicom istovremenosti
- `Hub::with_cfg(slot_cnt, cfg)`: stvara raspoređivač s prilagođenim `Cfg`
- `acquire(prio, avoid)`: prema prioritetu traži lease dostupnog slota, preskače slotove u `avoid` i vraća `Acquire`
- `snap()`: vraća globalnu sažetu snimku `HubSnap` (trenutna istovremenost, broj započetih streamova, trenutni prozor i `cap`, povijesni vrhunac, broj u redu čekanja, broj živih slotova, kumulativni broj tokena)
- `slot_snap(slot)`: vraća snimku `SlotSnap` za navedeni slot

### Cfg i DEFAULT_MAX

Konfiguracija parametara raspoređivača:

- `DEFAULT_MAX`: zadana globalna gornja granica istovremenosti `4096` (pojedinačni slot i dalje počinje ispitivanje od `1`)
- `max_conc`: ukupna globalna gornja granica istovremenosti
- `probe_step`: minimalni razmak za proširenje prozora kad su podaci potvrđeni i sustav zdrav (zadano `1s`; ako se postavi na `0`, proširenje prozora ide isključivo u ritmu dolaska prvog bajta)
- `base_cool` / `max_cool`: osnovno i najdulje trajanje hlađenja zbog ograničavanja brzine (zadano od `1s` do `30s`)
- `pace_gap`: najmanji razmak između uzastopnih slanja zahtjeva na istom slotu (zadano `25ms`)

### Acquire i Lease

- `Acquire::Lease(lease)`: dobiveni najam utora; `slot()` vraća indeks utora, `on_first_byte(ttft)` osvježava referencu latencije pri primanju prvih podataka odgovora i otključava brzo proširenje prozora, `settle(outcome)` zatvara ovaj zahtjev i vraća uputu za hlađenje
- `Acquire::Exhausted`: još ima živih slotova, ali ih sve pokriva `avoid`
- `Acquire::AllDead`: svi su slotovi trajno onemogućeni (ili je broj slotova `0`)

Ako se `Lease` odbaci prije poziva `settle`, automatski vraća kvotu prema `Outcome::Abort`.

### Outcome

Povratna informacija o obračunu zahtjeva:

- `Outcome::Ok { tok }`: zahtjev je uspješan i akumulira broj tokena
- `Outcome::Congest { severity, retry_after, tok }`: ograničavanje brzine, preopterećenje ili mrežno podrhtavanje; pokreće povlačenje prozora i hlađenje
- `Outcome::Abort`: lokalno otkazivanje ili neuspjeh koji nije zagušenje; samo vraća slot bez smanjivanja prozora
- `Outcome::Dead { code }`: trajni gubitak valjanosti autentifikacije ili kvote (npr. HTTP 401–403); trajno izolira taj slot

### Prio, Phase i SlotSet

- `Prio`: tri stroga prioritetna razreda reda zahtjeva, redom `Retry` (ponovni pokušaj), `Cont` (nastavak u više krugova) i `New` (novi zadatak)
- `Phase`: faza gužve u slotu, uključuje `Idle`, `Fast` (brzi start), `Probe`, `Cruise`, `Cool`, `Recover` i `Dead`
- `SlotSet`: kompaktna bitmapa koja bilježi slotove koje je pojedini zahtjev već pokušao; za `<= 64` slota sve je inline bez alokacije na hrpi

## Mehanizam

- Podatkovno vođeno brzo pokretanje: svaki utor nakon prvog zahtjeva iz `Idle` stanja prelazi u `Fast` fazu, krećući od `1`, pri čemu se istovremeno zadržava najviše `1` zahtjev u tranzitu koji još nije primio validne podatke; tek kad se primi prvi podatak odgovora i od zadnjeg proširenja prozora prođe barem `probe_step` (zadano `1` s, može se postaviti na `0`), dodaje se `1` i pušta se sljedeći paralelni zahtjev, sve dok se ne pojavi prva gužva ili greška
- Povlačenje sidreno na tok: bilo koja privremena greška u fazi `Fast` ili kasnija gužva odmah prekida brzo pokretanje i aktivira povlačenje; paralelne greške u istoj generaciji oduzimaju prozor samo jednom, donja granica sidrena je na broj zahtjeva u toku koji su već primili prvi podatak odgovora, čime se sprječava lavinsko sužavanje prozora
- Oporavak jednim sondom: nakon hlađenja prelazi se u `Recover` fazu, u kojoj se pusti samo `1` nepotvrđen zahtjev radi potvrde oporavka uslužne strane; nakon primanja prvog podatka odgovora prelazi se u `Cruise` i otključava se cijeli prozor
- Trorazinski O(1) red i jedan timer: koristi slab slotova i jedan timer za buđenje; kada se zadatak otkaže ili istekne i odbaci Future, uklanja se u O(1) vremenu, bez curenja u pozadini
