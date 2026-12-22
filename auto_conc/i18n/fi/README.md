# auto_conc

Sopeutuva samanaikainen aikatauluttaja monirajapintaisille ja monen tokenin samanaikaisille kutsuille, joka ajetaan [hio](https://docs.rs/hio) -yksiydellisessä asynkronisessa ajonaikaympäristössä.

Ylävirtauspalvelun todellinen rajausraja vaihtelee usein dynaamisesti ajan ja avainkiototuksen mukaan. Kiinteä samanaikaisuusaste joko haaskaa läpäisykykyä joko laukaisee rajauksen toistuvasti.

`auto_conc` tutkii jokaisen slotin samanaikaisuusyrärajaa itsenäisesti alkaen `1:stä`, säätelee ikkunaa sujuvasti ensimmäisen merkin viiveen suunnan ja vastauksen tuloksen mukaan ja vaihtaa sekä eristää slotin rajauksen tai pysyvän kelpottomuuden sattuessa.

## Käyttö

Linux ottaa oletusarvoisesti käyttöön `hio/uring`. Kun sovellus ottaa samanaikaisesti käyttöön `hio/epoll`, se siirtyy ajoaikana automaattisesti takaisin `epoll`-menetelmään, jos ydin tai kontti poistaa `io_uring`-menetelmän käytöstä. Kun käytetään ainoastaan `epoll`-menetelmää, sovelluksen on poistettava tämän kirjaston ja `hio`-kirjaston oletusominaisuudet käytöstä sekä otettava `hio/epoll` käyttöön.

```rust
//! Sovelletun yhden slotin ajoittamisen demo: vuokrauksen hankinta, ensimmäisen tavun keston raportointi, rajauksen palautumisen käsittely ja tilannekuvan hankinta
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

  // Hae ensimmäinen käytettävä slotsi New-suurimpisyydellä
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Raportoi TTFB välittömästi, kun ensimmäinen validi vastausdata on saatu
    lease.on_first_byte(Duration::from_millis(120));
    // Simuloi 429-rajoituksen laukaiseminen tässä slotsissa ja hae palautumisaika
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ohita palautetut slotsit uudelleenyrityksessä, ajoita välittömästi toisiin terveisiin slotseihin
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

Suorita esimerkki:

```bash
cargo run -p auto_conc --example sim
```

## Liittymä

### Hub

Monisoltojen sovellettu samanaikaisuusohjauskeskus.

- `Hub::new(slot_cnt, max_conc)`: Luotu ohjaaja oletusparametreilla, määritetty slotsien lukumäärä ja globaali samanaikaisuusyösrajalla
- `Hub::with_cfg(slot_cnt, cfg)`: Luotu ohjaaja mukautetulla `Cfg`:llä
- `acquire(prio, avoid)`: Hae käytettävän slotin vuokraus suuruusjärjestyksessä, ohita `avoid`:n slotsit, palauta `Acquire`
- `snap()`: Palauta globaali koostetilannekuva `HubSnap` (nykyinen samanaikaisuus, aloitetut virrat, nykyinen ikkuna ja `cap`, historiallinen huippu, jonossa olevat, elävät slotsit, kumulatiiviset tokenit)
- `slot_snap(slot)`: Palauta määrätyn slotin `SlotSnap`-tilannekuva

### Cfg ja DEFAULT_MAX

Ohjaajan parametrien asennukset:

- `DEFAULT_MAX`: Oletus globaali samanaikaisuusyösraja `4096` (yksittäinen slotsi aloittaa silti tutkimisen `1:stä`)
- `max_conc`: Globaali samanaikaisuuden kokonaissuojaraja
- `probe_step`: vähimmäisväli ikkunan laajentamiselle, kun data on vahvistettu ja järjestelmä terve (oletusarvo `1s`; aseta `0`, jolloin laajennus perustuu puhtaasti ensimmäisen tavun saapumisrytmiin)
- `base_cool` / `max_cool`: Rajauksen palautumisen perus- ja maksimiaika (oletus `1 s`–`30 s`)
- `pace_gap`: Sämän slotin peräkkäisten pakettien minimiväli (oletus `25 ms`)

### Acquire ja Lease

- `Acquire::Lease(lease)`: hankittu slotin vuokra; `slot()` palauttaa slotin indexin, `on_first_byte(ttft)` päivittää viiveen perusviiven ja avaa pikakäynnistyksen ikkunanlaajennuksen, kun ensimmäinen vastausdata on saatu, ja `settle(outcome)` laskee tämän pyynnön ja palauttaa jäähdytysviestin
- `Acquire::Exhausted`: Elää vielä slotsit, mutta ne on kaikki peitetty `avoid`:lla
- `Acquire::AllDead`: Kaikki slotsit pysyvästi poissa käytöstä (tai slotsien lukumäärä on `0`)

`Lease` palauttaa kvotan automaattisesti `Outcome::Abort`:llä, jos se hylätään ennen `settle`:n kutsumista.

### Outcome

Pyynnön laskutuksen palaute:

- `Outcome::Ok { tok }`: Pyyntö onnistui ja tokenit kertyvät
- `Outcome::Congest { severity, retry_after, tok }`: Rajaus, ylikuormitus tai verkkoepävakaus, laukaisee ikkunan supistumisen ja palautumisen
- `Outcome::Abort`: Paikallinen peruutus tai epäyllävirtausvirhe, vain slotsi palautuu, ikkunaa ei supisteta
- `Outcome::Dead { code }`: Varmennus tai kvota pysyvästi kelpoton (esim. HTTP 401–403), slotsi eristetään pysyvästi

### Prio, Phase ja SlotSet

- `Prio`: Pyyntöjonon kolmivaiheinen tiukka suuruusjärjestys: `Retry` (uudelleenyritys), `Cont` (monipyöräinen jatko) ja `New` (uusi tehtävä)
- `Phase`: slotin ruuhkautumisvaihe, mukaan lukien `Idle`, `Fast` (nopea käynnistys), `Probe`, `Cruise`, `Cool`, `Recover` ja `Dead`
- `SlotSet`: Tiivis bittikartta, joka kirjaa yhden pyynnön kokeillut slotsit, `<= 64` slotsia täysin inline ilman muistialuevaraa

## Mekanismi

- Datapohjainen pikakäynnistys: jokainen slot siirtyy `Idle`-tilanteesta `Fast`-vaiheeseen, kun se on lähettänyt ensimmäisen pyyntönsä, aloittaen arvosta `1`; samanaikaisesti pidetään enintään `1` kuluva pyyntö, jolle ei ole vielä saatu validia dataa; kun ensimmäinen vastausdata on saatu ja aikaväli edellisestä laajennuksesta on vähintään `probe_step` (oletus `1` s; voidaan asettaa `0`), lisätään `1` ja vapautetaan seuraava samanaikaisuus, kunnes ensimmäinen ruuhka tai virhe ilmenee
- Virtaan ankkuroitu takautuminen: `Fast`-vaiheessa ilmenevä mikä tahansa ohimenevä virhe tai myöhempi ruuhka katkaisee pikakäynnistyksen ja aiheuttaa takautumisen välittömästi; saman sukupolven samanaikaiset virheet vähentävät ikkunaa vain kerran, ja alempi raja ankkuroituu lennossa olevien pyyntöjen määrään, jotka ovat jo saaneet ensimmäisen vastausdatan, välttääkseen kaskadimaisen ikkunanpuristuksen
- Yksittäisputoisen palautus: jäähdytyksen jälkeen siirrytään `Recover`-vaiheeseen, jossa vapautetaan vain `1` vahvistamaton pyyntö ylävirran palautumisen varmistamiseksi; kun ensimmäinen vastausdata on saatu, siirrytään `Cruise`-vaiheeseen ja aukaistaan koko ikkuna
- Kolmivaiheinen O(1)-jono ja yksittäinen ajastin: Slotsien levy ja yksittäinen ajastinherätyskäytännössä, tehtävän peruutuksen tai aikakatkaisun Future-kaatamiseksi O(1) irrotus, ei taustavuotoa
