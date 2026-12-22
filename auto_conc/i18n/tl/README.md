# auto_conc

Adaptive na concurrent scheduler na para sa maraming interfeys at maraming token na concurrent na pagtawag, nag-aanun sa single-core na asynchronous runtime ng [hio](https://docs.rs/hio).

Ang aktwal na rate-limit threshold ng mga upstream service ay madalas na dinamiko na nagbabago ayon sa oras at key quota; ang fixed na bilang ng concurrency ay nagwawastong throughput o paulit-ulit na humihintulot ng rate limit.

Ang `auto_conc` ay indibidwal na suriin ang concurrency ceiling ng bawat slot mula sa `1`, nag-a-adjust ng window nang patas base sa first-byte latency trend at resulta ng response, at nag-i-switch at nag-i-isolate ng slot kapag may rate limit o permanenteng invalidation.

## Paggamit

Default na naka-enable ang `hio/uring` sa Linux. Kapag sabay na naka-enable ang `hio/epoll` sa application, kung i-disable ng kernel o container ang `io_uring`, awtomatikong babalik ito sa `epoll` sa runtime. Kapag `epoll` lang ang ginagamit, kailangang i-disable ng application ang mga default na feature ng library na ito at ng `hio`, at i-enable ang `hio/epoll`.

```rust
//! Adaptive single-slot scheduling demo: kumuha ng lease, ulat ng first-byte latency, pagproseso ng rate-limit cooling at pagbasa ng snapshot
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

  // Kumuha ng unang available na slot gamit ang New priority
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Ipag-uulat agad ang time-to-first-byte (TTFT) kapag natanggap ang unang validong datos ng tugon
    lease.on_first_byte(Duration::from_millis(120));
    // I-simulate na ang slot na ito ay nag-trigger ng 429 rate limit at kumuha ng recommended cooling duration
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Pag-retry, laktawan ang mga slot na nasa cooling, at agad na i-schedule sa ibang healthy na slot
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

Sample run:

```bash
cargo run -p auto_conc --example sim
```

## Interface

### Hub

Adaptive concurrency scheduling center para sa maraming slots.

- `Hub::new(slot_cnt, max_conc)`: Lumikha ng scheduler gamit ang default parameters, tiyak na bilang ng slots at global concurrency ceiling
- `Hub::with_cfg(slot_cnt, cfg)`: Gumamit ng custom `Cfg` upang lumikha ng scheduler
- `acquire(prio, avoid)`: Kumuha ng available slot lease ayon sa priority, laktawan ang mga slot sa `avoid`, babalikan ang `Acquire`
- `snap()`: Babalikan ang global summary snapshot `HubSnap` (kasalukuyang concurrency, bilang ng in-stream requests, kasalukuyang window at `cap`, historical peak, bilang ng queue, bilang ng nabubuhay na slots, accumulated token count)
- `slot_snap(slot)`: Babalikan ang `SlotSnap` snapshot ng tinukoy na slot

### Cfg at DEFAULT_MAX

Scheduler parameter configuration:

- `DEFAULT_MAX`: Default na global concurrency ceiling `4096` (isang slot ay nagsisimula pa rin mula sa `1` sa pag-suri)
- `max_conc`: Kabuuang global concurrency ceiling
- `probe_step`：pinakamaliit na interbyo ng pagpapalawak ng bintana kapag nakumpirma at healthy ang datos（default `1s`; kung itinakda sa `0`, ayon lamang sa ritmo ng pagdating ng unang byte ang pagpapalawak）
- `base_cool` / `max_cool`: Base at upper limit ng rate-limit cooling duration (default `1s` hanggang `30s`)
- `pace_gap`: Minimum interval sa pagpapadala ng consecutive requests sa parehong slot (default `25ms`)

### Acquire at Lease

- `Acquire::Lease(lease)`：kukuhanang lease ng slot；`slot()` binubalik ang index ng slot, `on_first_byte(ttft)` ay nagre-refresh ng latency baseline at nagbabuksan ng fast-start window expansion kapag natanggap ang unang datos ng tugon, `settle(outcome)` ay nagse-settle ng kasalukuyang request at nagbabalik ng cooldown notice
- `Acquire::Exhausted`: May pa rin nabubuhay na slots, ngunit lahat ay nakaklaw ng `avoid`
- `Acquire::AllDead`: Lahat ng slots ay permanenteng pinatigil (o slot count ay `0`)

Ang `Lease` kapag inahon bago tumawag sa `settle` ay awtomatikong ibinalik ang quota bilang `Outcome::Abort`.

### Outcome

Request settlement feedback:

- `Outcome::Ok { tok }`: Matagumpay ang request at na-accumulate ang token count
- `Outcome::Congest { severity, retry_after, tok }`: Rate limit, overload o network jitter, nag-trigger ng window rollback at cooling
- `Outcome::Abort`: Local cancellation o non-congestion failure, ibinalik lang ang slot hindi nag-a-reduce ng window
- `Outcome::Dead { code }`: Permanenteng invalidation ng authentication o quota (hal. HTTP 401–403), permanenteng i-isolate ang slot na ito

### Prio, Phase at SlotSet

- `Prio`: Tatlong antas ng strict priority sa request queue, ayon sa ayos ay `Retry` (pag-retry), `Cont` (pagpatuloy ng multiple rounds) at `New` (bagong task)
- `Phase`: yugto ng kongestyon ng slot, kabilang ang `Idle`, `Fast` (mabilis na pagsisimula), `Probe`, `Cruise`, `Cool`, `Recover` at `Dead`
- `SlotSet`: Compact bitmap na nagre-record ng mga tinikim na slots ng isang request, `<= 64` slots ay fully inline walang heap allocation

## Mekanismo

- Data-driven fast start：bawat slot pumasok sa `Fast` phase pagkatapos ng unang request mula sa `Idle`, nagsisimula sa `1`, at pinakamarami `1` lang ang in-flight request na wala pang validong datos；kung natanggap ang unang datos ng tugon at lumampas na ang `probe_step`（default `1` segundo, maaaring itakda sa `0`）mula sa huling pagpapalawak ng bintana, dadagdagin ang `1` at papayagan ang susunod na concurrency, hangga't hindi pa lumabas ang unang congestion o error
- In-flight anchored backoff：kahit anong transient error o congestion sa `Fast` phase, agad na titapos ang fast start at babackoff；ang concurrent error sa parehong generation ay isang beses lang ang pagbawas ng bintana, ang lower bound ay nakasaluhin sa bilang ng in-flight request na natanggap na ang unang datos ng tugon, upang maiwasan ang nakalat na avalanche ng pagbawas ng bintana
- Single-shot probe recovery：pagkatapos ng cooldown, pumasok sa `Recover` phase, papayagan lamang `1` na hindi pa nakumpirmang request upang mapatunayan ang pagbabalik ng upstream; pagkatapos natanggap ang unang datos ng tugon, pumalit sa `Cruise` upang buksan ang lahat ng bintana
- Three-level O(1) queues at single timer: Gumagamit ng slot slab at single timer wake-up, O(1) removal kapag in-cancel o timeout ang task at inahon ang Future, walang background leak
