# auto_conc

面向多介面、多權杖並行呼叫的自適應並行排程器，運行於 [hio](https://docs.rs/hio) 單核非同步執行階段。

上游服務的真實限流閾值往往隨時間與密鑰配額動態變化，固定並發數要嘛浪費吞吐量，要嘛反覆觸發限流。

`auto_conc` 為每個槽位獨立從 `1` 開始探測並發上限，根據首字延遲趨勢與回應結果平滑調視窗，並在限流或永久失效時切換與隔離槽位。

## 使用

Linux 預設啟用 `hio/uring`。應用同時啟用 `hio/epoll` 後，若核心或容器停用 `io_uring`，執行時會自動回退至 `epoll`。僅使用 `epoll` 時，應用需關閉本庫和 `hio` 的預設功能，並啟用 `hio/epoll`。

```rust
//! 自適應單槽位排程示範：取得租約、回報首字節耗時、處理限流冷卻與讀取快照
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // 以 New 優先級申請首個可用槽位
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // 在收到首個有效回應資料時及時上報首字節耗時
    lease.on_first_byte(Duration::from_millis(120));
    // 模擬該槽位觸發 429 限流並取得冷卻建議時長
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // 重試時跳過已冷卻槽位，立即排程到另一健康槽位
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

執行範例：

```bash
cargo run -p auto_conc --example sim
```

## 介面

### Hub

多槽位自適應並發排程中心。

- `Hub::new(slot_cnt, max_conc)`：以預設參數、指定槽位數與全域並發上限建立排程器
- `Hub::with_cfg(slot_cnt, cfg)`：使用自訂 `Cfg` 建立排程器
- `acquire(prio, avoid)`：依優先級申請可用槽位租約，跳過 `avoid` 中的槽位，回傳 `Acquire`
- `snap()`：回傳全域彙總快照 `HubSnap`（目前並發、已進入流數、目前視窗和 `cap`、歷史峰值、排隊數、存活槽位數、累計詞元數）
- `slot_snap(slot)`：回傳指定槽位的 `SlotSnap` 快照

### Cfg 與 DEFAULT_MAX

排程器參數設定：

- `DEFAULT_MAX`：預設全域並發上限 `4096`（單槽仍從 `1` 起步探測）
- `max_conc`：全域並發總上限
- `probe_step`：資料已確認且健康時的最小擴窗間隔（預設 `1s`，設為 `0` 則純按首字到達節奏擴窗）
- `base_cool` / `max_cool`：限流冷卻基礎與上限時長（預設 `1s` 至 `30s`）
- `pace_gap`：同一槽位連續發包的最小間距（預設 `25ms`）

### Acquire 與 Lease

- `Acquire::Lease(lease)`：取得的槽位租約；`slot()` 返回槽位索引，`on_first_byte(ttft)` 在收到首條回應資料時更新延遲基線並解鎖快啟動擴窗，`settle(outcome)` 結算本次請求並返回冷卻提示
- `Acquire::Exhausted`：尚有存活槽位，但已全部被 `avoid` 覆蓋
- `Acquire::AllDead`：所有槽位均已永久停用（或槽位數為 `0`）

`Lease` 在未呼叫 `settle` 前被丟棄時自動依 `Outcome::Abort` 歸還配額。

### Outcome

請求結算回報：

- `Outcome::Ok { tok }`：請求成功並累計詞元數
- `Outcome::Congest { severity, retry_after, tok }`：限流、過載或網路抖動，觸發視窗回退與冷卻
- `Outcome::Abort`：本地取消或非擁塞失敗，僅歸還槽位不縮視窗
- `Outcome::Dead { code }`：認證或配額永久失效（如 HTTP 401–403），永久隔離該槽位

### Prio、Phase 與 SlotSet

- `Prio`：請求佇列三級嚴格優先級，依序為 `Retry`（重試）、`Cont`（續傳多輪）與 `New`（新任務）
- `Phase`：槽位壅塞階段，包括 `Idle`、`Fast`（快啟動）、`Probe`、`Cruise`、`Cool`、`Recover` 與 `Dead`
- `SlotSet`：記錄單次請求已嘗試槽位的緊湊位圖，`<= 64` 個槽位全內聯無堆分配

## 機制

- 資料驅動快啟動：每個槽位由 `Idle` 發出首次請求後進入 `Fast` 階段，從 `1` 起步，同時最多只保留 `1` 個尚未收到有效資料的在途請求；收到首條回應資料且距上次擴窗不少於 `probe_step`（預設 `1` 秒，可設為 `0`）才加 `1` 並放行下一個並發，直到首次出現擁塞或錯誤為止
- 在流錨定退避：`Fast` 階段發生任何瞬時錯誤或後續出現擁塞均立刻終止快啟動並退避；同世代並發報錯僅扣減一次窗口，下限錨定到已收到首條回應資料的在流請求數，避免連環雪崩縮窗
- 單發探針恢復：冷卻結束後進入 `Recover` 階段，僅放行 `1` 個未確認請求驗證上游恢復，收到首條回應資料後再轉入 `Cruise` 解鎖全部窗口
- 三級 O(1) 佇列與單計時器：使用槽位 slab 與單定時喚醒器，任務取消或逾時丟棄 Future 時 O(1) 摘除，無背景洩漏
