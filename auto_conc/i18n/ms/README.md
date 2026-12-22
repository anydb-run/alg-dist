# auto_conc

Penjadual keserentakan adaptif untuk panggilan serentak berbilang antara muka dan berbilang token, berjalan pada runtime tak segerak teras tunggal [hio](https://docs.rs/hio).

Ambang had kadar sebenar perkhidmatan huluan selalunya berubah secara dinamik mengikut masa dan kuota kunci; bilangan konkurensi tetap sama ada membazirkan daya pemprosesan atau berulang kali mencetuskan had kadar.

`auto_conc` menyiasat had konkurensi secara berasingan bagi setiap slot bermula daripada `1`, melaraskan tetingkap secara licin berdasarkan trend kependaman bait pertama dan hasil respons, serta menukar dan mengasingkan slot apabila berlaku had kadar atau kegagalan kekal.

## Penggunaan

Linux mengaktifkan `hio/uring` secara lalai. Selepas aplikasi turut mengaktifkan `hio/epoll`, jika kernel atau kontena melumpuhkan `io_uring`, ia akan beralih secara automatik kepada `epoll` semasa masa jalan. Apabila hanya menggunakan `epoll`, aplikasi perlu mematikan ciri lalai pustaka ini dan `hio`, serta mengaktifkan `hio/epoll`.

```rust
//! Demo penjadualan satu slot adaptif: memperoleh pajakan, melaporkan masa bait pertama, mengendalikan penyejukan had kadar dan membaca syot kilat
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

  // Memohon slot tersedia pertama dengan keutamaan New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Laporkan masa byte pertama dengan tepat apabila data respons berkesan pertama diterima
    lease.on_first_byte(Duration::from_millis(120));
    // Simulasikan slot ini mencetuskan had kadar 429 dan dapatkan tempoh cadangan penyejukan
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Semasa cuba semula, langkau slot yang telah disejukkan dan jadualkan segera ke slot sihat yang lain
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

Jalankan contoh:

```bash
cargo run -p auto_conc --example sim
```

## Antara muka

### Hub

Pusat penjadualan konkurensi adaptif berbilang slot.

- `Hub::new(slot_cnt, max_conc)`: Mencipta penyelaras dengan parameter lalai, bilangan slot yang ditentukan dan had konkurensi global
- `Hub::with_cfg(slot_cnt, cfg)`: Mencipta penyelaras menggunakan `Cfg` tersuai
- `acquire(prio, avoid)`: Memohon pajakan slot tersedia mengikut keutamaan, melangkau slot dalam `avoid`, dan mengembalikan `Acquire`
- `snap()`: Mengembalikan syot kilat ringkasan global `HubSnap` (konkurensi semasa, bilangan strim yang dimasuki, tetingkap semasa dan `cap`, puncak sejarah, bilangan dalam baris gilir, bilangan slot hidup, jumlah token terkumpul)
- `slot_snap(slot)`: Mengembalikan syot kilat `SlotSnap` bagi slot yang ditentukan

### Cfg dan DEFAULT_MAX

Konfigurasi parameter penyelaras:

- `DEFAULT_MAX`: Had atas konkurensi global lalai `4096` (slot tunggal masih bermula penyiasatan daripada `1`)
- `max_conc`: Had atas jumlah konkurensi global
- `probe_step`：Selang minimum pengembangan tingkap apabila data telah disahkan dan sihat（lalai `1s`，ditetapkan `0` untuk pengembangan tingkap sepenuhnya mengikut irama ketibaan byte pertama）
- `base_cool` / `max_cool`: Tempoh asas dan had atas penyejukan had kadar (lalai `1s` hingga `30s`)
- `pace_gap`: Jarak minimum antara penghantaran berturut-turut pada slot yang sama (lalai `25ms`)

### Acquire dan Lease

- `Acquire::Lease(lease)`：Sewa slot yang diperoleh；`slot()` mengembalikan indeks slot，`on_first_byte(ttft)` menyegarkan garis asas kelewatan dan membuka pengembangan permulaan pantas apabila data respons pertama diterima，`settle(outcome)` menyelesaikan permintaan semasa dan mengembalikan penunjuk pendinginan
- `Acquire::Exhausted`: Masih ada slot hidup, tetapi semuanya telah diliputi oleh `avoid`
- `Acquire::AllDead`: Semua slot telah dinyahdayakan secara kekal (atau bilangan slot ialah `0`)

`Lease` yang digugurkan sebelum `settle` dipanggil akan memulangkan kuota secara automatik sebagai `Outcome::Abort`.

### Outcome

Maklum balas penyelesaian permintaan:

- `Outcome::Ok { tok }`: Permintaan berjaya dan mengumpul bilangan token
- `Outcome::Congest { severity, retry_after, tok }`: Had kadar, beban berlebihan atau ketaran rangkaian, mencetuskan kemunduran tetingkap dan penyejukan
- `Outcome::Abort`: Pembatalan setempat atau kegagalan bukan kesesakan, hanya memulangkan slot tanpa mengecilkan tetingkap
- `Outcome::Dead { code }`: Pengesahan atau kuota gagal secara kekal (seperti HTTP 401–403), mengasingkan slot itu secara kekal

### Prio、Phase dan SlotSet

- `Prio`: Keutamaan ketat tiga peringkat dalam baris gilir permintaan, masing-masing `Retry` (cuba semula), `Cont` (sambung berbilang pusingan) dan `New` (tugas baharu)
- `Phase`：Peringkat kesesakan slot, termasuk `Idle`, `Fast` (permulaan pantas), `Probe`, `Cruise`, `Cool`, `Recover` dan `Dead`
- `SlotSet`: Peta bit padat yang merekod slot yang telah dicuba dalam satu permintaan, `<= 64` slot semuanya sebaris tanpa peruntukan timbunan

## Mekanisme

- Permulaan pantas didorong data：Setiap slot berpindah dari `Idle` ke fasa `Fast` selepas menghantar permintaan pertama，bermula dari `1`，dengan maksimum `1` permintaan dalam laluan yang belum menerima data berkesan pada satu-satu masa；tambah `1` dan lepaskan serempangan seterusnya hanya apabila data respons pertama diterima dan selang sejak pengembangan tingkap terakhir sekurang-kurangnya `probe_step`（lalai `1` saat，boleh ditetapkan `0`），sehingga kemunculan kesesakan atau ralat pertama
- Pengunduran berjangkar aliran：Sebarang ralat sekelip saat dalam fasa `Fast` atau kesesakan susulan akan mendamatkan permulaan pantas serta-merta dan mengundur；ralat serempangan dalam generasi yang sama hanya mengurangkan tingkap sekali，batas bawah berjangkar kepada bilangan permintaan dalam aliran yang telah menerima data respons pertama，mengelak susutan tingkap berantai
- Pemulihan probe tunggal：Selepas tamat tempoh pendinginan，berpindah ke fasa `Recover`，hanya lepaskan `1` permintaan yang belum disahkan untuk mengesahkan pemulihan hulu，kemudian berpindah ke `Cruise` untuk membuka semua tingkap setelah data respons pertama diterima
- Baris gilir O(1) tiga peringkat dan pemasa tunggal: Menggunakan slab slot dan pembangun tunggal pemasa, apabila tugas dibatalkan atau Future digugurkan kerana tamat masa, penyingkiran O(1) dilakukan tanpa kebocoran latar belakang
