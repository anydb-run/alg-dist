# auto_conc

Adaptacyjny współbieżny scheduler obsługujący jednoczesne wywołania wielu interfejsów z wieloma tokenami, działający na jednordzeniowym asynchronicznym runtime [hio](https://docs.rs/hio).

Prawdziwe progi ograniczania przepustowości usług górnotokowych często zmieniają się dynamicznie wraz z czasem i kwotami kluczy; stała liczba współbieżności albo marnuje przepustowość, albo wielokrotnie wywołuje limitowanie.

`auto_conc` niezależnie dla każdego slotu sonduje limit współbieżności od `1`, płynnie dostosowuje okno na podstawie trendu opóźnień pierwszego bajtu i wyników odpowiedzi oraz przełącza i izoluje sloty przy limitowaniu lub trwałej nieważności.

## Użycie

Linux domyślnie włącza `hio/uring`. Po jednoczesnym włączeniu przez aplikację `hio/epoll`, jeśli jądro lub kontener wyłączy `io_uring`, w czasie działania nastąpi automatyczne przełączenie na `epoll`. W przypadku korzystania wyłącznie z `epoll` aplikacja musi wyłączyć domyślne funkcje tej biblioteki oraz `hio` i włączyć `hio/epoll`.

```rust
//! Adaptacyjny przykład harmonogramu pojedynczego slotu: uzyskanie lease, zgłoszenie czasu pierwszego bajtu, obsługa ochłodzenia limitu i odczyt migawki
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

  // Złóż wniosek o pierwszy dostępny slot z priorytetem New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Po otrzymaniu pierwszych ważnych danych odpowiedzi natychmiast raportuj czas do pierwszego bajtu
    lease.on_first_byte(Duration::from_millis(120));
    // Symuluj wywołanie limitu 429 dla tego slotu i pobierz zalecany czas ochłodzenia
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Przy ponownej próbie pomiń schłodzone sloty i natychmiast zaplanuj na inny zdrowy slot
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

Uruchomienie przykładu:

```bash
cargo run -p auto_conc --example sim
```

## Interfejs

### Hub

Centrum adaptacyjnego harmonogramu współbieżności wielu slotów.

- `Hub::new(slot_cnt, max_conc)`：utwórz harmonogramier z domyślnymi parametrami, określoną liczbą slotów i globalnym limitem współbieżności
- `Hub::with_cfg(slot_cnt, cfg)`：utwórz harmonogramier z niestandardowym `Cfg`
- `acquire(prio, avoid)`：złóż wniosek o lease dostępnego slotu według priorytetu, pomiń sloty w `avoid`, zwróć `Acquire`
- `snap()`：zwróć globalną migawkę podsumowania `HubSnap` (bieżąca współbieżność, liczba żądań w strumieniu, bieżące okno i `cap`, historyczne maksimum, liczba w kolejce, liczba żywych slotów, kumulatywna liczba tokenów)
- `slot_snap(slot)`：zwróć migawkę `SlotSnap` dla wskazanego slotu

### Cfg i DEFAULT_MAX

Konfiguracja parametrów harmonogramieru:

- `DEFAULT_MAX`：domyślny globalny limit współbieżności `4096` (pojedynczy slot nadal sonduje od `1`)
- `max_conc`：globalny łączny limit współbieżności
- `probe_step`: minimalny odstęp rozszerzania okna, gdy dane są potwierdzone i zdrowe (domyślnie `1s`; ustawienie na `0` oznacza rozszerzanie okna wyłącznie w rytmie otrzymywania pierwszego bajtu)
- `base_cool` / `max_cool`：bazowy i maksymalny czas ochłodzenia limitu (domyślnie `1s` do `30s`)
- `pace_gap`：minimalny odstęp między kolejnymi wysyłkami w tym samym slocie (domyślnie `25ms`)

### Acquire i Lease

- `Acquire::Lease(lease)`: otrzymany leasing slotu; `slot()` zwraca indeks slotu, `on_first_byte(ttft)` odświeża bazę opóźnień i odblokowuje rozszerzanie okna w trybie szybkiego startu po otrzymaniu pierwszych danych odpowiedzi, `settle(outcome)` rozlicza bieżące żądanie i zwraca informację o chłodzeniu
- `Acquire::Exhausted`：pozostają żywe sloty, ale wszystkie są objęte `avoid`
- `Acquire::AllDead`：wszystkie sloty zostały trwale wyłączone (albo liczba slotów wynosi `0`)

`Lease` porzucony przed wywołaniem `settle` automatycznie zwraca kwotę jako `Outcome::Abort`.

### Outcome

Feedback rozliczenia żądania:

- `Outcome::Ok { tok }`：żądanie pomyślne, skumuluj liczbę tokenów
- `Outcome::Congest { severity, retry_after, tok }`：limitowanie, przeciążenie lub wstrząsy sieci, uruchamia cofnięcie okna i ochłodzenie
- `Outcome::Abort`：lokalne anulowanie lub awaria inna niż kongestia, jedynie zwróć slot bez zwężania okna
- `Outcome::Dead { code }`：autoryzacja lub kwota trwale nieważna (np. HTTP 401–403), trwale izoluj ten slot

### Prio, Phase i SlotSet

- `Prio`：trzy poziomy ścisłego priorytetu kolejki żądań: `Retry` (ponowienie), `Cont` (kontynuacja wielu rund) i `New` (nowe zadanie)
- `Phase`: faza przeciążenia slotu, obejmująca `Idle`, `Fast` (szybki start), `Probe`, `Cruise`, `Cool`, `Recover` i `Dead`
- `SlotSet`：kompaktowa mapa bitowa rejestrująca próbowane sloty w jednym żądaniu, `<= 64` slotów w całości inline bez alokacji na stosie

## Mechanizm

- Szybki start sterowany danymi: każdy slot po wysłaniu pierwszego żądania z fazy `Idle` wchodzi w fazę `Fast`, startując od `1`, przy czym równocześnie utrzymywanych jest co najwyżej `1` żądanie w toku bez otrzymanych ważnych danych; zwiększenie o `1` i puszczenie kolejnego żądania równoległego następuje dopiero po otrzymaniu pierwszych danych odpowiedzi i upływie co najmniej `probe_step` od ostatniego rozszerzenia okna (domyślnie `1` s; można ustawić na `0`), aż do pierwszego wystąpienia zatoru lub błędu
- Wycofanie zakotwiczone do żądań w toku: wszelki błąd chwilowy w fazie `Fast` lub późniejszy zator natychmiast kończy szybki start i wywołuje wycofanie; równoległe błędy w tej samej generacji pomniejszają okno wyłącznie raz, a dolny limit jest zakotwiczony do liczby żądań w toku, które już otrzymały pierwsze dane odpowiedzi, co zapobiega lawinowemu skurczeniu okna
- Jednorazowa sonda odzysku: po zakończeniu chłodzenia przechodzi się w fazę `Recover`, w której puszczane jest wyłącznie `1` niepotwierdzone żądanie w celu weryfikacji przywrócenia działania góry; po otrzymaniu pierwszych danych odpowiedzi przechodzi się do fazy `Cruise`, odblokowując pełne okno
- Trójstopniowa kolejka O(1) i pojedynczy timer: wykorzystanie slab slotów i pojedynczego wybudzacza timerowego; przy anulowaniu zadania lub przekroczeniu czasu na Future – usunięcie w O(1), bez wycieków w tle
