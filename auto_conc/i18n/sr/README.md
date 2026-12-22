# auto_conc

Adaptivni konkurentni planer za konkurentne pozive višestrukih interfejsa i tokena, koji radi na jednojezgrenom asinhronom runtime-u [hio](https://docs.rs/hio).

Stvarni pragovi rate limitinga uzvodnih servisa često se menjaju tokom vremena i sa kvotama ključeva, pa fiksni broj paralelnih poziva ili troši propusnost ili iznova pokreće ograničavanje.

`auto_conc` za svaki slot nezavisno počinje od `1` i sondira gornju granicu konkurentnosti, glatko podešava prozor prema trendu latencije prvog bajta i rezultatima odgovora, a pri rate limitingu ili trajnoj invalidnosti prebacuje i izoluje slot.

## Korišćenje

Linux podrazumevano omogućava `hio/uring`. Kada aplikacija istovremeno omogući `hio/epoll`, ako kernel ili kontejner onemogući `io_uring`, tokom rada će se automatski prebaciti na `epoll`. Kada se koristi samo `epoll`, aplikacija mora da isključi podrazumevana svojstva ove biblioteke i `hio`, a zatim da omogući `hio/epoll`.

```rust
//! Demo adaptivnog raspoređivanja za jedan slot: dobijanje lease-a, prijava vremena do prvog bajta, obrada hlađenja usled rate limitinga i čitanje snapshot-a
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

  // Zatraži prvi dostupni slot sa prioritetom New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Blagovremeno prijavljivanje vremena do prvog bajta čim se primi prvi validni podaci odgovora
    lease.on_first_byte(Duration::from_millis(120));
    // Simuliraj da je taj slot izazvao 429 rate limiting i preuzmi preporučeno vreme hlađenja
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} se povukao, cool={wait:?}");
  }

  // Pri ponovnom pokušaju preskoči slot koji se hladi i odmah rasporedi na drugi zdravi slot
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("ponovni pokušaj je uspeo na slotu {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

Pokretanje primera:

```bash
cargo run -p auto_conc --example sim
```

## Interfejs

### Hub

Adaptivni centar za raspoređivanje konkurentnosti sa više slotova.

- `Hub::new(slot_cnt, max_conc)`: kreira raspoređivač sa podrazumevanim parametrima, zadatim brojem slotova i globalnim gornjim ograničenjem konkurentnosti
- `Hub::with_cfg(slot_cnt, cfg)`: kreira raspoređivač koristeći prilagođeni `Cfg`
- `acquire(prio, avoid)`: po prioritetu traži lease dostupnog slota, preskače slotove u `avoid` i vraća `Acquire`
- `snap()`: vraća globalni zbirni snapshot `HubSnap` (trenutna konkurentnost, broj ušlih u tok, trenutni prozor i `cap`, istorijski maksimum, broj u redu čekanja, broj živih slotova, ukupan broj tokena)
- `slot_snap(slot)`: vraća snapshot `SlotSnap` za zadati slot

### Cfg i DEFAULT_MAX

Konfiguracija parametara raspoređivača:

- `DEFAULT_MAX`: podrazumevano globalno gornje ograničenje konkurentnosti `4096` (pojedinačni slot i dalje počinje sondiranje od `1`)
- `max_conc`: ukupno globalno gornje ograničenje konkurentnosti
- `probe_step`: minimalni interval proširenja prozora kada su podaci potvrđeni i sistem je zdrav (podrazumevano `1s`; ako se postavi na `0`, proširenje se vrši isključivo u ritmu dolaska prvih bajtova)
- `base_cool` / `max_cool`: osnovno i gornje trajanje hlađenja usled rate limitinga (podrazumevano `1s` do `30s`)
- `pace_gap`: minimalni razmak između uzastopnih slanja na isti slot (podrazumevano `25ms`)

### Acquire i Lease

- `Acquire::Lease(lease)`: stečena dozvola za slot; `slot()` vraća indeks slota, `on_first_byte(ttft)` osvežava baznu liniju latencije i otključava brzo-start proširenje prozora pri prijemu prvih podataka odgovora, `settle(outcome)` završava obradu ovog zahteva i vraća indiciju hlađenja
- `Acquire::Exhausted`: još postoje živi slotovi, ali su svi pokriveni skupom `avoid`
- `Acquire::AllDead`: svi slotovi su trajno isključeni (ili je broj slotova `0`)

Kada se `Lease` odbaci pre poziva `settle`, automatski vraća kvotu kao `Outcome::Abort`.

### Outcome

Povratne informacije o obračunu zahteva:

- `Outcome::Ok { tok }`: zahtev je uspeo i akumulira broj tokena
- `Outcome::Congest { severity, retry_after, tok }`: rate limiting, preopterećenje ili mrežno podrhtavanje pokreće povlačenje prozora i hlađenje
- `Outcome::Abort`: lokalno otkazivanje ili ne-kongestivni neuspeh, samo vraća slot bez smanjenja prozora
- `Outcome::Dead { code }`: trajna invalidnost autentifikacije ili kvote (npr. HTTP 401–403), trajno izoluje taj slot

### Prio, Phase i SlotSet

- `Prio`: tri stroga nivoa prioriteta reda zahteva, redom `Retry` (ponovni pokušaj), `Cont` (nastavak u više rundi) i `New` (novi zadatak)
- `Phase`: faza zagušenja slota, uključujući `Idle`, `Fast` (brzo pokretanje), `Probe`, `Cruise`, `Cool`, `Recover` i `Dead`
- `SlotSet`: kompaktna bitmapa slotova koje je jedan zahtev već pokušao, `<= 64` slota su potpuno inline bez alokacije na heap-u

## Mehanizam

- Podatkovno vođen brzi start: svaki slot prelazi u fazu `Fast` nakon što `Idle` pošalje prvi zahtev, krećući od `1`, pri čemu se istovremeno drži najviše `1` zahtev u toku koji još nije dobio validne podatke; dodaje se `1` i pušta sledeći konkurentni zahtev tek kad se primi prvi odgovorni podaci i kad je interval od prethodnog proširenja prozora bar `probe_step` (podrazumevano `1` s, može se postaviti na `0`), sve do prvog gušenja ili greške
- Povlačenje sa sidrenjem u toku: bilo koja tranzijentna greška u fazi `Fast` ili kasnije nastalo gušenje odmah prekidaju brzi start i pokreću povlačenje; konkurentne greške u istoj generaciji smanjuju prozor samo jednom, a donja granica je sidrena na broj zahteva u toku koji su primili prve odgovorne podatke, čime se izbegava kaskadno lavinsko skupljanje prozora
- Oporavak sa jednim probom: nakon završetka hlađenja prelazi se u fazu `Recover`, pušta se samo `1` nepotvrđen zahtev radi verifikacije oporavka gornjeg toka; po prijemu prvih odgovornih podataka prelazi se u `Cruise` i otključavaju se svi prozori
- Tronivojski O(1) red i jedan tajmer: koristi slot slab i jedan tajmerski budilnik; kada se zadatak otkaže ili se Future odbaci zbog isteka vremena, uklanjanje je O(1), bez pozadinskog curenja
