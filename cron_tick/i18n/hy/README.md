# cron_tick

Մաքուր Rust-ով իրականացված 5 դաշտային և 6 դաշտային գրիգորյան օրացույցի cron արտահայտությունների վերլուծման և հաջորդ գործարկման ժամանակի հաշվարկման գրադարան։

Հիմնված է ճշգրիտ գրիգորյան օրացույցային թվաբանության և բիթային դիմակների որոնման իրականացման վրա՝ չկախված արտաքին ժամանակային գրադարաններից և տվյալների բազայի բաղադրիչներից։ Աջակցում է ստանդարտ 5 դաշտային (րոպե, ժամ, օր, ամիս, շաբաթվա օր), 6 դաշտային (վայրկյան, րոպե, ժամ, օր, ամիս, շաբաթվա օր), մակրո այլանուններին (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), ցանկերին, միջակայքերին, քայլերին և դրական/բացասական ժամային գոտու շեղումներին։

## Օգտագործման օրինակ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Վերլուծել 5 դաշտային աշխատանքային օրերի ժամանակացույցի արտահայտությունը (երկուշաբթիից ուրբաթ 09:30)։
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (հինգշաբթի)։
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Վերլուծել վայրկյան դաշտով 6 դաշտային արտահայտությունը և ստանդարտ մակրո այլանունները։
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Նահանջ տարվա փետրվարի 29-ի պլանը 2024-02-29-ից 4 տարի անց թռիչք է կատարում դեպի 2028-02-29։
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Անվավեր արտահայտությունները և սահմանազանց ժամային գոտիները վերադարձնում են կառուցվածքավորված սխալ։
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Ինտերֆեյսի նկարագրություն

- `CronExpr::parse`: վերլուծում է 5 դաշտային, 6 դաշտային կամ ստանդարտ մակրո այլանուն cron արտահայտությունը։
- `CronExpr::next_fire_sec`: հիմնվելով բազային Unix վայրկյանային ժամանակի դրոշմի և ժամային գոտու շեղման (`[-43200, 50400]` վայրկյան) վրա՝ հաշվարկում է հաջորդ գործարկման ժամանակի դրոշմը, որը խիստ մեծ է բազային ժամանակից։
- `Error` և `Result`: ընդգրկում են արտահայտության շարահյուսության կամ դաշտի սահմանազանց սխալը՝ `InvalidExpr`, և ժամային գոտու շեղման սահմանազանց սխալը՝ `InvalidTz`։

## Կախվածություններ

- [thiserror](https://crates.io/crates/thiserror)
