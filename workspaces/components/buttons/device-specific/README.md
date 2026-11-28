# TB371FC buttons

[Русская версия](README.ru.md)

Include the [Device Tree fragment](device-tree/tb371fc-buttons.dtsi) in the board DTS after the SoC and PMIC includes. It describes the power and volume buttons.

Install the [evntwire configuration](configs/etc/evntwire/evntwire.toml) at `/etc/evntwire/evntwire.toml`. It maps the three input devices to logical buttons. evntwire's physical input adapter is pending.
