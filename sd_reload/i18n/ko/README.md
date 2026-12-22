# sd_reload

순수 Rust로 구현된 systemd 알림, 소켓 활성화, 신호 캡처, graceful drain 및 인플레이스 핫스왑 라이브러리.

`libsystemd` C 종속성 제로, `Type=notify` 및 `ExecReload=kill -HUP $MAINPID` 운영 모드에 대응하여 서비스가 `/opt/bin`에서 바이너리를 원자적으로 교체한 후 `$MAINPID`를 유지하면서 인플라이트 요청을 안전하게 drain하고 인플레이스로 새 이미지를 전환할 수 있게 한다.

## 기능

- 크로스플랫폼 추상 트레이트: `GracefulReload`가 신호, 상태 알림, 리스닝 디스크립터 및 인플레이스 핫스왑을 통합 캡슐화; Linux는 `LinuxReload`를 사용하고, 기타 플랫폼은 기본적으로 `WarnReload`를 이용해 경고를 출력한 뒤 건너뛴다. 필요에 따라 새 구현을 추가 연결할 수 있다.
- 순수 Rust `sd_notify`: 일반 경로와 Linux 추상 소켓(`@` 접두사)을 지원하며, `NOTIFY_SOCKET`이 설정되지 않으면 조용히 `Ok(false)`를 반환한다.
- 완벽한 상태 알림: `notify_ready`, `notify_reloading`(`MONOTONIC_USEC` 포함), `notify_stopping`, `notify_status`, `notify_watchdog`를 제공한다.
- 소켓 활성화 파싱: `LISTEN_PID`를 검증하고 `LISTEN_FDS` 및 `LISTEN_FDNAMES`를 파싱한다.
- 비동기 신호 안전 캡처: `SIGHUP`(재로드)와 `SIGTERM`/`SIGINT`(종료)를 캡처하며, 종료 우선순위가 재로드보다 높다.
- graceful drain 게이팅: `DrainGate`는 drain 후의 새 작업을 거부하고, 모든 `DrainGuard`가 해제될 때까지 대기하거나 타임아웃을 반환; `reload_with_drain` 및 `shutdown_with_drain` 오케스트레이션 메서드를 제공한다.
- 인플레이스 핫스왑: `reexec`는 Unix에서 `execve`를 통해 새 바이너리를 인플레이스로 로드하고 프로세스 PID를 유지하며, 실패 시 게이팅을 자동으로 복원하고 준비 완료 상태를 보고한다.

## 인터페이스

- `GracefulReload`, `LinuxReload`(Linux 전용), `WarnReload`, `PlatformReload`, `platform()`: 크로스플랫폼 graceful 리로드 트레이트와 기본 인스턴스.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd 알림 메시지를 전송한다.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: 상속된 리스닝 디스크립터를 파싱한다.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown`의 등록과 소비를 처리한다.
- `DrainGate`, `DrainGuard`: 새 작업 허용과 drain 대기를 제어한다.
- `reexec(bin_path, arg_li)`: 대상 파일 존재를 확인한 후 새 바이너리를 인플레이스로 실행한다.

## 사용 예시

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // 현재 플랫폼의 graceful 리로드 구현을 가져온다 (Linux에서 systemd 활성화, 기타 플랫폼은 경고 후 폴백)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // 신호에 따라 graceful 재로드 또는 종료 drain을 실행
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
