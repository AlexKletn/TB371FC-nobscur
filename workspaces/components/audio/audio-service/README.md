# audio-service

[Русская версия](README.ru.md)

The `audio-topology` crate loads the ALSA card, UCM devices, PCM endpoints
and playback controls from a TOML profile. Use
`audio-service --check-topology [FILE]` to validate a profile. The default
path is `/etc/audio-service/topology.toml`.

`audio-service --apply-topology [FILE]` selects the UCM verb and enables the
configured playback and capture devices through libasound. The matching UCM
profile must be installed on the target. Build against the ALSA development
library.

`audio-service --check-ucm [FILE]` compares the configured endpoints and
controls with the installed UCM profile. Applying a topology performs the
same check before activating its routes.

`audio-service --check-pcm [FILE]` opens both configured PCM endpoints in
nonblocking mode and checks their channel counts without starting streams.
A device already in use may return a busy error.

## Spatial audio

The imported Sonare processor takes stereo input and renders four speaker
channels. It retains the equalization, bass synthesis, spatial effects,
presets, content steering and orientation handling used on the TB371FC.

- `sonare-dsp` implements the signal processing.
- `sonare-ladspa` provides the host ABI. `sonare-ports` defines the
  controls shared by the plugin and the daemon.
- `sonare` builds the LADSPA plugin loaded by PipeWire.
- `sonare-audiod` restores effect settings when PipeWire recreates the
  filter. It reads orientation from `iio-sensor-proxy` and exposes the
  controls through `$XDG_RUNTIME_DIR/sonare.sock`.

Run `cargo build --release --locked` in this workspace. Install
`target/release/libsonare.so` to `/usr/lib/ladspa/`,
`target/release/sonare-audiod` to `/usr/local/bin/`, and
`systemd/sonare-audiod.service` to `/usr/lib/systemd/user/`. The daemon
uses `pw-cli`, `pw-metadata` and `amixer` at runtime. Orientation uses the
system D-Bus SensorProxy interface and updates the channel layout on sensor events.

Install the [TB371FC audio configuration](../device-specific/configs/README.md)
before restarting PipeWire and WirePlumber. Run
`systemctl --user enable --now sonare-audiod.service` in the desktop session.

When replacing an existing Spinel installation, disable the old user service
and remove its PipeWire filter and WirePlumber hook before enabling Sonare.
To keep custom presets and saved settings, copy them to
`${XDG_CONFIG_HOME:-$HOME/.config}/sonare/presets.conf` and
`${XDG_STATE_HOME:-$HOME/.local/state}/sonare/state`, respectively.

### Hardware profile

- `/etc/sonare/audio.conf` supplies the speaker geometry and bass synthesis
  bands. Without complete geometry, crosstalk cancellation stays off.
  Bass synthesis requires both frequency bands and the cutoff frequency.
  The stereo-to-four-channel routing works without these settings.
- `/etc/sonare/audio-target.conf` supplies `alsa_card` and `alsa_control`
  together. Without them, the daemon skips hardware volume reads.
  `pipewire_node` defaults to `sonare`.

If SensorProxy denies the daemon permission to claim the accelerometer, the
daemon can still receive orientation while another client holds a claim.
Standalone orientation tracking requires permission for the Sonare user
service to claim the sensor.
