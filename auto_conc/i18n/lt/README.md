# auto_conc

Adaptusis konkurencinis leiklis, skirtas daugelio sąsajų ir daugelio žetonų konkurenciniams iškvėlimams, veikiantis [hio](https://docs.rs/hio) vienerdžiuliame asinchroniniame vykdymo lauke.

Tikrieji viršutinės pakopos paslaugos srauto apribojimo slenkiai dažniausiai dinamiškai kinta priklausomai nuo laiko ir rakto kvotų, todėl fiksuotas lygiagretumas arba švaisto prūsą, arba pakartotinai sukelia srauto apribojimą.

`auto_conc` kiekvienam langui nepriklausomai pradeda lygiagretumo viršutinės ribos tyrimą nuo `1`, sklandiai keičia slankiojantį langą pagal laiko iki pirmojo požymio tendencijas ir atsakymo rezultatus, o esant srauto apribojimui ar nuolatiniam nufunkcionavimui – perjungia ir izoliuoja langus.

## Naudojimas

Linux pagal numatytuosius nustatymus įjungia `hio/uring`. Kai programa kartu įjungia `hio/epoll`, jei branduolys arba konteineris išjungia `io_uring`, paleidimo metu automatiškai pereinama prie `epoll`. Naudojant tik `epoll`, programa turi išjungti šios bibliotekos ir `hio` numatytąsias funkcijas bei įjungti `hio/epoll`.

```rust
//! Adaptyvaus vieno lango planavimo demonstracija: nuomos gavimas, laiko iki pirmojo požymio registravimas, srauto apribojimo atvėsimo tvarkymas ir snapshuto skaitymas
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cgf {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // Prašo pirmąjį laisvą langą su New prioritetu
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Laiką iki pirmojo byte'o pranešti laiku gavus pirmus galiojančius atsakymo duomenis
    lease.on_first_byte(Duration::from_millis(120));
    // Simuliuoja, kad šis langas suaktyvino 429 srauto apribojimą ir gauna rekomenduojamą atvėsimą laiką
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Pakartojant praleidžia jau atvėsus langą, iškart suplanuoja į kitą sveiką langą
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

Pavyzdžio paleidimas:

```bash
cargo run -p auto_conc --example sim
```

## Sąsaja

### Hub

Daugių langų adaptyvaus lygiagretumo planavimo centras.

- `Hub::new(slot_cnt, max_conc)`: sukuria planuotoją su numatytais parametrais, nurodytu langų skaičiumi ir bendru lygiagretumo viršutiniu limitu
- `Hub::with_cfg(slot_cnt, cfg)`: sukuria planuotoją su pritaikyta `Cfg`
- `acquire(prio, avoid)`: pagal prioritetą prašo laisvo lango nuomą, praleidžia `avoid` nurodytus langus ir grąžina `Acquire`
- `snap()`: grąžina bendrąją apibendrinančią snapshuto `HubSnap` (esamas lygiagretumas, įsijungusių srautų skaičius, esamas langas ir `cap`, istorinis pikas, eilėje laukiančių skaičius, gyvų langų skaičius, kumuliatyvus ženklų skaičius)
- `slot_snap(slot)`: grąžina nurodyto lango `SlotSnap` snapshutą

### Cfg ir DEFAULT_MAX

Planuotojo parametrų konfigūracija:

- `DEFAULT_MAX`: numatytoji bendra lygiagretumo viršutinė riba `4096` (vienas langas vis tiek pradeda tyrinėti nuo `1`)
- `max_conc`: bendras lygiagretumo viršutinis limitas
- `probe_step`: minimalus langų plėtimo intervalas, kai duomenys patvirtinti ir būsena sveika (numatyta `1s`; nustatant `0`, plėtimą regimasi tik pagal pirmo byte'o gavimo tempą)
- `base_cool` / `max_cool`: srauto apribojimo atvėsimo bazinė ir viršutinė laiko trukmė (numatyta nuo `1s` iki `30s`)
- `pace_gap`: to paties lango ištuštintų paketų minimalus atstumas (numatyta `25ms`)

### Acquire ir Lease

- `Acquire::Lease(lease)`: gauta lizdo nuoma; `slot()` grąžina lizdo indeksą, `on_first_byte(ttft)` gavus pirmuosius atsakymo duomenis atnaujina delsos bazę ir atrakina greitąjį starto plėtimą, `settle(outcome)` suformuoja šio prašymo išvadą ir grąžina aušinimo priminimą
- `Acquire::Exhausted`: dar yra gyvų langų, bet visi uždengti `avoid`
- `Acquire::AllDead`: visi langai nuolatine tvarka nustojo veikti (arba langų skaičius `0`)

Jei `Lease` paliekama nesukūrus `settle`, automatiškai pagal `Outcome::Abort` grąžinamas kvotos paskyrimas.

### Outcome

Užklausos apskaitos grįžtamoji informacija:

- `Outcome::Ok { tok }`: užklausa sėkminga, ženklų skaičius kaupiamas
- `Outcome::Congest { severity, retry_after, tok }`: srauto apribojimas, perkrovimas ar tinklo svyravimas, sukelia lango atgalinį žygį ir atvėsimą
- `Outcome::Abort`: vietinis atšaukimas ar nesrauto nepavykimas, tik grąžinamas langas, langas nesukeliama
- `Outcome::Dead { code }`: tapatybės patvirtinimas arba kvota nuolatine tvarka nustoja galioti (pvz., HTTP 401–403), šis langas nuolatinai izoliuojamas

### Prio, Phase ir SlotSet

- `Prio`: užklausų eilės trimis lygiais griežtas prioritetumas, iš eilės: `Retry` (pakartojimas), `Cont` (tęsiamas daugiapakopis) ir `New` (nauja užduotis)
- `Phase`:lizdų perkrovos fazė, apimanti `Idle`, `Fast` (greitasis paleidimas), `Probe`, `Cruise`, `Cool`, `Recover` ir `Dead`
- `SlotSet`: kompaktinis bitų žemėlapis, registruojantis vienai užklausai bandytus langus, `<= 64` langai visiškai inline be kaupyklos paskyrimo

## Mechanizmas

- Duomenimis varomas greitasis startas: kiekvienas lizas, išėjęs iš `Idle` ir atsiųsęs pirmąjį prašymą, pereina į `Fast` fazę, pradedant nuo `1`, tuo pačiu metu išlaikoma ne daugiau kaip `1` dar negavęs galiojančių duomenų prašymas kelioje; gavus pirmuosius atsakymo duomenis ir praėjus ne mažiau `probe_step` (numatyta `1` s, galima nustatyti `0`) nuo paskutinio plėtimo, didinama per `1` ir paleidžiamas sekančiojis lygiagretus prašymas, kol pirmą kartą pasitaiko sankaupos ar klaidos
- Sraute antruotas atitolimas: `Fast` fazėje bet kokia trumpalaikė klaida ar vėlesnė sankaupa nedelsiant sustabdo greitąjį startą ir sukelia atitolimą; to paties kartaus lygiagretumo klaidos langą sumažina tik vieną kartą, apatinė riba fiksuojama prie jau gavusių pirmuosius atsakymo duomenis srauto prašymų skaičiaus, kad išvengto grandininio lavinų suspaudimo
- Vienkartinis žvalgybos atkūrimas: po aušinimo pabaigos pereinama į `Recover` fazę, paleidžiamas tik `1` nepatvirtintas prašymas, norint patikrinti, ar aukštesnis sluoksnis atkūrus; gavus pirmuosius atsakymo duomenis perkeliama į `Cruise` ir atrenkamas visas langas
- Trimis lygiais O(1) eilutė ir vienas laiko matuoklis: naudojamas langų slabas ir vienas laiko žadėtuvas, užduoties atšaukimas ar laiko išnaudojimas metant Future išimamas O(1), be fono atskleimimo
