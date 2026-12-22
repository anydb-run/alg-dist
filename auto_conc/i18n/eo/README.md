# auto_conc

Adapta samtempa planilo por konkurencaj alvokoj tra pluraj interfacoj kaj pluraj ĵetonoj, funkcianta sur la unukerna asinkrona rultempo [hio](https://docs.rs/hio).

La vera limiga sojlo de supraj servoj ofte dinamike ŝanĝiĝas laŭ tempo kaj ŝlosilaj kotoj; fiksa konkureca nombro aŭ malprofitas trafluon, aŭ ripete aktivigas limigon.

`auto_conc` por ĉiu fendo sendepende komencas sondi la konkuran supron de `1`, glate regas la fenestron laŭ la unu-bajtaj latenc-tendencoj kaj responcaj rezultoj, kaj ĉe limigo aŭ permanenta nevalidiĝo ŝanĝas kaj izolas fendojn.

## Uzado

Linux defaŭlte aktivigas `hio/uring`. Post kiam aplikaĵo samtempe aktivigas `hio/epoll`, se la kerno aŭ ujo malaktivigas `io_uring`, ĝi dum funkciado aŭtomate revenos al `epoll`. Kiam oni uzas nur `epoll`, la aplikaĵo devas malaktivigi la defaŭltajn funkciojn de ĉi tiu biblioteko kaj `hio`, kaj aktivigi `hio/epoll`.

```rust
//! Adaptiva solfenda disdon-demonstro: aki lejon, raporti unu-bajtan daŭron, trakti limkvaron kaj legi snapshot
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

  // Peti la unuan uzeblan fendon per New-prioritato
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Rapide raporti la unuan-bajtan latencan tempon kiam la unua valida responddatumo alvenas
    lease.on_first_byte(Duration::from_millis(120));
    // Simuli ke ĉi tiu fendo aktivigas 429-limadon kaj akiri proponatan kvar-duraĵon
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ĉe reprovo preteriri jam kvaritajn fendojn, tuj disdoni al alia sana fendo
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

Ruligi ekzemplon:

```bash
cargo run -p auto_conc --example sim
```

## Interfaco

### Hub

Multfenda adaptiva konkureca disdoncentro.

- `Hub::new(slot_cnt, max_conc)`: krei disdonilon per defaltaj parametroj, specifita fenda nombro kaj ĝenerala konkura supro
- `Hub::with_cfg(slot_cnt, cfg)`: krei disdonilon per propra `Cfg`
- `acquire(prio, avoid)`: peti uzeblan fenden lejon laŭ prioritato, preterirante fendojn en `avoid`, revenigi `Acquire`
- `snap()`: revenigi ĝeneralan kunkonfuran snapshoton `HubSnap` (nuna konkureco, enflua petnombro, nuna fenestro kaj `cap`, historia pinto, viciga nombro, vivanta fenda nombro, kumulita tokena nombro)
- `slot_snap(slot)`: revenigi `SlotSnap`-snapshoton por specifa fendo

### Cfg kaj DEFAULT_MAX

Disdonila parametrojara agordo:

- `DEFAULT_MAX`: defalta ĝenerala konkura supro `4096` (sola fendo ankoraŭ komencas sondi de `1`)
- `max_conc`: ĝenerala konkura ĝenerala supro
- `probe_step`: la minimuma intervalo por pligrandigi la fenestron kiam datumoj estas konfirmitaj kaj sano; (defaŭlte `1s`, se agordata kiel `0`, la fenestro pligrandigas nur laŭ la ritmo de la alveno de unuaj bajtoj)
- `base_cool` / `max_cool`: baza kaj suprema limkvara daŭro (defalte de `1s` ĝis `30s`)
- `pace_gap`: minima interspaco de sekvaj sendoj sur sama fendo (defalte `25ms`)

### Acquire kaj Lease

- `Acquire::Lease(lease)`: la akirita slot-uzo; `slot()` donas la subindekon de la slot, `on_first_byte(ttft)` ĝisdatigas la latencan bazlinion kaj malfermas la rapid-startan fenestron kiam la unua responddatumo alvenas, `settle(outcome)` finas ĉi peton kaj donas malvarmiĝo-avizon
- `Acquire::Exhausted`: ankoraŭ ekzistas vivantaj fendoj, sed ili ĉiuj estas kovritaj de `avoid`
- `Acquire::AllDead`: ĉiuj fendoj estas permanente malfunkciaj (aŭ la fenda nombro estas `0`)

Kiam `Lease` estas forĵetata antaŵ ol `settle` estas vokita, ĝi aŭtomate resanigas koton laŭ `Outcome::Abort`.

### Outcome

Pet-setla reago:

- `Outcome::Ok { tok }`: peto sukcesis kaj kumulis tojn
- `Outcome::Congest { severity, retry_after, tok }`: limigo, ŝarĝo aŭ retoŝakto, aktivigas fenestreteriron kaj kvaron
- `Outcome::Abort`: loka nuligo aŭ ne-ŝoka malsuko, nur resanigas fendon sen fenestretriĝo
- `Outcome::Dead { code }`: aŭtentiko aŭ koto permanente nevalidas (ekz. HTTP 401–403), permanente izolas la fendon

### Prio, Phase kaj SlotSet

- `Prio`: tri-nivela strikta prioritato por peto-vico, laŭorde `Retry` (reprovo), `Cont` (plur-ronda daŭro) kaj `New` (nova tasko)
- `Phase`：fazo de kongestiĝo de slotoj, inkluzive `Idle`, `Fast` (rapida starto), `Probe`, `Cruise`, `Cool`, `Recover` kaj `Dead`
- `SlotSet`: kompakta bita-mapo registranta jam provitajn fendojn por unuopa peto; `<= 64` fendoj plene enlajnitaj sen stoka alokigo

## Mekanismoj

- Datuma-movita rapida komenco: ĉiu sloto, post kiam ĝi elsendas la unuan peton de `Idle`, eniras la `Fast` fazon, komencante de `1`, samtempe tenante maksimume nur 1 nefinitan peton sen valida datumo; kiam la unua responddatumo alvenas kaj la tempo depost la antaŭa fenestra pligrandigo estas almenaŭ `probe_step` (defaŭlte `1` sekundo, agordebla al `0`), aldoni `1` kaj lasi la sekvantan konkurancon, ĝis la unua kongesto aŭ eraro aperas
- Al-flue ankrata rekuliro: en la `Fast` fazo, iu ajn momenta eraro aŭ sekvanta kongesto tuj ĉesigas la rapidan komencan kaj reiras; samgeneracia konkura eraro reduktas la fenestron nur unufoje, la malsupero estas ankrata al la nombro de al-flue petoj kiuj jam ricevis la unuan responddatumon, evitante enkaden glaciajn fenestrajn reduktigojn
- Unufoja sondila rekupero: post la fino de la malvarmiĝo, eniras la `Recover` fazon, nur lasante 1 nekonfirmitan peton por kontroli la supran rekupron, kiam la unua responddatumo alvenas, eniras la `Cruise` fazon por malfermi la tutan fenestron
- Tri-nivela O(1) vico kaj unuopa tajmer: uzante fendan slabon kaj unuopan tajm-vekigilon, taska nuligo aŭ tempoŝarĝa forĵeto de Futuro forigas en O(1), sen fona fuĝo
