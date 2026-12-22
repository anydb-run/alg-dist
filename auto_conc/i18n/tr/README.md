# auto_conc

Çoklu arayüz, çoklu belirteç eşzamanlı çağrılarına yönelik uyarlanabilir eşzamanlı zamanlayıcı, [hio](https://docs.rs/hio) tek çekirdekli asenkron çalışma zamanı üzerinde çalışır.

Üst akış servisinin gerçek hız sınırı eşiği genellikle zamanla ve anahtar kotasına göre dinamik olarak değişir; sabit eşzamanlık sayısı ya bant genişliğini heba eder ya da hız sınırını tekrar tekrar tetikler.

`auto_conc` her yuvayı bağımsız olarak `1`'den başlayarak eşzamanlık üst sınırını keşfeder, ilk bayt gecikme eğilimine ve yanıt sonuçlarına göre pencereyi yumuşak biçimde ayarlar ve hız sınırlaması ya da kalıcı geçersizlik durumunda yuvayı değiştirir ve izole eder.

## Kullanım

Linux varsayılan olarak `hio/uring` özelliğini etkinleştirir. Uygulama aynı zamanda `hio/epoll` özelliğini etkinleştirdikten sonra, çekirdek veya konteyner `io_uring` özelliğini devre dışı bırakırsa çalışma zamanında otomatik olarak `epoll` sürümüne düşer. Yalnızca `epoll` kullanıldığında, uygulamanın bu kütüphanenin ve `hio` modülünün varsayılan özelliklerini devre dışı bırakması ve `hio/epoll` özelliğini etkinleştirmesi gerekir.

```rust
//! Adaptif tek yuva zamanlama demosu: kira elde etme, ilk bayt süresi bildirme, hız sınırı soğuması işleme ve anlık görüntü okuma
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

  // New önceliğiyle ilk kullanılabilir yuva için kira başvurusu yap
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // İlk geçerli yanıt verisi alındığında ilk baynöt süresini derhal raporla
    lease.on_first_byte(Duration::from_millis(120));
    // Bu yuvada 429 hız sınırı tetiklemesini simüle edin ve soğutma öneri süresini alın
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Yeniden denemede soğumuş yuvaları atlayıp derhal başka sağlıklı bir yuvaya zamanla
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

Örnek çalıştırma:

```bash
cargo run -p auto_conc --example sim
```

## Arayüz

### Hub

Çoklu yuvaya sahip adaptif eşzamanlık zamanlama merkezi.

- `Hub::new(slot_cnt, max_conc)`: Varsayılan parametreler, belirtilen yuva sayısı ve küresel eşzamanlık üst sınırıyla zamanlayıcı oluşturur
- `Hub::with_cfg(slot_cnt, cfg)`: Özel `Cfg` ile zamanlayıcı oluşturur
- `acquire(prio, avoid)`: Önceliğe göre kullanılabilir yuva kirası başvurusunda bulunur, `avoid` içindeki yuvaları atlar ve `Acquire` döndürür
- `snap()`: Küresel özet anlık görüntüsü `HubSnap` döndürür (güncel eşzamanlık, aktif akış sayısı, güncel pencere ve `cap`, tarihsel tepe, kuyruk sayısı, hayatta yuva sayısı, kümülatif token sayısı)
- `slot_snap(slot)`: Belirtilen yuvanın `SlotSnap` anlık görüntüsünü döndürür

### Cfg ve DEFAULT_MAX

Zamanlayıcı parametre yapılandırması:

- `DEFAULT_MAX`: Varsayılan küresel eşzamanlık üst sınırı `4096` (tek yuva hâlâ `1`'den keşfe çıkar)
- `max_conc`: Küresel eşzamanlık toplam üst sınırı
- `probe_step`: Veriler onaylanmış ve sağlıklıyken pencere genişletme için en küçük aralık (varsayılan `1s`, `0` olarak ayarlanırsa pencere tamamen ilk baynöt varış ritmine göre genişletilir)
- `base_cool` / `max_cool`: Hız sınırı soğutma temel ve üst süre (varsayılan `1s` ile `30s` arası)
- `pace_gap`: Aynı yuvada ardışık paket gönderimlerinin minimum aralığı (varsayılan `25ms`)

### Acquire ve Lease

- `Acquire::Lease(lease)`: Edinilen yuva kirası; `slot()` yuva dizinini döndürür, `on_first_byte(ttft)` ilk yanıt verisi alındığında gecikme baz çizgisini yeniler ve hızlı başlatma genişletmesini kilidini açar, `settle(outcome)` bu isteği sonuçlandırır ve soğuma uyarısı döndürür
- `Acquire::Exhausted`: Hâlâ hayatta yuva var, ancak tümü `avoid` tarafından kapsanmış
- `Acquire::AllDead`: Tüm yuvalar kalıcı olarak devre dışı bırakılmış (ya da yuva sayısı `0`)

`Lease`, `settle` çağrılmadan atıldığında otomatik olarak `Outcome::Abort` ile kota iade edilir.

### Outcome

İstek kapatma geri bildirimi:

- `Outcome::Ok { tok }`: İstek başarılı, kümülatif token sayısı eklendi
- `Outcome::Congest { severity, retry_after, tok }`: Hız sınırı, aşırı yükleme veya ağ dalgalanması, pencere geri çekilme ve soğutma tetiklenir
- `Outcome::Abort`: Yerel iptal veya konjesyon dışı başarısızlık, yalnızca yuva iade edilir pencere küçültülmez
- `Outcome::Dead { code }`: Kimlik doğrulama veya kota kalıcı olarak geçersiz (ör. HTTP 401–403), yuva kalıcı olarak izole edilir

### Prio, Phase ve SlotSet

- `Prio`: İstek kuyruğu için üç katlı katı öncelik, sırasıyla `Retry` (yeniden deneme), `Cont` (çok turlu devam) ve `New` (yeni görev)
- `Phase`:Slot tıkanıklık aşaması; `Idle`, `Fast` (hızlı başlatma), `Probe`, `Cruise`, `Cool`, `Recover` ve `Dead` aşamalarını içerir
- `SlotSet`: Tek istekte denenmiş yuvaları kaydeden sıkışık bit haritası, `<= 64` yuva tamamen satır içi, yığın ayırması yok

## Mekanizma

- Veri tabanlı hızlı başlatma: Her yuva `Idle`'den ilk isteği gönderdikten sonra `Fast` aşamasına geçer, `1`'den başlar ve aynı anda henüz geçerli veri almamış en fazla `1` uçuştaki istek tutulur; ilk yanıt verisi alındığında ve son genişletmeden bu yana en az `probe_step` (varsayılan `1` sn, `0` olarak ayarlanabilir) geçtiğinde `1` eklenerek bir sonraki eşzamanlama serbest bırakılır, ilk sıkışıklık veya hata ortaya çıkana kadar
- Akısa sabitlenmiş geri çekilme: `Fast` aşamasında herhangi bir geçici hata ya da ardından gelen sıkışıklık, hızlı başlatmayı anında sonlandırır ve geri çekilme başlatılır; aynı nesildeki eşzamanlı hata yalnızca bir kez pencereyi azaltır, alt sınır ilk yanıt verisini almış akıştaki istek sayısına sabitlenir, zincirleme çığ etkisiyle pencere daralması önlenir
- Tek atımlı prob kurtarma: Soğuma süresi sona erdiğinde `Recover` aşamasına geçilir, yalnızca `1` onaylanmamış istek serbest bırakılarak üst akışın kurtarılması doğrulanır, ilk yanıt verisi alındıktan sonra tüm pencereler açılarak `Cruise`'a geçilir
- Üç katlı O(1) kuyruk ve tek zamanlayıcı: Yuva slab ve tek zamanlamalı uyandırıcı kullanılır, görev iptali veya zaman aşımında Future atıldığında O(1) söküm yapılır, arka plan sızıntısı yok
