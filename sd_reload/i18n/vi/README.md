# sd_reload

Thư viện thuần Rust xử lý thông báo systemd, kích hoạt socket, bắt tín hiệu, thoát tác vụ mượt mà và thay thế nóng tại chỗ.

Không phụ thuộc C `libsystemd`, tương thích chế độ vận hành `Type=notify` và `ExecReload=kill -HUP $MAINPID`, cho phép dịch vụ thay thế nguyên tử tệp nhị phân tại `/opt/bin` rồi an toàn thoát các yêu cầu đang xử lý và chuyển ngay tại chỗ sang phiên bản mới mà không làm mất `$MAINPID`.

## Tính năng

- Đặc tính trừu tượng đa nền tảng: `GracefulReload` đóng gói thống nhất tín hiệu, thông báo trạng thái, descriptor lắng nghe và thay thế nóng tại chỗ; Linux sử dụng `LinuxReload`, các nền tảng khác mặc định dùng `WarnReload` để xuất cảnh báo và bỏ qua, sau này có thể kết nối thêm các triển khai mới theo nhu cầu.
- `sd_notify` thuần Rust: hỗ trợ đường dẫn thông thường và socket trừu tượng Linux (tiền tố `@`), khi chưa thiết lập `NOTIFY_SOCKET` sẽ trả về `Ok(false)` một cách im lặng.
- Thông báo trạng thái đầy đủ: cung cấp `notify_ready`, `notify_reloading` (bao gồm `MONOTONIC_USEC`), `notify_stopping`, `notify_status` và `notify_watchdog`.
- Phân tích kích hoạt socket: xác minh `LISTEN_PID` và phân tích `LISTEN_FDS` cùng `LISTEN_FDNAMES`.
- Bắt tín hiệu an toàn bất đồng bộ: bắt `SIGHUP` (tải lại) và `SIGTERM`/`SIGINT` (ngừng hoạt động), ưu tiên tắt máy cao hơn tải lại.
- Cổng kiểm soát thoát tác vụ mượt mà: `DrainGate` từ chối các tác vụ mới sau khi bắt đầu thoát, chờ tất cả `DrainGuard` được giải phóng hoặc trả về khi hết thời gian chờ; cung cấp các phương thức điều phối `reload_with_drain` và `shutdown_with_drain`.
- Thay thế nóng tại chỗ: `reexec` sử dụng `execve` trên Unix để tải tệp nhị phân mới ngay tại chỗ và giữ nguyên PID của tiến trình, khi thất bại sẽ tự động khôi phục cổng kiểm soát và báo cáo trạng thái sẵn sàng.

## Giao diện

- `GracefulReload`, `LinuxReload` (chỉ Linux), `WarnReload`, `PlatformReload`, `platform()`: đặc tính khởi động lại mượt mà đa nền tảng và thực thể mặc định.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: gửi các thông điệp thông báo systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: phân tích các descriptor lắng nghe được kế thừa.
- `install()`, `poll()`, `take()`, `clear()`: đăng ký và tiêu thụ `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: kiểm soát việc chấp nhận tác vụ mới và chờ thoát tác vụ.
- `reexec(bin_path, arg_li)`: xác minh tệp đích tồn tại rồi thực thi tệp nhị phân mới ngay tại chỗ.

## Ví dụ sử dụng

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Lấy triển khai khởi động lại mượt mà cho nền tảng hiện tại (Linux bật systemd, các nền tảng khác lùi về chế độ cảnh báo)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Thực hiện tải lại mượt mà hoặc thoát tác vụ khi tắt máy theo tín hiệu
  if let Some(sig) = reload.take_signal() {
    match sig {
      Signal::Reload => {
        let _ = reload.reload_with_drain(
          &gate,
          Duration::from_secs(5),
          Path::new("/opt/bin/app"),
          &[],
          || Ok(()),
        );
      }
      Signal::Shutdown => {
        reload.shutdown_with_drain(&gate, Duration::from_secs(5))?;
      }
    }
  }
  Ok(())
}
```
