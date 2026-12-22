# auto_conc

Çox interfeysli, çox tokenlı paralel çağırışlar üçün nəzərdə tutulmuş adaptiv paralel planlayıcı, [hio](https://docs.rs/hio) tək-əzərli asinxron işləmə mühiti üzərində işləyir.

Yuxarı axın xidmətlərinin real sürət məhdudiyyəti hədləri çox vaxt vaxta və açar kvotalarına görə dinamik dəyişir; sabit konkurentlik sayı ya ötürmə qabiliyyətini israf edir, ya da təkrar-təkrar sürət məhdudiyyətinə səbəb olur.

`auto_conc` hər slot üçün konkurentlik yuxarı həddini müstəqil şəkildə `1`-dən başlayaraq yoxlayır, ilk bayt gecikməsinin tendensiyasına və cavab nəticələrinə əsasən pəncərəni hamar şəkildə tənzimləyir, sürət məhdudiyyəti və ya daimi nasazlıq zamanı slotları dəyişdirir və təcrid edir.

## İstifadə

Linux `hio/uring`-i standart olaraq aktivləşdirir. Tətbiq eyni zamanda `hio/epoll`-u aktivləşdirdikdən sonra, əgər nüvə və ya konteyner `io_uring`-i deaktiv edərsə, iş zamanı avtomatik olaraq `epoll`-a keçid edilir. Yalnız `epoll` istifadə edildikdə, tətbiq bu kitabxananın və `hio`-nun standart xüsusiyyətlərini söndürməli və `hio/epoll`-u aktivləşdirməlidir.

```rust
//! Adaptiv tək-slot planlaşdırma nümayişi: icarə almaq, ilk bayt vaxtını bildirmək, sürət məhdudiyyəti soyumasını idarə etmək və snapshot oxumaq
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

  // New prioriteti ilə ilk mövcud slotu tələb et
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // İlk etibarlı cavab məlumatı alındıqda birinci bayt gecikmə vaxtını dərhal qeydə alın
    lease.on_first_byte(Duration::from_millis(120));
    // Bu slotun 429 sürət məhdudiyyətinə düşməsini simulyasiya et və tövsiyə olunan soyuma müddətini al
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Yenidən cəhddə soyumuş slotları atla və dərhal başqa sağlam slota keç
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

Nümunəni işə salın:

```bash
cargo run -p auto_conc --example sim
```

## İnterfeys

### Hub

Çoxslotlu adaptiv konkurentlik planlaşdırma mərkəzi.

- `Hub::new(slot_cnt, max_conc)`: default parametrlərlə, göstərilən slot sayı və qlobal konkurentlik yuxarı həddi ilə planlaşdırıcı yaradır
- `Hub::with_cfg(slot_cnt, cfg)`: fərdi `Cfg` ilə planlaşdırıcı yaradır
- `acquire(prio, avoid)`: prioritetə uyğun olaraq mövcud slot icarəsini istəyir, `avoid` içindəki slotları atlayır və `Acquire` qaytarır
- `snap()`: qlobal xülasə snapshot-u `HubSnap` qaytarır (cari konkurentlik, axına daxil olmuş sorğu sayı, cari pəncərə və `cap`, tarixi pik, növbədə olanların sayı, sağ qalan slot sayı, yığılmış token sayı)
- `slot_snap(slot)`: göstərilən slot üçün `SlotSnap` snapshot-u qaytarır

### Cfg və DEFAULT_MAX

Planlaşdırıcı parametrlərinin konfiqurasiyası:

- `DEFAULT_MAX`: default qlobal konkurentlik yuxarı həddi `4096` (tək slot hələ də `1`-dən başlayaraq yoxlanılır)
- `max_conc`: qlobal konkurentliyin ümumi yuxarı həddi
- `probe_step`: məlumat təsdiqlənmiş və sistem sağlam olduqda minimal pəncərə genişləndirmə intervalı (standart `1s`, `0` təyin edilərsə yalnız birinci bayt çatışma ritmi ilə pəncərə genişləndirilir)
- `base_cool` / `max_cool`: sürət məhdudiyyəti soyumasının əsas və yuxarı müddəti (default `1s` ilə `30s` arası)
- `pace_gap`: eyni slotdan ardıcıl paket göndərmənin minimum intervalı (default `25ms`)

### Acquire və Lease

- `Acquire::Lease(lease)`: əldə edilən slot icarəsi; `slot()` slotun indeksini qaytarır, `on_first_byte(ttft)` ilk cavab məlumatı alındıqda gecikmə bazasını təzələyir və sürətli start pəncərə genişləndirməsini açır, `settle(outcome)` bu sorğunu xülasə edib soyutma göstəricisini qaytarır
- `Acquire::Exhausted`: hələ sağ qalan slotlar var, lakin hamısı `avoid` tərəfindən əhatə olunub
- `Acquire::AllDead`: bütün slotlar daimi olaraq deaktiv edilib (və ya slot sayı `0`-dır)

`Lease` `settle` çağırılmadan əvvəl atıldıqda avtomatik olaraq `Outcome::Abort` üzrə kvotanı qaytarır.

### Outcome

Sorğunun yekunlaşdırılması üzrə əks əlaqə:

- `Outcome::Ok { tok }`: sorğu uğurludur və token sayını yığır
- `Outcome::Congest { severity, retry_after, tok }`: sürət məhdudiyyəti, həddindən artıq yüklənmə və ya şəbəkə titrəməsi; pəncərənin geri çəkilməsinə və soyumaya səbəb olur
- `Outcome::Abort`: lokal ləğv və ya tıxanma olmayan uğursuzluq; yalnız slotu qaytarır, pəncərəni kiçiltmir
- `Outcome::Dead { code }`: autentifikasiya və ya kvota daimi etibarsızlaşıb (məsələn, HTTP 401–403), həmin slotu daimi təcrid edir

### Prio, Phase və SlotSet

- `Prio`: sorğu növbəsinin üçsəviyyəli ciddi prioriteti; sırası ilə `Retry` (yenidən cəhd), `Cont` (çoxraundlu davam) və `New` (yeni tapşırıq)
- `Phase`: Slot tıxanma mərhələsi, o cümlədən `Idle`, `Fast` (sürətli başlanğıc), `Probe`, `Cruise`, `Cool`, `Recover` və `Dead`
- `SlotSet`: tək sorğunun artıq sınadığı slotları qeyd edən yığcam bit xəritəsi; `<= 64` slot tamamilə inline-dır, heap ayrılması yoxdur

## Mexanizm

- Məlumatla idarə olunan sürətli start: hər slot `Idle` rejimindən ilk sorğunu göndərdikdə `Fast` mərhələsinə keçir, `1`-dən başlayır, eyni vaxtda etibarlı məlumat hələ alinmamış ən çox `1` işlək sorqu saxlanılır; ilk cavab məlumatı alındıqda və son pəncərə genişləndirməsindən bəri `probe_step` (standart `1` saniyə, `0` təyin oluna bilər) müddəti keçdikdə `1` artırılır və növbəti paralellik buraxılır, ilk sıxışma və ya xəta olanda kimi
- Axın əsaslı geri çəkilmə: `Fast` mərhələsində istənilən müvəqqəti xəta və ya sonrakı sıxışma sürətli startı dərhal dayandıraraq geri çəkilməyə səbəb olur; eyni nəslin paralel xətalari pəncərəni yalnız bir dəfə azaldır, aşağı sərhəd ilk cavab məlumatını almış axında olan sorqu sayına bağlanır, ardıcıl pəncərə daralması qırgınının qarşısı alınır
- Tək probe bərpası: soyutma bitdikdə `Recover` mərhələsinə keçilir, yuxarı axının bərpa olunduğunu yoxlamaq üçün yalnız `1` təsdiqlənməmiş sorqu buraxılır, ilk cavab məlumatı alındıqdan sonra `Cruise` rejiminə keçilib bütün pəncərənin bloku aradan qaldırılır
- Üçsəviyyəli O(1) növbə və tək taymer: slot slab-ı və tək taymer oyadıcısından istifadə edir; tapşırıq ləğv edildikdə və ya timeout ilə Future atıldıqda O(1) çıxarılır, fonda sızma olmur
