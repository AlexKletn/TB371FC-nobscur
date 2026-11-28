// SPDX-License-Identifier: GPL-2.0-only

#include <linux/delay.h>
#include <linux/firmware.h>
#include <linux/gpio/consumer.h>
#include <linux/i2c.h>
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/property.h>
#include <sound/soc.h>

#include "codec.h"

static char *firmware_name;
module_param(firmware_name, charp, 0444);
MODULE_PARM_DESC(firmware_name, "Default firmware container path");

void tfa9894_sleep_us(u32 min, u32 max)
{
	usleep_range(min, max);
}

static int tfa9894_dai_format(struct snd_soc_dai *dai, unsigned int format)
{
	if ((format & SND_SOC_DAIFMT_CLOCK_PROVIDER_MASK) != SND_SOC_DAIFMT_BC_FC)
		return -EINVAL;

	switch (format & SND_SOC_DAIFMT_FORMAT_MASK) {
	case SND_SOC_DAIFMT_I2S:
	case SND_SOC_DAIFMT_DSP_A:
	case SND_SOC_DAIFMT_DSP_B:
		return 0;
	default:
		return -EINVAL;
	}
}

static int tfa9894_dai_slot(struct snd_soc_dai *dai, unsigned int tx_mask,
			    unsigned int rx_mask, int slots, int width)
{
	struct tfa9894_codec *codec = snd_soc_component_get_drvdata(dai->component);

	if (!rx_mask)
		return 0;
	if (!is_power_of_2(rx_mask) || rx_mask > BIT(3) || __ffs(rx_mask) >= slots)
		return -EINVAL;

	guard(mutex)(&codec->lock);
	codec->slot = __ffs(rx_mask);
	return 0;
}

static int tfa9894_dai_mute(struct snd_soc_dai *dai, int mute, int stream)
{
	struct tfa9894_codec *codec = snd_soc_component_get_drvdata(dai->component);
	int ret;

	guard(mutex)(&codec->lock);
	dev_dbg(dai->dev, "Playback mute=%d slot=%d\n", mute, codec->slot);
	ret = tfa9894_set_mute(&codec->playback, mute, codec->slot, codec->playback_started);
	if (ret)
		codec->playback_started = false;
	else if (!mute)
		codec->playback_started = true;
	if (ret)
		dev_err_ratelimited(dai->dev, "Playback mute=%d failed: %d\n", mute, ret);
	return ret;
}

static const struct snd_soc_dai_ops tfa9894_dai_ops = {
	.set_fmt = tfa9894_dai_format,
	.set_tdm_slot = tfa9894_dai_slot,
	.mute_stream = tfa9894_dai_mute,
	.no_capture_mute = 1,
};

static struct snd_soc_dai_driver tfa9894_dai = {
	.name = "tfa9894-hifi",
	.ops = &tfa9894_dai_ops,
	.playback = {
		.stream_name = "Speaker Playback",
		.channels_min = 1,
		.channels_max = 4,
		.rates = SNDRV_PCM_RATE_44100 | SNDRV_PCM_RATE_48000 | SNDRV_PCM_RATE_96000,
		.formats = SNDRV_PCM_FMTBIT_S16_LE | SNDRV_PCM_FMTBIT_S24_LE |
			   SNDRV_PCM_FMTBIT_S32_LE,
	},
};

static void tfa9894_release_firmware(void *data)
{
	release_firmware(data);
}

static int tfa9894_probe(struct i2c_client *client)
{
	struct device *device = &client->dev;
	const struct firmware *firmware;
	const char *container = firmware_name;
	const char *profile = "music";
	struct tfa9894_codec *codec;
	struct gpio_desc *reset;
	int ret;

	if (!i2c_check_functionality(client->adapter, I2C_FUNC_I2C))
		return -EOPNOTSUPP;

	device_property_read_string(device, "firmware-name", &container);
	device_property_read_string(device, "goodix,profile-name", &profile);
	if (!container)
		return dev_err_probe(device, -EINVAL, "Missing firmware container name\n");

	ret = request_firmware(&firmware, container, device);
	if (ret)
		return dev_err_probe(device, ret, "Cannot load %s\n", container);

	ret = devm_add_action_or_reset(device, tfa9894_release_firmware, (void *)firmware);
	if (ret)
		return ret;

	codec = devm_kzalloc(device, sizeof(*codec), GFP_KERNEL);
	if (!codec)
		return -ENOMEM;

	codec->playback.client = client;
	codec->playback.firmware = firmware->data;
	codec->playback.firmware_size = firmware->size;
	codec->playback.profile = profile;
	codec->playback.address = client->addr;
	codec->slot = -1;
	mutex_init(&codec->lock);
	i2c_set_clientdata(client, codec);

	reset = devm_gpiod_get_optional(device, "reset", GPIOD_OUT_HIGH);
	if (IS_ERR(reset))
		return dev_err_probe(device, PTR_ERR(reset), "Cannot acquire reset GPIO\n");
	if (reset) {
		fsleep(1000);
		gpiod_set_value_cansleep(reset, 0);
		fsleep(5000);
	}

	ret = tfa9894_prepare(&codec->playback);
	if (ret)
		return dev_err_probe(device, ret, "Cannot initialize amplifier\n");

	return devm_snd_soc_register_component(device, &tfa9894_component, &tfa9894_dai, 1);
}

static const struct of_device_id tfa9894_of_match[] = {
	{ .compatible = "goodix,tfa9894" },
	{ }
};
MODULE_DEVICE_TABLE(of, tfa9894_of_match);

static const struct i2c_device_id tfa9894_ids[] = {
	{ "tfa9894" },
	{ }
};
MODULE_DEVICE_TABLE(i2c, tfa9894_ids);

static struct i2c_driver tfa9894_driver = {
	.driver = {
		.name = "tfa9894-rust",
		.of_match_table = tfa9894_of_match,
	},
	.probe = tfa9894_probe,
	.id_table = tfa9894_ids,
};
module_i2c_driver(tfa9894_driver);

MODULE_DESCRIPTION("Goodix/NXP TFA9894 ASoC amplifier");
MODULE_LICENSE("GPL");
