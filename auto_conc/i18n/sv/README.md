# auto_conc

En adaptiv koncurrent schemaläggare för koncurrenta anrop med flera gränssnitt och token, som körs på [hio](https://docs.rs/hio) enkärnig asynkrona runtime.

Upströms-tjänsternas faktiska gränssättningströsklar varierar ofta dynamiskt med tiden och nyckelkvotering. En fast konkurrensnivå slösar antingen på genomsläppsförmågan eller upprepat utlöser gränssättning.

`auto_conc` utför oberoende detektering av konkurrenstilläget från `1` för varje slot, justerar fönstret smidigt utifrån första-bytes-fördröjningens trend och svarresultat samt byter och isolerar slotar vid gränssättning eller permanent inaktivering.

## Användning

Linux aktiverar `hio/uring` som standard. Om en applikation samtidigt aktiverar `hio/epoll` och kärnan eller containern inaktiverar `io_uring`, kommer den automatiskt att falla tillbaka till `epoll` vid körning. När endast `epoll` används måste applikationen inaktivera standardfunktionerna i detta bibliotek och `hio`, samt aktivera `hio/epoll`.

```rust
//! Demonstration av adaptiv ensam-slot-uppskattning: förvärv av lease, rapportering av första-bytes-fördröjning, hantering av gränssättningskylning och läsning av snapshot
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

  // Ansök om den första tillgängliga sloten med New-prioritet
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Rapportera TTFT i tid när första giltiga svarsdata mottas
    lease.on_first_byte(Duration::from_millis(120));
    // Simulera att denna slot utlöser 429-gränssättning och få en rekommenderad kylningstid
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Vid återförsök hoppa över kylade slotar och uppskatta omedelbart till en annan frisk slot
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

Kör exempel:

```bash
cargo run -p auto_conc --example sim
```

## Gränssnitt

### Hub

Adaptivt konkurrensuppskattningssammanförande för flera slotar.

- `Hub::new(slot_cnt, max_conc)`: Skapar en uppskattare med standardparametrar, angivet antal slotar och global konkurrenstillägg.
- `Hub::with_cfg(slot_cnt, cfg)`: Skapar en uppskattare med anpassad `Cfg`.
- `acquire(prio, avoid)`: Ansöker en tillgänglig slot-lease enligt prioritet, hoppar över slotar i `avoid` och returnerar `Acquire`.
- `snap()`: Returnerar en global sammanfattningssnapshot `HubSnap` (aktuell konkurrens, antal anslutna strömmar, aktuellt fönster och `cap`, historiskt maximum, antal i kö, antal levande slotar, ackumulerat antal token).
- `slot_snap(slot)`: Returnerar en `SlotSnap`-snapshot för angiven slot.

### Cfg och DEFAULT_MAX

Uppskattarens parametrering:

- `DEFAULT_MAX`: Standardglobal konkurrenstillägg `4096` (enskilda slotar startar fortfarande sin detektering från `1`).
- `max_conc`: Global total konkurrenstillägg.
- `probe_step`: Minsta utvidgningsintervall när data bekräftats och hälsotestet är grönt (standard `1s`; sätt till `0` för att utvida enbart i takt med första byte-mottagning)
- `base_cool` / `max_cool`: Bas- och maxvaraktighet för gränssättningskylning (standard `1s` till `30s`).
- `pace_gap`: Minsta intervall mellan påföljande paketinsändningar till samma slot (standard `25ms`).

### Acquire och Lease

- `Acquire::Lease(lease)`: Inhämtad slot-lease; `slot()` returnerar slot-indexet, `on_first_byte(ttft)` uppdaterar latensbaslinjen vid första svarsdata och låser upp snabbstartsutvidgning, `settle(outcome)` avstämmer begäran och returnerar avkylningstillstånd
- `Acquire::Exhausted`: Levande slotar finns kvar men alla är täckta av `avoid`.
- `Acquire::AllDead`: Alla slotar har permanent inaktiverats (eller antalet slotar är `0`).

`Lease` återger automatiskt kvoten enligt `Outcome::Abort` vid slängning innan `settle` anropas.

### Outcome

Anropsavslutande feedback:

- `Outcome::Ok { tok }`: Anropet lyckades och tokenräknaren ackumulerades.
- `Outcome::Congest { severity, retry_after, tok }`: Gränssättning, överbelastning eller nätverksflukt, utlöser fönsterreduktion och kylning.
- `Outcome::Abort`: Lokalt avbrott eller icke-ångestrelaterat misslyckande, returnerar sloten utan att minska fönstret.
- `Outcome::Dead { code }`: Autentisering eller kvot permanent ogiltig (t.ex. HTTP 401–403), permanent isolerar sloten.

### Prio, Phase och SlotSet

- `Prio`: Strikt trenivåsprioritet för anropskön, i ordning `Retry` (återförsök), `Cont` (fortsättning flera omgångar) och `New` (nytt upprakt).
- `Phase`:fackets överbelastningsfas, omfattar `Idle`, `Fast` (snabbstart), `Probe`, `Cruise`, `Cool`, `Recover` och `Dead`
- `SlotSet`: Kompakt bitmap som spårar vilka slotar som provats för ett enskilt anrop, `<= 64` slotar helt inline utan heap-allocering.

## Mekanism

- Datadriven snabbstart: Varje slot går från `Idle` till `Fast`-fas efter första begäran, startar från `1` och håller maximalt `1` icke-bekräftad pågående begäran i taget; enbart vid mottagning av första svarsdata och minst `probe_step` sedan senaste utvidgning (standard `1` s, kan sättas till `0`) ökas fönstret med `1` och nästa parallell släpps till, tills första tillträngning eller fel upptäcks
- Strömförankrad avbunding: I `Fast`-fas avbryts snabbstarten omedelbart vid tillfälligt fel eller påföljande tillträngning; parallella fel inom samma generation drar ned fönstret enbart en gång, med nedre gräns förankrad till antalet strömmande begäranden som redan mottagit första svarsdata, för att förhindera kaskadformad fönsterkrympling
- Enstaka provresterställer: Efter avkylning går systemet till `Recover`-fas och släpper enbart `1` obekräftad begäran för att verifiera att uppströmsservicen återhämtat sig; vid mottagning av första svarsdata växlas till `Cruise` och hela fönstret låses upp
- Trednivå O(1)-köer och en enda timer: Använder slot-slab och en enskild timer-väckare, O(1)-borttagning vid uppgiftsavbrott eller tidsgränsningssläpp av Future, ingen bakgrunds-ansläckning.
