# auto_conc

Adaptiivne paralleelne ajakava, mis on mõeldud mitme liidese ja mitme tokeni paralleelseks kõneteks ning töötab [hio](https://docs.rs/hio) ühetuumalise asünkroonse runtime keskkonnas.

Ülesvoolse teenuse tegelikud piiranguläved muutuvad sageli dünaamiliselt aja ja võtmekvoodidega – fikseeritud paralleelsusarv kas raiskab läbipääsu või kutsub korduvaid piiranguid.

`auto_conc` alustab iga paiku eraldi `1`-st paralleelsusülemkava otsimist, sujuvalt reguleerib akna suust vastavalt esimese bardi latentsuse trendile ja vastuse tulemustele ning vahetab ja eraldab paiku piirangu või pikaajalise kehtetuuse korral.

## Kasutamine

Linuxis on `hio/uring` vaikimisi lubatud. Kui rakendus lubab ka `hio/epoll` ja tuum või konteiner on `io_uring` keelanud, lülitakse käitusajal automaatselt `epoll`-ile. Ainult `epoll`-i kasutamisel peab rakendus keelama selle teegi ja `hio` vaikeomadused ning lubama `hio/epoll`.

```rust
//! Adaptiivne ühepaigse röötl demostreerimine: rentsu hankimine, esimese bardi aja teavitus, piirangu jahutuse käsitlus ja snapshoti lugemine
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

  // Taotleb esimese kättesaadava paiga rentsu prioriteediga New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Esita esimese efektiivse vastuseandme saabumisel kohe esimese baidi kestuse
    lease.on_first_byte(Duration::from_millis(120));
    // Simuleerib paigu 429 piirangu käivitamist ning saadab jahutuse soovituskulgu
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Uuesti proovimisel vaatab ära jahutatud paigad ja suunab kohe teise tervena oleva paiga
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

Näidis käivitamine:

```bash
cargo run -p auto_conc --example sim
```

## Liides

### Hub

Mitme paigaga adaptiivne paralleelröötl.

- `Hub::new(slot_cnt, max_conc)`: Loob röötl defaultparameetritega, määratud paigade arvuga ja globaalse paralleelsusülemkavaga
- `Hub::with_cfg(slot_cnt, cfg)`: Loob röötl kohandatud `Cfg`-ga
- `acquire(prio, avoid)`: Taotleb kättesaadava paiga rentsu prioriteedi järgi, vaatab ära `avoid`-is esinevad paigad, tagastab `Acquire`
- `snap()`: Tagastab globaalse kokkuvõttesnapshoti `HubSnap` (praegune paralleelsus, sissevoolude arv, käiv aken ja `cap`, ajalooline tipp, järjekorras olevate arv, elusate paigade arv, kogutud tokenide arv)
- `slot_snap(slot)`: Tagastab määratud paiga `SlotSnap` snapshoti

### Cfg ja DEFAULT_MAX

Röötl parameetrite seadistamine:

- `DEFAULT_MAX`: Default globaalne paralleelsusülemkava `4096` (üksikpaik otsib ikka alates `1`-st)
- `max_conc`: Globaalne paralleelsuse üldine ülemkava
- `probe_step`：väikimaksimaalne akna laienemise intervall, kui andmed on kinnitatud ja terved (vaikimisi `1s`; väärtuse `0` korral laieneb ainult esimese baidi saabumise tempol)
- `base_cool` / `max_cool`: Piirangu jahutamise baas- ja maksimaalne kestus (default `1s` kuni `30s`)
- `pace_gap`: Ühe paiga järjestikuse paketiside minimaalne vahemik (default `25ms`)

### Acquire ja Lease

- `Acquire::Lease(lease)`：omandatud sloti luba; `slot()` tagastab sloti indeksis, `on_first_byte(ttft)` uuendab latentsuse baasijoont esimese vastuseandme saabumisel ja lubab kiire käivituse akna laienemise, `settle(outcome)` lõpetab käesoleva taotluse ja tagastab jahutusvihje
- `Acquire::Exhausted`: Elusaid paiku on endiselt olemas, kuid kõik on `avoid`-is kattega
- `Acquire::AllDead`: Kõik paigad on pikaajaliselt peatatud (või paigade arv on `0`)

Kui `Lease` on heidetud enne `settle` kutset, tagastatakse kvoot automaatselt `Outcome::Abort` järgi.

### Outcome

Taotluse lõpparvestuse tagasiside:

- `Outcome::Ok { tok }`: Taotlus edukas, kogutud tokenide arv
- `Outcome::Congest { severity, retry_after, tok }`: Piirang, ülekuumenemine või võrgu pinged, käivitab akna tagasivõtu ja jahutamise
- `Outcome::Abort`: Kohalik tühistamine või mittetiheduse põhjustatud ebaõnnestumine, tagastab ainult paiga ilma akna kitsendamiseta
- `Outcome::Dead { code }`: Autentimise või kvoodi pikaajaline kehtetuus (nt HTTP 401–403), eraldab paika pikaajaliselt

### Prio, Phase ja SlotSet

- `Prio`: Taotluse järjekorra kolmeastmeline range prioriteet, järjestuses `Retry` (uuesti proovimine), `Cont` (jätkmine mitmel ringil) ja `New` (uus ülesanne)
- `Phase`: sloti congestiooni faas, hõlmab `Idle`, `Fast` (kiirkäivitus), `Probe`, `Cruise`, `Cool`, `Recover` ja `Dead`
- `SlotSet`: Tihedas bitikaart, mis jälgib ühe taotluse proovitud paiku; `<= 64` paika on täielikult sisendatud ilma laotuspaigutamiseta

## Mehhanism

- Andmepõhine kiire käivitamine: iga slot siseneb `Idle` esimese taotluse esitamisel `Fast` faasi, alustades väärtusest `1` ja hoides samal ajal maksimaalselt ühte teel olevat taotlust, millelt pole veel efektiivseid andmeid saadud; esimese vastuseandme saabumisel ja eelmise laienemisest vähemalt `probe_step` aja (vaikimisi `1` s, saab seada `0`-ks) möödumisel lisatakse `1` ja lastakse edasi järgmine parallelne ühendus, kuni esimese tihene või vea ilmumiseni
- Voolu ankrutuga taandumine: `Fast` faasis igasugune ajutine viga või hilisem tihene lõpetab kohe kiire käivituse ja käivitab taandumise; sama põlvkonna paralleelsed veateated vähendavad akna suurust ainult üks kord, alampiir on ankrutatud juba esimese vastuseandme saanud voolus olevate taotluste arvule, et vältida kaskaadilist akna lakkumist
- Ühekordse sondi taastumine: pärast jahutust siseneb `Recover` faasi, lastes edasi ainult ühe kinnitamata taotluse, et kontrollida ülesvoolu taastumist; esimese vastuseandme saabumisel jätkatakse `Cruise` faasi ja avatakse kogu aken
- Kolmeastmeline O(1) järjekord ja üks taimer: Kasutatakse paigade slabe ja üht taimeräidajat; ülesande tühistamisel või aegumine Future heitamisel eemaldatakse O(1)-ga, ilma taustaleketa
