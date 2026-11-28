/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef TFA9894_PLAYBACK_BRIDGE_H
#define TFA9894_PLAYBACK_BRIDGE_H

#include <linux/types.h>

struct tfa9894_playback {
	void *client;
	const u8 *firmware;
	size_t firmware_size;
	const char *profile;
	u8 address;
};

int tfa9894_prepare(const struct tfa9894_playback *playback);
int tfa9894_set_mute(const struct tfa9894_playback *playback, int mute, int slot, bool playback_started);
int tfa9894_control_get(const struct tfa9894_playback *playback, u32 control);
int tfa9894_control_set(const struct tfa9894_playback *playback, u32 control, int value);
void tfa9894_sleep_us(u32 min, u32 max);

#endif
