// SPDX-License-Identifier: GPL-2.0-only

#include <sound/tlv.h>

#include "codec.h"

enum tfa9894_control {
	TFA9894_VOLUME,
	TFA9894_SWITCH,
	TFA9894_SLOT,
};

static const DECLARE_TLV_DB_SCALE(tfa9894_volume_db, -12750, 50, 1);

static int tfa9894_volume_info(struct snd_kcontrol *control, struct snd_ctl_elem_info *info)
{
	info->type = SNDRV_CTL_ELEM_TYPE_INTEGER;
	info->count = 1;
	info->value.integer.min = 0;
	info->value.integer.max = 255;
	return 0;
}

static int tfa9894_slot_info(struct snd_kcontrol *control, struct snd_ctl_elem_info *info)
{
	static const char * const slots[] = { "0", "1", "2", "3" };

	return snd_ctl_enum_info(info, 1, ARRAY_SIZE(slots), slots);
}

static int tfa9894_control_read(struct snd_kcontrol *control, struct snd_ctl_elem_value *value)
{
	struct tfa9894_codec *codec = snd_soc_component_get_drvdata(snd_kcontrol_chip(control));
	u32 kind = control->private_value;
	int result;

	guard(mutex)(&codec->lock);
	result = tfa9894_control_get(&codec->playback, kind);
	if (result < 0)
		return result;
	if (kind == TFA9894_SLOT)
		value->value.enumerated.item[0] = result;
	else
		value->value.integer.value[0] = result;
	return 0;
}

static int tfa9894_control_write(struct snd_kcontrol *control, struct snd_ctl_elem_value *value)
{
	struct tfa9894_codec *codec = snd_soc_component_get_drvdata(snd_kcontrol_chip(control));
	u32 kind = control->private_value;
	long requested;
	int result;

	requested = kind == TFA9894_SLOT ? value->value.enumerated.item[0] :
		    value->value.integer.value[0];
	if (requested < 0 || requested > INT_MAX)
		return -EINVAL;

	guard(mutex)(&codec->lock);
	result = tfa9894_control_set(&codec->playback, kind, requested);
	if (result >= 0 && kind == TFA9894_SLOT) {
		if (codec->slot != requested)
			result = 1;
		codec->slot = requested;
	}
	return result;
}

static const struct snd_kcontrol_new tfa9894_controls[] = {
	{
		.iface = SNDRV_CTL_ELEM_IFACE_MIXER,
		.name = "Speaker Volume",
		.access = SNDRV_CTL_ELEM_ACCESS_READWRITE | SNDRV_CTL_ELEM_ACCESS_TLV_READ,
		.info = tfa9894_volume_info,
		.get = tfa9894_control_read,
		.put = tfa9894_control_write,
		.tlv.p = tfa9894_volume_db,
		.private_value = TFA9894_VOLUME,
	},
	{
		.iface = SNDRV_CTL_ELEM_IFACE_MIXER,
		.name = "Speaker Switch",
		.info = snd_ctl_boolean_mono_info,
		.get = tfa9894_control_read,
		.put = tfa9894_control_write,
		.private_value = TFA9894_SWITCH,
	},
	{
		.iface = SNDRV_CTL_ELEM_IFACE_MIXER,
		.name = "Speaker Slot",
		.info = tfa9894_slot_info,
		.get = tfa9894_control_read,
		.put = tfa9894_control_write,
		.private_value = TFA9894_SLOT,
	},
};

const struct snd_soc_component_driver tfa9894_component = {
	.name = "tfa9894",
	.controls = tfa9894_controls,
	.num_controls = ARRAY_SIZE(tfa9894_controls),
	.idle_bias_on = 1,
	.use_pmdown_time = 1,
	.endianness = 1,
};
