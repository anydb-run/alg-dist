# quepaxa_io

IO ドライバを必要としない QuePaxa 証人グループ単ラウンドコンセンサスエンジン。

イベント入力とアクション出力によりネットワーク層とストレージ層を解結合します。プライマリノードは競合がない場合に 1 ラウンドでスロットをコミットし、ノード競合やパーティション復旧時には自動的に複数ラウンドのランダム優先度収束へフォールバックします。また、ハートビート追従とスナップショット圧縮インストールに対応します。

## 使用例

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // 証人グループの各ノードでレプリカ状態マシンを初期化します。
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

  // プライマリノードが単ラウンド・ファストパスを介して 2 つのコマンドを連続コミットします。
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

  // コミット済みスロットの圧縮スナップショットを生成し、履歴ログをクリーンアップします。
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

## インターフェース説明

- `Replica`：IO を必要としない証人グループのレプリカ状態マシン。`step` で `Input` を処理し `Action` リストを返し、`compact_through` でコミット済みスロットを切り詰めます。
- `ConsensusCfg` と `Snapshot`：証人グループの設定パラメータ、および遅延ノードの追従に用いるスナップショット記述構造。
- `Input` と `Action`：外部入力イベント（ネットワークエンベロープ、ロジッククロックティック、ローカル提案、スナップショットインストール）と実行すべき副作用（パケット送信、順序コミット、スナップショット要求）。
- `Envelope` と `Msg`：ノード間で交換される記録リクエスト、記録レスポンス、決議通知、追従・ハートビートメッセージ。
- `SlotProposer`、`Register` と `Summary`：単一スロット提案状態マシンと区間サマリー記録器の実装。
- `Slot`、`Step`、`ValueKey`、`Proposal` と `PriorityRng`：ログスロット、ロジックステップ番号、グローバル値識別子、優先度順に並べられた提案、決定論的乱数生成器。
- `ConsensusErr` と `ConsensusResult`：設定検証、メンバー集合、ペイロード上限、期限切れスナップショット、未コミット圧縮などに関するエラー定義。

## 依存

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
