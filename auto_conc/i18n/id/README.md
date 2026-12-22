# auto_conc

Penjadwal konkuren adaptif untuk panggilan konkuren multi-antarmuka dan multi-token, yang berjalan di atas runtime asinkron single-core [hio](https://docs.rs/hio).

Ambang batas pengendalian laju aktual layanan upstream sering berubah dinamis seiring waktu dan kuota kunci API, sehingga jumlah konkurensi tetap baik menyia-nyiakan throughput maupun memicu pengendalian laju berulang.

`auto_conc` secara independen per slot mendeteksi batas atas konkurensi mulai dari `1`, menyesuaikan jendela secara halus berdasarkan tren latensi byte pertama dan hasil respons, serta beralih dan mengisolasi slot saat terjadi pengendalian laju atau kegagalan permanen.

## Penggunaan

Linux secara default mengaktifkan `hio/uring`. Setelah aplikasi juga mengaktifkan `hio/epoll`, jika kernel atau kontainer menonaktifkan `io_uring`, saat runtime akan otomatis beralih ke `epoll`. Saat hanya menggunakan `epoll`, aplikasi perlu menonaktifkan fitur default pustaka ini dan `hio`, serta mengaktifkan `hio/epoll`.

```rust
//! Demonstrasi penjadwalan single-slot adaptif: akuisisi sewa, pelaporan durasi byte pertama, penanganan pendinginan pengendalian laju, dan pembacaan snapshot
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cgf {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // Permohonkan slot pertama yang tersedia dengan prioritas New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Laporkan waktu hingga byte pertama secara tepat waktu saat data respons valid pertama diterima
    lease.on_first_byte(Duration::from_millis(120));
    // Simulasikan slot ini memicu pengendalian laju 429 dan dapatkan durasi pendinginan yang disarankan
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Saat retry, lewati slot yang sudah pendingin dan jadwalkan segera ke slot sehat lainnya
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

Menjalankan contoh:

```bash
cargo run -p auto_conc --example sim
```

## Antarmuka

### Hub

Pusat penjadwalan konkurensi adaptif multi-slot.

- `Hub::new(slot_cnt, max_conc)`: membuat penjadwal dengan parameter default, jumlah slot yang ditentukan, dan batas atas konkurensi global
- `Hub::with_cfg(slot_cnt, cfg)`: membuat penjadwal menggunakan `Cfg` kustom
- `acquire(prio, avoid)`: memohon sewa slot tersedia berdasarkan prioritas, melewati slot di `avoid`, mengembalikan `Acquire`
- `snap()`: mengembalikan snapshot agregat global `HubSnap` (konkurensi saat ini, jumlah stream masuk, jendela dan `cap` saat ini, puncak historis, jumlah antrean, jumlah slot hidup, jumlah token kumulatif)
- `slot_snap(slot)`: mengembalikan snapshot `SlotSnap` untuk slot yang ditentukan

### Cfg dan DEFAULT_MAX

Konfigurasi parameter penjadwal:

- `DEFAULT_MAX`: batas atas konkurensi global default `4096` (slot tunggal tetap mulai dari `1` untuk deteksi)
- `max_conc`: batas atas total konkurensi global
- `probe_step`: interval minimal ekspansi jendela saat data sudah terkonfirmasi dan sehat (default `1s`; jika di-set `0`, ekspansi sepenuhnya mengikuti irama kedatangan byte pertama)
- `base_cool` / `max_cool`: durasi dasar dan maksimum pendinginan pengendalian laju (default `1s` hingga `30s`)
- `pace_gap`: jarak minimum pengiriman berurutan pada slot yang sama (default `25ms`)

### Acquire dan Lease

- `Acquire::Lease(lease)`: izin sewa slot yang diperoleh; `slot()` mengembalikan indeks slot, `on_first_byte(ttft)` memperbarui baseline latensi dan membuka ekspansi fast-start saat data respons pertama diterima, `settle(outcome)` menyelesaikan permintaan ini dan mengembalikan petunjuk cooldown
- `Acquire::Exhausted`: masih ada slot hidup, tetapi semuanya sudah dicakup oleh `avoid`
- `Acquire::AllDead`: semua slot telah dinonaktifkan secara permanen (atau jumlah slot adalah `0`)

`Lease` yang dibuang sebelum `settle` dipanggil akan otomatis mengembalikan kuota sebagai `Outcome::Abort`.

### Outcome

Umpan balik penyelesaian permintaan:

- `Outcome::Ok { tok }`: permintaan berhasil dan jumlah token terakumulasi
- `Outcome::Congest { severity, retry_after, tok }`: pengendalian laju, beban berlebih, atau gangguan jaringan, memicu mundurnya jendela dan pendinginan
- `Outcome::Abort`: pembatalan lokal atau kegagalan non-kongesti, hanya mengembalikkan slot tanpa mengecilkan jendela
- `Outcome::Dead { code }`: autentikasi atau kuota gugur permanen (mis. HTTP 401–403), mengisolasi slot tersebut secara permanen

### Prio, Phase, dan SlotSet

- `Prio`: prioritas ketat tiga tingkat untuk antrean permintaan, berturut-turut `Retry` (percobaan ulang), `Cont` (lanjutan multi-panggilan), dan `New` (tugas baru)
- `Phase`: fase kongesti slot, termasuk `Idle`, `Fast` (fast start), `Probe`, `Cruise`, `Cool`, `Recover` dan `Dead`
- `SlotSet`: bitset ringkas yang mencatat slot yang sudah dicoba untuk satu permintaan, `<= 64` slot sepenuhnya inline tanpa alokasi heap

## Mekanisme

- Fast-start berbasis data: setiap slot masuk ke fase `Fast` setelah mengeluarkan permintaan pertama dari `Idle`, dimulai dari `1`, hanya mempertahankan maksimal `1` permintaan in-flight yang belum menerima data valid; menambah `1` dan melepaskan concurrency berikutnya hanya setelah data respons pertama diterima dan interval sejak ekspansi jendela terakhir minimal `probe_step` (default `1` detik, bisa di-set `0`), hingga kemacetan atau error pertama terjadi
- Backoff terikat in-flight: pada fase `Fast`, error sementara apa pun atau kemacetan yang muncul kemudian akan secara instan mengakhiri fast-start dan melakukan backoff; error konkuren dalam generasi yang sama hanya mengurangi jendela sekali, batas bawah terikat ke jumlah permintaan in-flight yang sudah menerima data respons pertama, menghindari pengecilan jendela beruntun seperti longsor
- Pemulihan probe tunggal: setelah cooldown berakhir, masuk ke fase `Recover`, hanya melepaskan `1` permintaan yang belum terkonfirmasi untuk memverifikasi pemulihan upstream, setelah data respons pertama diterima lalu beralih ke `Cruise` untuk membuka seluruh jendela
- Antrean O(1) tiga tingkat dan satu timer: menggunakan slab slot dan satu pending wake-up, saat tugas dibatalkan atau Future dibuang karena timeout, penghapusan O(1), tanpa kebocoran latar belakang
