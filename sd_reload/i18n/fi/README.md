# sd_reload

Täysin Rustilla toteutettu kirjasto, joka tarjoaa systemd-ilmoitukset, sokkeloaktivoinnin, signaalien kaappauksen, siistin tyhjennyksen ja paikallisen kuuman vaihdon.

Ei lainkaan `libsystemd`-C-riippuvuuksia. Soveltuu `Type=notify`- ja `ExecReload=kill -HUP $MAINPID`-käyttötiloihin, jolloin palvelu voi `/opt/bin`-hakemiston binääritiedoston atomisen korvaamisen jälkeen turvallisesti tyhjentää kesken olevat pyynnöt ja vaihtaa uuteen mielikuvaan menettämättä `$MAINPID`-tunnistetta.

## Ominaisuudet

- Alustariippumaton abstraktio: `GracefulReload` yhdistää signaalit, tilailmoitukset, kuuntelukuvaajat ja paikallisen kuuman vaihdon. Linuxissa käytetään `LinuxReload`-toteutusta, muilla alustoilla oletuksena `WarnReload`, joka tulostaa varoituksen ja ohittaa toiminnon; tulevaisuudessa siihen voidaan lisätä uusia toteutuksia tarpeen mukaan.
- Täysin Rustilla toteutettu `sd_notify`: tukee sekä tavallisia polkuja että Linuxin abstrakteja sokkeloita (`@`-etuliitteellä). Jos `NOTIFY_SOCKET` ei ole asetettu, palautetaan hiljaisesti `Ok(false)`.
- Täydelliset tilailmoitukset: `notify_ready`, `notify_reloading` (sisältäen `MONOTONIC_USEC`), `notify_stopping`, `notify_status` ja `notify_watchdog`.
- Sokkeloaktivoinnin analysointi: tarkistaa `LISTEN_PID`-arvon ja purkee `LISTEN_FDS`- ja `LISTEN_FDNAMES`-muuttujat.
- Asynkroninen ja turvallinen signaalien kaappaus: kaappaa `SIGHUP` (uudelleenlataus) sekä `SIGTERM`/`SIGINT` (sammutus). Sammutus on uudelleenlatausta ensisijaisempi.
- Siisti tyhjennysportti: `DrainGate` estää uusien tehtävien vastaanottamisen tyhjennyksen jälkeen ja odottaa kaikkien `DrainGuard`-instanssien vapautumista tai palauttaa aikakatkaisun. Tarjoaa `reload_with_drain`- ja `shutdown_with_drain`-ohjausmetodit.
- Paikallinen kuuma vaihto: `reexec` käyttää Unixissa `execve`-järjestelmäkutsua uuden binääritiedoston lataamiseen nykyisen prosessin paikalle säilyttäen prosessin PID:n. Epäonnistumisen yhteydessä portti palautetaan automaattisesti ja ilmoitetaan valmiudesta.

## Rajapinnat

- `GracefulReload`, `LinuxReload` (vain Linux), `WarnReload`, `PlatformReload` ja `platform()`: alustariippumattomat siisteen uudelleenkäynnistysominaisuudet sekä oletusesimerkki.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)` ja `notify_watchdog()`: lähettävät systemd-ilmoitusviestejä.
- `listen_fd_li()` ja `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analysoivat perityt kuuntelukuvaajat.
- `install()`, `poll()`, `take()` ja `clear()`: rekisteröivät ja kuluttavat `Signal::Reload`- ja `Signal::Shutdown`-signaaleja.
- `DrainGate` ja `DrainGuard`: hallitsevat uusien tehtävien pääsyä ja tyhjennyksen odotusta.
- `reexec(bin_path, arg_li)`: tarkistaa kohdetiedoston olemassaolon ja suorittaa uuden binääritiedoston nykyisen prosessin paikalle.

## Käyttöesimerkki

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Haetaan nykyisen alustan siisteen uudelleenkäynnistystoteutus (Linuxissa käytetään systemd:tä, muilla alustoilla varoitetaan ja palautetaan oletustilaan)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Suoritetaan signaalin perusteella siisti uudelleenlataus tai sammutustyhjennys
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
