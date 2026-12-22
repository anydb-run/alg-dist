# auto_conc

Trình điều phối đồng thời thích ứng dành cho các cuộc gọi đồng thời trên nhiều giao diện, nhiều token, chạy trên runtime bất đồng bộ đơn nhân [hio](https://docs.rs/hio).

Ngưỡng giới hạn tần suất thực tế của dịch vụ thượng nguồn thường thay đổi động theo thời gian và hạn ngạch khóa; số lượng đồng thời cố định hoặc lãng phí thông lượng, hoặc liên tục kích hoạt giới hạn tần suất.

`auto_conc` thăm dò giới hạn đồng thời cho từng slot một cách độc lập, bắt đầu từ `1`, điều chỉnh cửa sổ một cách mượt mà dựa trên xu hướng độ trễ byte đầu tiên và kết quả phản hồi, đồng thời chuyển đổi và cô lập slot khi bị giới hạn tần suất hoặc vô hiệu vĩnh viễn.

## Sử dụng

Linux mặc định bật `hio/uring`. Sau khi ứng dụng đồng thời bật `hio/epoll`, nếu kernel hoặc container vô hiệu hóa `io_uring`, lúc chạy sẽ tự động chuyển về `epoll`. Khi chỉ dùng `epoll`, ứng dụng cần tắt các tính năng mặc định của thư viện này và của `hio`, đồng thời bật `hio/epoll`.

```rust
//! Bản demo lập lịch một slot thích ứng: lấy lease, báo cáo thời gian byte đầu tiên, xử lý làm mát giới hạn tần suất và đọc snapshot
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

  // Yêu cầu slot khả dụng đầu tiên với độ ưu tiên New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Báo cáo kịp thời thời gian byte đầu tiên khi nhận được dữ liệu phản hồi hợp lệ đầu tiên
    lease.on_first_byte(Duration::from_millis(120));
    // Mô phỏng slot này kích hoạt giới hạn tần suất 429 và lấy thời gian làm mát được đề xuất
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Khi thử lại, bỏ qua slot đã làm mát, lập tức điều phối sang một slot khỏe mạnh khác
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

Chạy ví dụ:

```bash
cargo run -p auto_conc --example sim
```

## Giao diện

### Hub

Trung tâm lập lịch đồng thời thích ứng đa slot.

- `Hub::new(slot_cnt, max_conc)`: Tạo bộ lập lịch với tham số mặc định, số lượng slot chỉ định và giới hạn đồng thời toàn cục
- `Hub::with_cfg(slot_cnt, cfg)`: Tạo bộ lập lịch bằng `Cfg` tùy chỉnh
- `acquire(prio, avoid)`: Yêu cầu lease slot khả dụng theo độ ưu tiên, bỏ qua các slot trong `avoid`, trả về `Acquire`
- `snap()`: Trả về snapshot tổng hợp toàn cục `HubSnap` (đồng thời hiện tại, số luồng đã vào, cửa sổ hiện tại và `cap`, đỉnh lịch sử, số hàng đợi, số slot còn sống, số token tích lũy)
- `slot_snap(slot)`: Trả về snapshot `SlotSnap` của slot được chỉ định

### Cfg và DEFAULT_MAX

Cấu hình tham số bộ lập lịch:

- `DEFAULT_MAX`: Giới hạn đồng thời toàn cục mặc định `4096` (slot đơn vẫn thăm dò bắt đầu từ `1`)
- `max_conc`: Tổng giới hạn đồng thời toàn cục
- `probe_step`: khoảng giãn cách mở rộng cửa sổ tối thiểu khi dữ liệu đã được xác nhận và ở trạng thái khỏe mạnh (mặc định `1s`, đặt thành `0` thì chỉ mở rộng cửa sổ thuần theo nhịp đến của byte đầu tiên)
- `base_cool` / `max_cool`: Thời gian làm mát cơ bản và tối đa khi bị giới hạn tần suất (mặc định `1s` đến `30s`)
- `pace_gap`: Khoảng cách tối thiểu giữa các lần gửi liên tiếp trên cùng một slot (mặc định `25ms`)

### Acquire và Lease

- `Acquire::Lease(lease)`: hợp đồng thuê slot đã lấy được; `slot()` trả về chỉ số slot, `on_first_byte(ttft)` làm mới đường cơ sở độ trễ và mở khóa mở rộng cửa sổ khởi động nhanh khi nhận được dữ liệu phản hồi đầu tiên, `settle(outcome)` quyết toán yêu cầu này và trả về gợi ý thời gian nguội
- `Acquire::Exhausted`: Vẫn còn slot sống, nhưng tất cả đều đã bị `avoid` bao phủ
- `Acquire::AllDead`: Tất cả slot đều đã bị vô hiệu vĩnh viễn (hoặc số slot là `0`)

`Lease` tự động hoàn trả hạn ngạch theo `Outcome::Abort` khi bị hủy trước khi gọi `settle`.

### Outcome

Phản hồi quyết toán yêu cầu:

- `Outcome::Ok { tok }`: Yêu cầu thành công và tích lũy số token
- `Outcome::Congest { severity, retry_after, tok }`: Giới hạn tần suất, quá tải hoặc mạng chập chờn, kích hoạt thu hồi cửa sổ và làm mát
- `Outcome::Abort`: Hủy cục bộ hoặc thất bại không do tắc nghẽn, chỉ hoàn trả slot mà không thu nhỏ cửa sổ
- `Outcome::Dead { code }`: Xác thực hoặc hạn ngạch vô hiệu vĩnh viễn (ví dụ HTTP 401–403), cô lập vĩnh viễn slot đó

### Prio、Phase và SlotSet

- `Prio`: Ba mức độ ưu tiên nghiêm ngặt của hàng đợi yêu cầu, lần lượt là `Retry` (thử lại), `Cont` (tiếp tục nhiều vòng) và `New` (tác vụ mới)
- `Phase`: giai đoạn tắc nghẽn slot, bao gồm `Idle`, `Fast` (khởi động nhanh), `Probe`, `Cruise`, `Cool`, `Recover` và `Dead`
- `SlotSet`: Bitmap nhỏ gọn ghi lại các slot đã thử trong một yêu cầu, `<= 64` slot được nội tuyến hoàn toàn không cấp phát heap

## Cơ chế

- Khởi động nhanh dựa trên dữ liệu: mỗi slot sau khi gửi yêu cầu đầu tiên từ `Idle` sẽ bước vào giai đoạn `Fast`, bắt đầu từ `1`, đồng thời chỉ giữ tối đa `1` yêu cầu đang trên đường chưa nhận được dữ liệu hợp lệ; chỉ khi nhận được dữ liệu phản hồi đầu tiên và cách lần mở rộng cửa sổ trước đó không ít hơn `probe_step` (mặc định `1` giây, có thể đặt thành `0`) mới tăng thêm `1` và cho phép yêu cầu đồng thời tiếp theo, cho đến khi lần đầu xuất hiện tắc nghẽn hoặc lỗi
- Neo lùi theo luồng đang chạy: bất kỳ lỗi tạm thời nào xảy ra trong giai đoạn `Fast` hoặc tắc nghẽn xuất hiện sau đó đều lập tức chấm dứt khởi động nhanh và lùi lại; lỗi đồng thời trong cùng thế hệ chỉ trừ cửa sổ một lần, giới hạn dưới được neo vào số yêu cầu đang trên luồng đã nhận được dữ liệu phản hồi đầu tiên, tránh thu nhỏ cửa sổ kiểu tuyết lở dây chuyền
- Khôi phục bằng probe đơn phát: sau khi thời gian nguội kết thúc sẽ bước vào giai đoạn `Recover`, chỉ cho phép `1` yêu cầu chưa xác nhận để xác minh upstream đã khôi phục, sau khi nhận được dữ liệu phản hồi đầu tiên mới chuyển sang `Cruise` để mở khóa toàn bộ cửa sổ
- Hàng đợi O(1) ba cấp và một timer đơn: Sử dụng slab slot và bộ đánh thức hẹn giờ đơn, khi tác vụ bị hủy hoặc hết thời gian và hủy Future thì loại bỏ O(1), không rò rỉ nền
