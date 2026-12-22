# quepaxa_io

موتور اجماع یک‌دوره‌ای QuePaxa برای گروه شاهد بدون درایور ورودی/خروجی.

با جداسازی شبکه و لایه ذخیره‌سازی از طریق ورودی‌های رویدادی و خروجی‌های اقدامی، گره ترجیحی در صورت عدم وجود تعارض، اسلات را در یک دور تأیید می‌کند؛ در صورت رقابت گره‌ها یا بازیابی تقسیم‌بندی، به‌طور خودکار به همگرایی چنددوره‌ای با اولویت‌بندی تصادفی بازمی‌گردد و از جبران وضعیت از طریق هارت‌بییت و نصب فشرده‌سازی اسنپ‌شات نیز پشتیبانی می‌کند.

## مثال استفاده

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // ماشین حالت نسخ را برای هر گره گروه شاهد اولیه‌سازی کنید.
  for &id in &member_li {
    let cfg = ConsensusCfg {
      self_id: id,
      member_li: member_li.clone(),
      retransmit_tick: 2,
      heartbeat_tick: 4,
      max_payload_byte: 4096,
    };
    replica_map.insert(id, Replica::new(cfg)?);
  }

  let leader = NodeId(1);
  let mut queue: VecDeque<Envelope> = VecDeque::new();
  let mut commit_li: Vec<(NodeId, Slot, Vec<u8>)> = Vec::new();

  // گره ترجیحی از طریق مسیر سریع یک‌دوره‌ای، دو دستور را پشت سر هم تأیید می‌کند.
  for cmd in [b"set:alpha=1".as_slice(), b"set:beta=2".as_slice()] {
    if let Some(rep) = replica_map.get_mut(&leader) {
      for act in rep.step(Input::Propose {
        payload: cmd.to_vec(),
      })? {
        match act {
          Action::Send(env) => queue.push_back(env),
          Action::Commit { slot, payload, .. } => commit_li.push((leader, slot, payload)),
          Action::NeedSnapshot { .. } => {}
        }
      }
    }

    while let Some(env) = queue.pop_front() {
      let target = env.to;
      if let Some(rep) = replica_map.get_mut(&target) {
        for act in rep.step(Input::Msg(env))? {
          match act {
            Action::Send(next) => queue.push_back(next),
            Action::Commit { slot, payload, .. } => commit_li.push((target, slot, payload)),
            Action::NeedSnapshot { .. } => {}
          }
        }
      }
    }
  }

  // اسنپ‌شات فشرده‌شده‌ای از اسلات‌های تأییدشده ایجاد کنید و لاگ‌های قدیمی را پاکسازی کنید.
  if let Some(rep) = replica_map.get_mut(&leader) {
    let snap = rep.compact_through(Slot(1), b"state-v2".to_vec())?;
    println!(
      "leader fast_path={} committed={:?} snap_through={:?} total_commit={}",
      rep.fast_path_count(),
      rep.committed_slot(),
      snap.through_slot,
      commit_li.len()
    );
  }

  Ok(())
}
```

## توضیحات رابط

- `Replica`: ماشین حالت نسخ گروه شاهد بدون ورودی/خروجی که با استفاده از `step`، `Input` را پردازش کرده و فهرستی از `Action` را برمی‌گرداند؛ همچنین با استفاده از `compact_through` اسلات‌های تأییدشده را قطع می‌کند.
- `ConsensusCfg` و `Snapshot`: پارامترهای پیکربندی گروه شاهد و ساختار توصیف اسنپ‌شات برای جبران وضعیت گره‌های عقب‌مانده.
- `Input` و `Action`: رویدادهای ورودی خارجی (پاکت‌های شبکه، تیک‌های ساعت منطقی، پیشنهادهای محلی و نصب اسنپ‌شات) و پیامدهای جانبی موردنیاز برای اجرا (ارسال بسته، تأیید به‌ترتیب و درخواست اسنپ‌شات).
- `Envelope` و `Msg`: پیام‌های مبادله‌شده میان گره‌ها شامل درخواست‌های ثبت‌شده، پاسخ‌های ثبت‌شده، اطلاعیه‌های تصمیم‌گیری، جبران وضعیت و هارت‌بییت.
- `SlotProposer`، `Register` و `Summary`: ماشین حالت پیشنهاد اسلات و ثبت‌کننده خلاصه‌های بازه‌ای.
- `Slot`، `Step`، `ValueKey`، `Proposal` و `PriorityRng`: اسلات لاگ، شماره گام منطقی، شناسه سراسری مقدار، پیشنهادهای مرتب‌شده بر اساس اولویت و مولد اعداد تصادفی تعیین‌شده.
- `ConsensusErr` و `ConsensusResult`: تعریف خطاها شامل اعتبارسنجی پیکربندی، مجموعه اعضا، سقف بار، اسنپ‌شات منقضی‌شده و فشرده‌سازی‌های تأییدنشده.

## وابستگی‌ها

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
