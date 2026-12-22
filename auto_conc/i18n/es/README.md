# auto_conc

Planificador de concurrencia adaptativo destinado a llamadas concurrentes de múltiples interfaces y múltiples tokens, que se ejecuta sobre el runtime asíncrono de un solo núcleo de [hio](https://docs.rs/hio).

El umbral real de limitación de tasa del servicio upstream suele cambiar dinámicamente con el tiempo y la cuota de clave; un número de concurrencia fijo o bien desperdicia rendimiento o bien activa repetidamente la limitación de tasa.

`auto_conc` sondea de forma independiente el límite de concurrencia de cada ranura empezando desde `1`, ajusta suavemente la ventana según la tendencia de la latencia del primer byte y los resultados de respuesta, y cambia y aísla ranuras cuando hay limitación de tasa o invalidez permanente.

## Uso

Linux habilita `hio/uring` por defecto. Si una aplicación también habilita `hio/epoll` y el kernel o el contenedor deshabilitan `io_uring`, en tiempo de ejecución volverá automáticamente a `epoll`. Cuando solo se use `epoll`, la aplicación deberá desactivar las características predeterminadas de esta biblioteca y de `hio`, y habilitar `hio/epoll`.

```rust
//! Demostración de planificación adaptativa de una sola ranura: obtener concesión, reportar tiempo hasta el primer byte, manejar enfriamiento por limitación de tasa y leer instantánea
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

  // Solicitar la primera ranura disponible con prioridad New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Reportar el tiempo hasta el primer byte (TTFB) al recibir el primer dato de respuesta válido
    lease.on_first_byte(Duration::from_millis(120));
    // Simular que la ranura activa la limitación de tasa 429 y obtener la duración sugerida de enfriamiento
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Al reintentar, omitir las ranuras ya enfriadas y programar inmediatamente en otra ranura saludable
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

Ejecutar el ejemplo:

```bash
cargo run -p auto_conc --example sim
```

## Interfaz

### Hub

Centro de planificación de concurrencia adaptativa de múltiples ranuras.

- `Hub::new(slot_cnt, max_conc)`: crea el planificador con parámetros predeterminados, el número de ranuras especificado y el límite de concurrencia global
- `Hub::with_cfg(slot_cnt, cfg)`: crea el planificador usando un `Cfg` personalizado
- `acquire(prio, avoid)`: solicita una concesión de ranura disponible según la prioridad, omite las ranuras en `avoid` y devuelve `Acquire`
- `snap()`: devuelve una instantánea global resumida `HubSnap` (concurrencia actual, número de solicitudes en vuelo, ventana actual y `cap`, pico histórico, número en cola, número de ranuras activas, número acumulado de tokens)
- `slot_snap(slot)`: devuelve la instantánea `SlotSnap` de la ranura especificada

### Cfg y DEFAULT_MAX

Configuración de parámetros del planificador:

- `DEFAULT_MAX`: límite superior de concurrencia global predeterminado `4096` (la ranura individual sigue empezando el sondeo desde `1`)
- `max_conc`: límite total de concurrencia global
- `probe_step`: intervalo mínimo de expansión de ventana cuando los datos están confirmados y el sistema es saludable (por defecto `1s`; si se establece en `0`, la expansión se rige exclusivamente por el ritmo de llegada del primer byte)
- `base_cool` / `max_cool`: duración base y máxima del enfriamiento por limitación de tasa (predeterminado de `1s` a `30s`)
- `pace_gap`: separación mínima entre envíos consecutivos en la misma ranura (predeterminado `25ms`)

### Acquire y Lease

- `Acquire::Lease(lease)`: arrendamiento del slot obtenido; `slot()` devuelve el índice del slot, `on_first_byte(ttft)` actualiza la línea base de latencia y desbloquea la expansión de arranque rápido al recibir el primer dato de respuesta, `settle(outcome)` liquida la solicitud actual y devuelve una indicación de enfriamiento
- `Acquire::Exhausted`: aún hay ranuras activas, pero todas han sido cubiertas por `avoid`
- `Acquire::AllDead`: todas las ranuras están deshabilitadas permanentemente (o el número de ranuras es `0`)

Si se descarta `Lease` antes de llamar a `settle`, la cuota se devuelve automáticamente como `Outcome::Abort`.

### Outcome

Retroalimentación de liquidación de la solicitud:

- `Outcome::Ok { tok }`: la solicitud tiene éxito y acumula el número de tokens
- `Outcome::Congest { severity, retry_after, tok }`: limitación de tasa, sobrecarga o fluctuación de red; activa el retroceso de ventana y el enfriamiento
- `Outcome::Abort`: cancelación local o fallo no congestivo; solo devuelve la ranura sin reducir la ventana
- `Outcome::Dead { code }`: autenticación o cuota permanentemente inválida (p. ej., HTTP 401–403); aísla permanentemente esa ranura

### Prio, Phase y SlotSet

- `Prio`: prioridad estricta de tres niveles en la cola de solicitudes, en orden `Retry` (reintento), `Cont` (reanudación de múltiples rondas) y `New` (nueva tarea)
- `Phase`: fase de congestión de ranuras; incluye `Idle`, `Fast` (arranque rápido), `Probe`, `Cruise`, `Cool`, `Recover` y `Dead`
- `SlotSet`: mapa de bits compacto que registra las ranuras ya intentadas en una solicitud, con `<= 64` ranuras totalmente en línea sin asignación en el montón

## Mecanismo

- Arranque rápido orientado a datos: cada slot pasa de `Idle` a la fase `Fast` al emitir su primera solicitud, partiendo de `1`; en todo momento solo se mantiene como máximo `1` solicitud en tránsito sin datos válidos recibidos. Solo cuando se recibe el primer dato de respuesta y ha transcurrido al menos `probe_step` desde la última expansión de ventana (por defecto `1` s, puede fijarse en `0`) se suma `1` y se libera el siguiente nivel de concurrencia, hasta que aparezca la primera congestión o error
- Retroceso anclado al tráfico en curso: cualquier error transitorio en la fase `Fast` o cualquier congestión posterior detiene de inmediato el arranque rápido y activa el retroceso; los errores concurrentes de la misma generación solo restan una vez a la ventana, cuyo límite inferior queda anclado al número de solicitudes en curso que ya han recibido el primer dato de respuesta, evitando un encogimiento en cascada de la ventana
- Recuperación por sondeo individual: tras el periodo de enfriamiento se entra en la fase `Recover`, donde solo se libera `1` solicitud sin confirmar para verificar la recuperación del upstream; una vez recibido el primer dato de respuesta se pasa a `Cruise` y se desbloquean todas las ventanas
- Cola O(1) de tres niveles y temporizador único: usa un slab de ranuras y un único despertador temporizado; al cancelar una tarea o agotar su tiempo y descartar el Future, se elimina en O(1), sin fugas en segundo plano
