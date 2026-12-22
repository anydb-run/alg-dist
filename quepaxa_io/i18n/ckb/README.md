# quepaxa_io

بزوێنەری کۆدەنگی تاک-خولی گرووپی شایەتحاڵی QuePaxa بێ درایڤی IO.

لە ڕێگەی تێدانی ڕووداو و دەرکردنی کردارەوە تۆڕ و چینی هەڵگرتن جیادەکاتەوە؛ نۆدی سەرەکی پەسەندکراو کاتێک هیچ پێکدادانێک نییە لە یەک خولدا سلۆت جێگیر دەکات، و کاتێک نۆدەکان ڕکابەری دەکەن یان پارتیشن سەرلەنوێ دەبێتەوە بە شێوەیەکی خۆکار دەگەڕێتەوە بۆ کۆدەنگی فرەخولی بە پێشەنگی هەڵکەوتوو، هەروەها پشتگیری لە خۆگەیشتن بە لێدانی دڵ و دامەزراندنی پاشکەوتی پەستێنراو دەکات.

## نموونەی بەکارهێنان

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // بۆ هەر نۆدێکی گرووپی شایەتحاڵی میکانیزمی دۆخی کۆپی ساز دەکات.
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

  // نۆدی سەرەکی پەسەندکراو لە ڕێگەی ڕێڕەوی خێرای تاک-خولەوە دوو فەرمان بە یەکەوە جێگیر دەکات.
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

  // پاشکەوتی پەستێنراو بۆ سلۆتە جێگیرکراوەکان دروست دەکات و لۆگی مێژوویی پاک دەکاتەوە.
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

## ڕوونکردنەوەی ئینتەرفەیس

- `Replica`: دۆخی مەکینەی کۆپی گروپی شایەتحاڵ بێ IO، بە `step` `Input` پڕۆسێس دەکات و لیستی `Action` دەگەڕێنێتەوە، بە `compact_through` سلۆتە کۆمیتکراوەکان کورت دەکاتەوە.
- `ConsensusCfg` و `Snapshot`: پارامەتری ڕێکخستنی گروپی شایەتحاڵ و پێکهاتەی وەسفی سناپشۆت بۆ گەیشتنەوەی گرێدەری دواکەوتوو.
- `Input` و `Action`: ڕووداوەکانی تێدانی دەرەکی (ئەنڤەلۆپی تۆڕ، تیکی کاتژمێری لۆژیکی، پێشنیاری ناوخۆیی، دامەزراندنی سناپشۆت) و کاریگەرییە لاوەکییەکانی چاوەڕوانی جێبەجێکردن (ناردنی پاکێج، کۆمیتکردن بە ڕیز، داواکردنی سناپشۆت).
- `Envelope` و `Msg`: داواکاری تۆمار، وەڵامی تۆمار، ئاگاداری بڕیار، و نامەی گەیشتنەوە و لێدانی دڵ کە لە نێوان گرێدەرەکان ئاڵوگۆڕ دەکرێن.
- `SlotProposer`، `Register` و `Summary`: جێبەجێکردنی دۆخی مەکینەی پێشنیاری یەک سلۆت و تۆمارکەری کورتەی مەودا.
- `Slot`، `Step`، `ValueKey`، `Proposal` و `PriorityRng`: سلۆتی لۆگ، ژمارەی هەنگاوی لۆژیکی، ناسێنەری بەهای گشتی، پێشنیارەکانی ڕیزکراو بەپێی پێشینە، و دروستکەری ژمارەی هەڵبەزێکی دیاریکراو.
- `ConsensusErr` و `ConsensusResult`: پێناسەی هەڵەکان وەک پشکنینی ڕێکخستن، کۆمەڵەی ئەندامان، سنووری بار، سناپشۆتی بەسەرچوو و کورتکردنەوەی کۆمیتنەکراو.

## پێویستییەکان

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
