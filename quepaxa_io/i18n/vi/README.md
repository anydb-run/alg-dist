# quepaxa_io

Trình đồng thuận một vòng QuePaxa cho nhóm chứng kiến, không dùng trình điều khiển IO.

Tách rời lớp mạng và lớp lưu trữ thông qua đầu vào sự kiện và đầu ra hành động; nút chính ưu tiên gửi slot trong một vòng khi không có xung đột, tự động chuyển về hội tụ đa vòng với độ ưu tiên ngẫu nhiên khi các nút cạnh tranh hoặc phân vùng được khôi phục, đồng thời hỗ trợ bắt kịp heartbeat và cài đặt snapshot nén.

## Ví dụ sử dụng

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Khởi tạo máy trạng thái bản sao cho từng nút trong nhóm chứng kiến.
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

  // Nút chính ưu tiên liên tiếp gửi hai lệnh thông qua đường dẫn nhanh một vòng.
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

  // Tạo snapshot nén cho các slot đã được gửi và dọn dẹp nhật ký lịch sử.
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

## Mô tả giao diện

- `Replica`: Máy trạng thái bản sao của nhóm chứng kiến không IO, xử lý `Input` qua `step` và trả về danh sách `Action`, cắt ngắn các slot đã gửi qua `compact_through`.
- `ConsensusCfg` và `Snapshot`: Cấu hình tham số của nhóm chứng kiến và cấu trúc mô tả snapshot dùng để bắt kịp cho các nút tụt hậu.
- `Input` và `Action`: Các sự kiện đầu vào bên ngoài (phong bì mạng, nhịp đồng hồ logic, đề xuất cục bộ, cài đặt snapshot) và các tác dụng phụ cần thực thi (gửi gói, gửi theo thứ tự, yêu cầu snapshot).
- `Envelope` và `Msg`: Các thông điệp trao đổi giữa các nút bao gồm yêu cầu ghi nhận, phản hồi ghi nhận, thông báo quyết định, bắt kịp và heartbeat.
- `SlotProposer`, `Register` và `Summary`: Máy trạng thái đề xuất cho một slot và trình ghi tóm tắt theo khoảng.
- `Slot`, `Step`, `ValueKey`, `Proposal` và `PriorityRng`: Slot nhật ký, số bước logic, định danh giá trị toàn cục, các đề xuất sắp xếp theo độ ưu tiên và trình tạo số ngẫu nhiên tất định.
- `ConsensusErr` và `ConsensusResult`: Các định nghĩa lỗi bao gồm kiểm tra cấu hình, tập hợp thành viên, giới hạn tải, snapshot hết hạn và nén chưa được gửi.

## Phụ thuộc

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
