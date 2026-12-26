# auto_conc

面向多接口、多令牌并发调用的自适应并发调度器，通过 `hio_trait::IoDriver` 抽象运行在 [hio_exec](https://docs.rs/hio_exec) 单核异步执行器上。

上游服务的真实限流阈值往往随时间与密钥配额动态变化，固定并发数要么浪费吞吐，要么反复触发限流。

`auto_conc` 为每个槽位独立从 `1` 开始探测并发上限，根据首字延迟趋势与响应结果平滑调窗，并在限流或永久失效时切换与隔离槽位。

## 使用

`auto_conc` 不启用任何默认特性（`default = []`），仅依赖 `hio_exec`；调用方提供任意 `hio_trait::IoDriver` 实现即可通过 `Executor::try_block_on` 驱动调度器（完整可运行示例见 `examples/sim.rs`）。

```rust
use std::{rc::Rc, time::Duration};

use auto_conc::{Acquire, DEFAULT_MAX, Hub, Outcome, Prio, SlotSet};
use hio_exec::Executor;
use hio_trait::{IoDriver, IoResult};

fn run_demo<D: IoDriver>(driver: Rc<D>) -> IoResult<()> {
  Executor::new(driver).try_block_on(async {
    let hub = Hub::new(2, DEFAULT_MAX);
    let mut avoid = SlotSet::new(2);

    // 默认以 New 优先级申请首个健康槽位
    if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
      let slot = lease.slot();
      // 在收到首块响应数据时喂入 TTFT
      lease.on_first_byte(Duration::from_millis(120));
      // 模拟该槽位返回 429 并获取建议冷却时长
      let wait = lease.settle(Outcome::Congest {
        severity: 1.0,
        retry_after: Some(Duration::from_millis(50)),
        tok: 0,
      });
      avoid.set(slot);
      println!("slot {slot} backed off, cool={wait:?}");
    }

    // 重试时避开处于冷却的槽位，立即选中其余槽位
    if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
      let slot = lease.slot();
      lease.on_first_byte(Duration::from_millis(90));
      lease.settle(Outcome::Ok { tok: 420 });
      println!("retry succeeded on slot {slot}");
    }

    let snap = hub.snap();
    println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
  })
}
```

运行示例：

```bash
cargo run -p auto_conc --example sim
```

## 接口

### Hub

多槽位自适应并发调度中心。

- `Hub::new(slot_cnt, max_conc)`：以默认参数、指定槽位数与全局并发上限创建调度器
- `Hub::with_cfg(slot_cnt, cfg)`：使用自定义 `Cfg` 创建调度器
- `acquire(prio, avoid)`：按优先级申请可用槽位租约，跳过 `avoid` 中的槽位，返回 `Acquire`
- `snap()`：返回全局汇总快照 `HubSnap`（当前并发、已进入流数、当前窗口和 `cap`、历史峰值、排队数、存活槽位数、累计词元数）
- `slot_snap(slot)`：返回指定槽位的 `SlotSnap` 快照

### Cfg 与 DEFAULT_MAX

调度器参数配置：

- `DEFAULT_MAX`：默认全局并发上限 `4096`（单槽仍从 `1` 起步探测）
- `max_conc`：全局并发总上限
- `probe_step`：数据已确认且健康时的最小扩窗间隔（默认 `1s`，设为 `0` 则纯按首字到达节奏扩窗）
- `base_cool` / `max_cool`：限流冷却基础与上限时长（默认 `1s` 至 `30s`）
- `pace_gap`：同一槽位连续发包的最小间距（默认 `25ms`）

### Acquire 与 Lease

- `Acquire::Lease(lease)`：获取到的槽位租约；`slot()` 返回槽位下标，`on_first_byte(ttft)` 在收到首条响应数据时刷新延迟基线并解锁快启动扩窗，`settle(outcome)` 结算本次请求并返回冷却提示
- `Acquire::Exhausted`：尚有存活槽位，但已全部被 `avoid` 覆盖
- `Acquire::AllDead`：所有槽位均已永久停用（或槽位数为 `0`）

`Lease` 在未调用 `settle` 前被丢弃时自动按 `Outcome::Abort` 归还配额。

### Outcome

请求结算反馈：

- `Outcome::Ok { tok }`：请求成功并累计词元数
- `Outcome::Congest { severity, retry_after, tok }`：限流、过载或网络抖动，触发窗口回退与冷却
- `Outcome::Abort`：本地取消或非拥塞失败，仅归还槽位不缩窗
- `Outcome::Dead { code }`：认证或配额永久失效（如 HTTP 401–403），永久隔离该槽位

### Prio、Phase 与 SlotSet

- `Prio`：请求队列三级严格优先级，依次为 `Retry`（重试）、`Cont`（续传多轮）与 `New`（新任务）
- `Phase`：槽位拥塞阶段，包括 `Idle`、`Fast`（快启动）、`Probe`、`Cruise`、`Cool`、`Recover` 与 `Dead`
- `SlotSet`：记录单次请求已尝试槽位的紧凑位图，`<= 64` 个槽位全内联无堆分配

## 机制

- 数据驱动快启动：每个槽位由 `Idle` 发出首次请求后进入 `Fast` 阶段，从 `1` 起步，同时最多只保留 `1` 个尚未收到有效数据的在途请求；收到首条响应数据且距上次扩窗不少于 `probe_step`（默认 `1` 秒，可设为 `0`）才加 `1` 并放行下一个并发，直到首次出现拥塞或错误为止
- 在流锚定退避：`Fast` 阶段发生任何瞬时错误或后续出现拥塞均立刻终止快启动并退避；同代际并发报错仅扣减一次窗口，下限锚定到已收到首条响应数据的在流请求数，避免连环雪崩缩窗
- 单发探针恢复：冷却结束后进入 `Recover` 阶段，仅放行 `1` 个未确认请求验证上游恢复，收到首条响应数据后再转入 `Cruise` 解锁全部窗口
- 三级 O(1) 队列与单定时器：使用槽位 slab 与单定时唤醒器，任务取消或超时丢弃 Future 时 O(1) 摘除，无后台泄漏
