# quepaxa_io

無 IO 驅動程式的 QuePaxa 見證組單輪共識引擎。

透過事件輸入與動作輸出解耦網路與儲存層，首選主節點在無衝突時以單輪提交槽位；節點競爭或分區恢復時自動回退至多輪隨機優先權收斂，並支援心跳追趕與快照壓縮安裝。

## 使用範例

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // 為見證組各節點初始化副本狀態機。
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

  // 首選主節點透過單輪快速路徑連續提交兩條命令。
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

  // 產生已提交槽位的壓縮快照並清理歷史日誌。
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

## 介面說明

- `Replica`：無 IO 見證組副本狀態機，透過 `step` 處理 `Input` 並傳回 `Action` 清單，透過 `compact_through` 截斷已提交槽位。
- `ConsensusCfg` 與 `Snapshot`：見證組設定參數，以及用於落後節點追趕的快照描述結構。
- `Input` 與 `Action`：外部輸入事件（網路封套、邏輯時鐘滴答、在地提案、快照安裝）與待執行的側邊效應（發包、依序提交、請求快照）。
- `Envelope` 與 `Msg`：節點間交換的記錄請求、記錄回應、決議通知、追趕與心跳訊息。
- `SlotProposer`、`Register` 與 `Summary`：單槽位提案狀態機與區間摘要記錄器實作。
- `Slot`、`Step`、`ValueKey`、`Proposal` 與 `PriorityRng`：日誌槽位、邏輯步號、全域值識別碼、依優先權排序的提案以及確定性隨機數產生器。
- `ConsensusErr` 與 `ConsensusResult`：設定驗證、成員集合、負載上限、過期快照與未提交壓縮等錯誤定義。

## 依賴

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
