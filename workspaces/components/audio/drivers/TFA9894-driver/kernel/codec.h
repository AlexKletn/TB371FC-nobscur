/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef TFA9894_CODEC_H
#define TFA9894_CODEC_H

#include <linux/mutex.h>
#include <sound/soc.h>

#include "playback_bridge.h"

struct tfa9894_codec {
	struct tfa9894_playback playback;
	struct mutex lock;
	int slot;
	bool playback_started;
};

extern const struct snd_soc_component_driver tfa9894_component;

#endif
