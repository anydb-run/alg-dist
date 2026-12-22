# auto_conc

Ein adaptiver Scheduler für nebenläufige Aufrufe über mehrere Schnittstellen und Token, der auf der Single-Core-Async-Laufzeitumgebung [hio](https://docs.rs/hio) ausgeführt wird.

Die tatsächlichen Rate-Limit-Schwellenwerte vorgelagerter Dienste ändern sich oft dynamisch mit der Zeit und den Schlüssel-Kontingenten; eine feste Nebenläufigkeitszahl verschwendet entweder Durchsatz oder löst wiederholt Rate-Limits aus.

`auto_conc` sondiert für jeden Slot unabhängig beginnend bei `1` die obere Nebenläufigkeitsgrenze, passt das Fenster anhand des Trends der Erstbyte-Latenz und der Antwortresultate sanft an und wechselt bzw. isoliert Slots bei Rate-Limits oder dauerhaftem Ausfall.

## Verwendung

Linux aktiviert `hio/uring` standardmäßig. Falls die Anwendung zusätzlich `hio/epoll` aktiviert und der Kernel oder Container `io_uring` deaktiviert, fällt die Laufzeit automatisch auf `epoll` zurück. Bei ausschließlicher Verwendung von `epoll` muss die Anwendung die Standard-Features dieser Bibliothek und von `hio` deaktivieren sowie `hio/epoll` aktivieren.

```rust
//! Demonstration der adaptiven Einzelslot-Planung: Lease erhalten, Erstbyte-Dauer melden, Rate-Limit-Kühlung behandeln und Snapshot lesen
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

  // Ersten verfügbaren Slot mit New-Priorität anfordern
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Beim Eintreffen der ersten gültigen Antwortdaten die TTFB sofort melden
    lease.on_first_byte(Duration::from_millis(120));
    // Simulieren, dass dieser Slot eine 429-Rate-Limitierung auslöst, und empfohlene Kühldauer ermitteln
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Beim Wiederholen gekühlte Slots überspringen und sofort auf einen anderen gesunden Slot planen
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

Beispiel ausführen:

```bash
cargo run -p auto_conc --example sim
```

## Schnittstelle

### Hub

Zentrale für adaptive Nebenläufigkeitsplanung mit mehreren Slots.

- `Hub::new(slot_cnt, max_conc)`: Erstellt einen Scheduler mit Standardparametern, angegebener Slot-Anzahl und globaler Nebenläufigkeitsobergrenze
- `Hub::with_cfg(slot_cnt, cfg)`: Erstellt einen Scheduler mit benutzerdefinierter `Cfg`
- `acquire(prio, avoid)`: Fordert gemäß Priorität eine Lease für einen verfügbaren Slot an, überspringt Slots in `avoid` und gibt `Acquire` zurück
- `snap()`: Gibt einen globalen aggregierten Snapshot `HubSnap` zurück (aktuelle Nebenläufigkeit, Anzahl der in den Stream eingetretenen Anfragen, aktuelles Fenster und `cap`, historischer Spitzenwert, Warteschlangenlänge, Anzahl lebender Slots, kumulierte Token-Anzahl)
- `slot_snap(slot)`: Gibt einen `SlotSnap`-Snapshot für den angegebenen Slot zurück

### Cfg und DEFAULT_MAX

Scheduler-Parameterkonfiguration:

- `DEFAULT_MAX`: Standardmäßige globale Nebenläufigkeitsobergrenze `4096` (einzelne Slots beginnen weiterhin bei `1` mit der Sondierung)
- `max_conc`: Globale Gesamtobergrenze für Nebenläufigkeit
- `probe_step`: Minimal-Intervall für die Fenstererweiterung bei bestätigter Datenlieferung und gesundem Zustand (Standard `1s`; auf `0` gesetzt, wird ausschließlich nach TTFB-Takt erweitert)
- `base_cool` / `max_cool`: Basis- und Obergrenzendauer der Rate-Limit-Kühlung (Standard `1s` bis `30s`)
- `pace_gap`: Minimaler Abstand zwischen aufeinanderfolgenden Anfragen desselben Slots (Standard `25ms`)

### Acquire und Lease

- `Acquire::Lease(lease)`: Erhaltenes Slot-Lease; `slot()` liefert die Slot-Position, `on_first_byte(ttft)` aktualisiert beim Empfang der ersten Antwortdaten die Latenzbasis und entsperrt die Fast-Start-Erweiterung, `settle(outcome)` schließt den Request ab und liefert einen Kühlzeit-Hinweis zurück
- `Acquire::Exhausted`: Es gibt noch lebende Slots, aber alle sind bereits durch `avoid` abgedeckt
- `Acquire::AllDead`: Alle Slots sind dauerhaft deaktiviert (oder die Slot-Anzahl ist `0`)

`Lease` gibt das Kontingent automatisch gemäß `Outcome::Abort` zurück, wenn sie vor dem Aufruf von `settle` verworfen wird.

### Outcome

Rückmeldung zur Anfragenabrechnung:

- `Outcome::Ok { tok }`: Erfolgreiche Anfrage und kumulierte Token-Anzahl
- `Outcome::Congest { severity, retry_after, tok }`: Rate-Limitierung, Überlast oder Netzwerkflattern; löst Fensterrücknahme und Kühlung aus
- `Outcome::Abort`: Lokale Stornierung oder nicht kongestionsbedingter Fehler; gibt nur den Slot zurück, ohne das Fenster zu verkleinern
- `Outcome::Dead { code }`: Dauerhafter Authentifizierungs- oder Kontingentfehler (z. B. HTTP 401–403); isoliert diesen Slot dauerhaft

### Prio, Phase und SlotSet

- `Prio`: Dreistufige strikte Priorität der Anforderungswarteschlange, in der Reihenfolge `Retry` (Wiederholung), `Cont` (mehrere Fortsetzungsrunden) und `New` (neue Aufgabe)
- `Phase`: Überlastungsphase des Slots, einschließlich `Idle`, `Fast` (Schnellstart), `Probe`, `Cruise`, `Cool`, `Recover` und `Dead`
- `SlotSet`: Kompakte Bitmap, die die für eine einzelne Anfrage bereits versuchten Slots aufzeichnet; bei `<= 64` Slots vollständig inline ohne Heap-Allokation

## Mechanismus

- datengetriebener Fast Start: Jeder Slot wechselt nach dem ersten Request aus `Idle` in die `Fast`-Phase, startet bei `1` und hält gleichzeitig maximal `1` in-flight-Request ohne gültige Daten; erst wenn die ersten Antwortdaten eingetroffen sind und mindestens `probe_step` (Standard `1` s, auf `0` setzbar) seit der letzten Erweiterung vergangen ist, wird um `1` erhöht und der nächste parallele Request freigegeben, bis der erste Engpass oder Fehler auftritt
- stream-verankerter Backoff: Jeder transitorische Fehler in der `Fast`-Phase oder ein späterer Engpass beendet den Fast Start sofort und löst den Backoff aus; parallele Fehler derselben Generation werden nur einmal vom Fenster abgezogen, die Untergrenze ist an die Anzahl der in-flight-Requests mit bereits empfangener erster Antwortdaten verankert, um Kettenreaktionen bei der Fensterreduktion zu vermeiden
- Einzel-Probe-Erholung: Nach der Kühlzeit wird in die `Recover`-Phase gewechselt, in der nur `1` ungeprüfter Request freigegeben wird, um die Upstream-Erholung zu verifizieren; nach Empfang der ersten Antwortdaten erfolgt der Wechsel zu `Cruise` und die vollständige Fensterentsperrung
- Dreistufige O(1)-Warteschlange und einzelner Timer: Verwendet ein Slot-Slab und einen einzelnen Timer-Waker; beim Verwerfen einer Future durch Aufgabenabbruch oder Timeout erfolgt ein O(1)-Entfernen, ohne Hintergrund-Leaks
