# auto_conc

Ko'p interfeysli, ko'p tokenli parallel chaqiriqlar uchun moslashuvchi parallel jadvallovchi, [hio](https://docs.rs/hio) bir yadroli asinxron runtime ustida ishlaydi.

Yuqori oqim xizmatining haqiqiy tezlik cheklash chegarasi koʻpincha vaqt va kalit kvotasiga qarab dinamik oʻzgaradi; qatʼiy parallellik soni yo oʻtkazuvchanlikni isrof qiladi, yo qayta-qayta tezlik cheklashni ishga tushiradi.

`auto_conc` har bir slot uchun parallellik yuqori chegarasini mustaqil ravishda `1` dan boshlab tekshiradi, birinchi bayt kechikishi tendensiyasi va javob natijalariga qarab oynani silliq sozlaydi, tezlik cheklash yoki butunlay ishdan chiqish holatida slotni almashtiradi va izolyatsiya qiladi.

## Foydalanish

Linux'da `hio/uring` standart holda yoqilgan. Ilova `hio/epoll` ni ham bir vaqtda yoqsa va yadro yoki konteyner `io_uring` ni o'chirgan bo'lsa, runtime avtomatik ravishda `epoll` ga qaytadi. Faqat `epoll` dan foydalanilganda, ilova ushbu kutubxona va `hio` ning standart xususiyatlarini o'chirib, `hio/epoll` ni yoqishi kerak.

```rust
//! Adaptiv bitta slotli rejalashtirish demosi: lizing olish, birinchi bayt vaqtini xabar qilish, tezlik cheklash sovutishini qayta ishlash va oniy tasvirni oʻqish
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

  // New ustuvorligi bilan birinchi mavjud slotni soʻrash
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Birinchi valid javob ma'lumotlari qabul qilinganda birinchi bayt kechikishini (TTFT) o'z vaqtida qayd etish
    lease.on_first_byte(Duration::from_millis(120));
    // Bu slotda 429 tezlik cheklash ishga tushishini simulyatsiya qilish va sovutish boʻyicha tavsiya etilgan davomiylikni olish
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} orqaga chekindi, sovutish={wait:?}");
  }

  // Qayta urinishda sovutilgan slotni oʻtkazib yuborib, darhol boshqa sogʻlom slotga rejalashtirish
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("{slot} slotida qayta urinish muvaffaqiyatli boʻldi");
  }

  let snap = hub.snap();
  println!("eng yuqori={} sigʻim={} token={}", snap.peak, snap.cap, snap.tok);
}
```

Misolni ishga tushirish:

```bash
cargo run -p auto_conc --example sim
```

## Interfeys

### Hub

Koʻp slotli adaptiv parallellik rejalashtirish markazi.

- `Hub::new(slot_cnt, max_conc)`: standart parametrlar, koʻrsatilgan slotlar soni va global parallellik chegarasi bilan rejalashtiruvchi yaratadi
- `Hub::with_cfg(slot_cnt, cfg)`: maxsus `Cfg` bilan rejalashtiruvchi yaratadi
- `acquire(prio, avoid)`: ustuvorlik boʻyicha mavjud slot lizingini soʻraydi, `avoid` ichidagi slotlarni oʻtkazib yuboradi, `Acquire` qaytaradi
- `snap()`: global jamlangan oniy tasvir `HubSnap` ni qaytaradi (joriy parallellik, oqimga kirgan soʻrovlar soni, joriy oyna va `cap`, tarixiy eng yuqori qiymat, navbat soni, tirik slotlar soni, jami tokenlar soni)
- `slot_snap(slot)`: koʻrsatilgan slotning `SlotSnap` oniy tasvirini qaytaradi

### Cfg va DEFAULT_MAX

Rejalashtiruvchi parametrlari konfiguratsiyasi:

- `DEFAULT_MAX`: standart global parallellik chegarasi `4096` (bitta slot baribir `1` dan boshlab tekshiriladi)
- `max_conc`: global parallellikning umumiy chegarasi
- `probe_step`: Ma'lumot tasdiqlangan va oqim sog'lom bo'lganda oynani kengaytirish uchun minimal oralig' (standart `1s`, `0` ga qo'yilsa, faqat birinchi bayt kelish ritmi bo'yicha oyna kengaytiriladi)
- `base_cool` / `max_cool`: tezlik cheklash sovutishining asosiy va yuqori chegara davomiyligi (standart `1s` dan `30s` gacha)
- `pace_gap`: bir slotdan ketma-ket soʻrov yuborishning minimal oraligʻi (standart `25ms`)

### Acquire va Lease

- `Acquire::Lease(lease)`: Olingan slot ijarasi; `slot()` slot indeksini qaytaradi, `on_first_byte(ttft)` birinchi javob ma'lumotlari qabul qilinganda kechikish bazasini yangilaydi va tez ishga tushirish oynasini kengaytirishni ochib beradi, `settle(outcome)` joriqi so'rovni yakunlaydi va sovutish ko'rsatmasi qaytaradi
- `Acquire::Exhausted`: hali tirik slotlar bor, lekin ularning barchasi `avoid` bilan qoplangan
- `Acquire::AllDead`: barcha slotlar butunlay oʻchirilgan (yoki slotlar soni `0`)

`Lease` `settle` chaqirilmasdan tashlab yuborilsa, avtomatik ravishda `Outcome::Abort` boʻyicha kvotani qaytaradi.

### Outcome

Soʻrovni yakunlash boʻyicha fikr-mulohaza:

- `Outcome::Ok { tok }`: soʻrov muvaffaqiyatli boʻldi va tokenlar sonini jamlaydi
- `Outcome::Congest { severity, retry_after, tok }`: tezlik cheklash, ortiqcha yuklama yoki tarmoq tebranishi; oynani orqaga qaytarish va sovutishni ishga tushiradi
- `Outcome::Abort`: mahalliy bekor qilish yoki tirbandlikdan boshqa xatolik; faqat slotni qaytaradi, oynani qisqartirmaydi
- `Outcome::Dead { code }`: autentifikatsiya yoki kvota butunlay ishlamay qolishi (masalan, HTTP 401–403); bu slotni butunlay izolyatsiya qiladi

### Prio, Phase va SlotSet

- `Prio`: soʻrovlar navbatining uch darajali qatʼiy ustuvorligi, ketma-ket `Retry` (qayta urinish), `Cont` (koʻp bosqichli davom ettirish) va `New` (yangi vazifa)
- `Phase`:slot tiqilishi bosqichi, jumladan `Idle`, `Fast` (tez ishga tushish), `Probe`, `Cruise`, `Cool`, `Recover` va `Dead`
- `SlotSet`: bitta soʻrovda sinab koʻrilgan slotlarni qayd etuvchi ixcham bit xaritasi; `<= 64` slot toʻliq inline, heap ajratishsiz

## Mexanizm

- Ma'lumotlar asosidagi tez ishga tushirish: Har bir slot `Idle` holatidan birinchi so'rovni yuborgach `Fast` bosqichiga o'tadi, `1` dan boshlaydi, bir vaqtda eng ko'p `1` ta hali valid ma'lumot olishmagan yo'ldagi so'rov saqlanadi; birinchi javob ma'lumotlari qabul qilingan va so'nggi oyna kengaytirishidan beri kamida `probe_step` o'tgach (standart `1` soniya, `0` ga sozlash mumkin) gina `1` qo'shiladi va keyingi parallel so'rovga yo'l ochiladi, birinchi tomilish yoki xato yuzaga kelgunicha davom etadi
- Oqimga bog'langan orqaga chekinish: `Fast` bosqichida istalgan vaqtinchalik xato yoki keyinchalik tomilish yuz bersa, tez ishga tushirish darhol to'xtatiladi va orqaga chekiniladi; bir xil avlodning parallel xatolari oynadan faqat bir marta ayiradi, pastki chegara birinchi javob ma'lumotlarini olgan oqimdagi so'rovlar soniga bog'lanadi, zanjirli lavina kabi oyna torayishining oldini oladi
- Yakka pufak orqali tiklash: Sovutish tugagach `Recover` bosqichiga o'tiladi, faqat `1` ta tasdiqlanmagan so'rov yo'lga qo'yiladi va yuqori oqimning tiklangani tekshiriladi; birinchi javob ma'lumotlari qabul qilingach `Cruise` bosqichiga o'tib, butun oyna ochiladi
- Uch darajali O(1) navbat va yagona taymer: slot slab va yagona taymer uygʻotgichidan foydalanadi; vazifa bekor qilinganda yoki timeoutda Future tashlab yuborilganda O(1) olib tashlanadi, fon oqishlarisiz
