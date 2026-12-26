# quepaxa_io

无 IO 驱动的 QuePaxa 见证组单轮共识引擎。

通过事件输入与动作输出解耦网络和存储层，首选主节点在无冲突时一轮提交槽位，节点竞争或分区恢复时自动回退至多轮随机优先级收敛，并支持心跳追赶、预写持久化动作、带校验和的快照压缩安装与显式状态恢复。

## 使用示例

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, PersistMode, PersistRecord, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());
  let mut disk_map: HashMap<NodeId, Vec<PersistRecord>> = HashMap::with_capacity(member_li.len());

  for &id in &member_li {
    let cfg = ConsensusCfg {
      self_id: id,
      member_li: member_li.clone(),
      retransmit_tick: 2,
      heartbeat_tick: 4,
      max_payload_byte: 4096,
    };
    replica_map.insert(id, Replica::new(cfg)?);
    disk_map.insert(id, Vec::new());
  }

  let leader = NodeId(1);
  let mut queue: VecDeque<Envelope> = VecDeque::new();
  let mut commit_li: Vec<(NodeId, Slot, Vec<u8>)> = Vec::new();
  let mut ack_li = Vec::new();

  // 首选主节点通过单轮快速路径连续提交两条命令。
  for cmd in [b"set:alpha=1".as_slice(), b"set:beta=2".as_slice()] {
    if let (Some(rep), Some(disk)) = (replica_map.get_mut(&leader), disk_map.get_mut(&leader)) {
      for act in rep.step(Input::Propose {
        payload: cmd.to_vec(),
      })? {
        match act {
          Action::Persist {
            id,
            mode,
            records,
            then,
          } => {
            match mode {
              PersistMode::Append => disk.extend(records),
              PersistMode::Replace => *disk = records,
            }
            queue.extend(then);
            ack_li.push((leader, id));
          }
          Action::Send(env) => queue.push_back(env),
          Action::Commit { slot, payload, .. } => commit_li.push((leader, slot, payload)),
          Action::NeedSnapshot { .. } => {}
        }
      }
    }

    while !ack_li.is_empty() || !queue.is_empty() {
      for (node, pid) in ack_li.drain(..) {
        if let Some(rep) = replica_map.get_mut(&node) {
          let _ = rep.step(Input::Persisted(pid))?;
        }
      }
      if let Some(env) = queue.pop_front() {
        let target = env.to;
        if let (Some(rep), Some(disk)) = (replica_map.get_mut(&target), disk_map.get_mut(&target)) {
          for act in rep.step(Input::Msg(env))? {
            match act {
              Action::Persist {
                id,
                mode,
                records,
                then,
              } => {
                match mode {
                  PersistMode::Append => disk.extend(records),
                  PersistMode::Replace => *disk = records,
                }
                queue.extend(then);
                ack_li.push((target, id));
              }
              Action::Send(next) => queue.push_back(next),
              Action::Commit { slot, payload, .. } => commit_li.push((target, slot, payload)),
              Action::NeedSnapshot { .. } => {}
            }
          }
        }
      }
    }
  }

  // 生成带 Castagnoli CRC32C 校验和的已提交槽位快照与原子替换动作。
  if let (Some(rep), Some(disk)) = (replica_map.get_mut(&leader), disk_map.get_mut(&leader)) {
    let (snap, action) = rep.compact_through(Slot(1), b"state-v2".to_vec())?;
    if let Action::Persist { mode: PersistMode::Replace, records, .. } = action {
      *disk = records;
    }
    println!(
      "leader fast_path={} committed={:?} snap_through={:?} crc32={:#x} total_commit={}",
      rep.fast_path_count(),
      rep.committed_slot(),
      snap.through_slot,
      snap.crc32,
      commit_li.len()
    );
  }

  Ok(())
}
```

## 接口说明

- `Replica`：无 IO 见证组副本状态机，通过 `step` 处理 `Input` 并返回 `Action` 列表，通过 `compact_through` 生成校验快照与原子替换动作，通过 `recover` 从持久化记录与显式时钟恢复状态，通过 `export_checkpoint` 导出完整检查点。
- `ConsensusCfg` 与 `Snapshot`：见证组配置参数及带 Castagnoli CRC32C 校验和的快照结构（`Snapshot::new`、`Snapshot::verify`、`crc32`、`crc32_slices` 现均计算 Castagnoli CRC32C）。
- `PersistId`、`PersistMode` 与 `PersistRecord`：预写持久化令牌、追加或原子替换模式以及可重放的持久化记录（寄存器、决议、提交水位、序列水位、快照、检查点元信息）。
- `Input` 与 `Action`：外部输入事件（网络信封、逻辑时钟滴答、本地提案、快照安装、持久化完成确认）与待执行副作用（预写持久化后发包、立即发包、按序提交、请求快照）。
- `Envelope` 与 `Msg`：节点间交换的记录请求、记录应答、决议通知、追赶与心跳消息。
- `SlotProposer`、`Register` 与 `Summary`：单槽位提议状态机与区间摘要记录器实现。
- `Slot`、`Step`、`ValueKey`、`Proposal` 与 `PriorityRng`：日志槽位、逻辑步号、全局值标识、按优先级排序的提案及确定性随机数生成器。
- `ConsensusErr` 与 `ConsensusResult`：配置校验、成员集合、负载上限、过期快照、未提交压缩、快照校验失败与成员不匹配等错误定义。

## 依赖

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
