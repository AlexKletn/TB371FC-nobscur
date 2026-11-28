# TB371FC sensors

[Русская версия](README.ru.md)

Install [50-feeling-relay.toml](configs/etc/evntwire/evntwire.d/50-feeling-relay.toml)
to `/etc/evntwire/evntwire.d/50-feeling-relay.toml`. It adds inputs alongside
the physical buttons in the main configuration.

Configure the Linux publisher to use the names `feeling-relay lid`
and `feeling-relay gestures`. The lid updates `lid.closed` through
`SW_LID`. Configure the gesture publisher with custom `MSC_GESTURE`
codes `1` for wake and `2` for tilt. Evntwire exposes both under the
`slpi` source with the `gesture` event kind.

Install [feeling-relay.toml](configs/etc/feeling-relay/feeling-relay.toml)
to `/etc/feeling-relay/feeling-relay.toml` and pass that path to the daemon.
It supplies the TB371FC SLPI channels and the same input names and gesture
codes as the Evntwire drop-in.

The profile enables all 16 measurement and event channels in the tablet
registry. `gyro_cal`, `mag_cal` and `resampler` serve calibration and
resampling. Evntwire uses motion codes 3 (significant motion), 4 (moving)
and 5 (stationary). Enable the IIO publisher settings after loading
`feelrel_iio` for the tablet kernel.

Install the [accelerometer mount rule](configs/etc/udev/rules.d/98-feeling-relay-mount-matrix.rules)
to `/etc/udev/rules.d/98-feeling-relay-mount-matrix.rules`. It supplies
the panel-relative axis matrix to IIO consumers. The SLPI profile
contains the TB371FC firmware report layouts under `[slpi.reports]`.
