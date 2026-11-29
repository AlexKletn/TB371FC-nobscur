# TB371FC audio configuration

Install the files under `etc/` and `usr/` at the corresponding paths on
the target system. Keep the UCM card-name alias as a symbolic link.

The UCM profile requires the Qualcomm routing controls and the volume and
switch controls of each TFA9894. ALSA remaps the four hardware controls into
one four-channel speaker volume and one four-channel speaker switch.

With the TB371FC Device Tree, the patched SM8250 machine driver binds to
`qcom,sm8250-sndcard`. Install it and the TFA9894 driver for the target
kernel. The firmware name in each amplifier node is relative to the
kernel firmware directory.

On TB371FC, `host-harvester` collects `firmware/tfa98xx_YC.cnt` from
`vendor_a`. The kernel firmware adapter serves it as `tfa/tfa98xx_YC.cnt`
when the TFA9894 module probes. Include `snd-soc-tfa9894-rust.ko` in the
matching kernel modules archive so udev can load it by its Device Tree alias.

PipeWire and WirePlumber activate the UCM profile in the desktop session.
The `audio-service` commands can check the installed profile and PCM
devices or activate the routes manually for diagnostics.

The WirePlumber rules select S16_LE for both PCM streams. Q6ASM can complete
the first two playback buffers in quick succession. The speaker rule adds
480 frames of startup padding to prevent that underrun from disrupting
capture in duplex sessions.

For spatial audio, install the plugin and daemon from
[audio-service](../../audio-service/README.md#spatial-audio). The
`etc/sonare/` profiles select the speaker geometry, tuning presets,
content steering and the ALSA mixer target. The PipeWire configuration
routes normal playback through the filter. The WirePlumber hook routes
individual speaker tests directly to the four-channel ALSA sink.
