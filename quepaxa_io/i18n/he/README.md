# quepaxa_io

מנוע קונסנזוס חד-סיבובי ללא מנהלי I/O לקבוצת עדים של QuePaxa.

באמצעות קלט אירועים ופלט פעולות המערכת מפרידה בין שכבת הרשת לשכבת האחסון; הצומת המועדף מאשר סליל בסיבוב אחד כשאין התנגשויות, וחוזר אוטומטית להתכנסות רב-סיבובית המבוססת על סדר עדיפויות אקראי במקרה של תחרות בין צומות או שחזור חלוקה, ותומכת בהשגת פעימות לב ובתקנת צילומי מסך מדוקים.

## דוגמת שימוש

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // אתחול מכונות מצב העותק לכל צומת בקבוצת העדים.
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

  // הצומת המועדף מאשר שתי פקודות ברצף דרך מסלול מהיר חד-סיבובי.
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

  // יצירת צילום מסך מדוק של סלילים שאושרו וניקוי יומני היסטוריה.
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

## תיאור הממשק

- `Replica`: מכונת מצב עותק ללא I/O לקבוצת עדים; מעבדת `Input` באמצעות `step` ומחזירה רשימת `Action`, ומקצרת סלילים שאושרו באמצעות `compact_through`.
- `ConsensusCfg` ו-`Snapshot`: פרמטרי תצורה של קבוצת העדים ומבנה תיאור צילום המסך המשמש לצומות שנשארו מאחור.
- `Input` ו-`Action`: אירועי קלט חיצוניים (מעטפות רשת, דקיקה של שעון לוגי, הצעה מקומית, התקנת צילום מסך) וצדדים שליליים הממתינים לביצוע (שליחת חבילות, אישור לפי סדר, בקשת צילום מסך).
- `Envelope` ו-`Msg`: הודעות המתחלפות בין צומות — בקשת רישום, תגובת רישום, הודעת החלטה, הודעות השלמה ופעימות לב.
- `SlotProposer`, `Register` ו-`Summary`: מימוש מכונת מצב להצעת סליל יחיד ורשמת תקציר טווח.
- `Slot`, `Step`, `ValueKey`, `Proposal` ו-`PriorityRng`: סליל יומן, מספר צעד לוגי, מזהה ערך גלובלי, הצעות הממוינות לפי עדיפות ומחולל מספרים אקראיים דטרמיניסטי.
- `ConsensusErr` ו-`ConsensusResult`: הגדרות שגיאות הכוללות אימות תצורה, קבוצת חברים, מגבלת עומס, צילום מסך תפוג ודחיסה שאינה מאושרת.

## תלויות

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
