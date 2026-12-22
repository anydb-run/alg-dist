# cron_tick

Rust-ში სრულად გაწერილი ბიბლიოთეკა 5- და 6-ველური გრიგორიული კალენდრის cron-გამოთქმების გასაანალიზებლად და შემდეგ გაშვების დროის გამოსათვლელად.

რეალიზებულია ზუსტი გრიგორიული კალენდრის არითმეტიკასა და ბიტული ნიღბებით ძიების მიხედვით, გარე დროის ბიბლიოთეკებზე ან მონაცემთა ბაზის კომპონენტებზე დამოკიდებული არ არის. მხარს უჭერს სტანდარტულ 5 ველს (წუთი, საათი, დღე, თვე, კვირა), 6 ველს (წამი, წუთი, საათი, დღე, თვე, კვირა), მაკრო-ალტერნატივებს (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), სიებს, დიაპაზონებს, ნაბიჯებსა და დადებით/უარყოფით დროის ზონის ოფსეტებს.

## გამოყენების მაგალითი

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-ველური სამუშაო დღის განრიგის cron-გამოთქმის ანალიზი (ორშაბათიდან ხუთშაბათამდე 09:30-ზე).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ოთხშაბათი).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // წამების ველის მქონე 6-ველური გამოთქმისა და სტანდარტული მაკრო-ალტერნატივების ანალიზი.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // გადამკვეთი წლის 29 თებერვლის რეჟიმი 2024-02-29-დან 4 წლით გადადის 2028-02-29-ზე.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // არამართებული გამოთქმები და ზღვარს მიღმა მყოფი დროის ზონები აბრუნებს სტრუქტურირებულ შეცდომებს.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ინტერფეისის აღწერა

- `CronExpr::parse`: ანალიზის 5-ველური, 6-ველური ან სტანდარტული მაკრო-ალტერნატივის cron-გამოთქმის.
- `CronExpr::next_fire_sec`: საბაზო Unix წამების დროის მონაცემისა და დროის ზონის ოფსეტის (`[-43200, 50400]` წამი) საფუძველზე გამოთვლის საბაზო დროზე ზუსტად მეტს, შემდეგ გაშვების დროის მონაცემს.
- `Error` და `Result`: მოიცავს გამოთქმის სინტაქსის ან ველის ზღვარგარეთ მდებარეობის შეცდომას `InvalidExpr` და დროის ზონის ოფსეტის ზღვარგარეთ მდებარეობის შეცდომას `InvalidTz`.

## დამოკიდებულებები

- [thiserror](https://crates.io/crates/thiserror)
