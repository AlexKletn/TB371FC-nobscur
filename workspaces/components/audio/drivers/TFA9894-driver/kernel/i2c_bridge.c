// SPDX-License-Identifier: GPL-2.0-only

#include <linux/i2c.h>

#include "i2c_bridge.h"

int tfa9894_i2c_read(void *context, u8 reg, u8 *bytes, u16 len)
{
	struct i2c_client *client = context;
	struct i2c_msg messages[] = {
		{ .addr = client->addr, .flags = client->flags & I2C_M_TEN,
		  .len = 1, .buf = &reg },
		{ .addr = client->addr, .flags = (client->flags & I2C_M_TEN) | I2C_M_RD,
		  .len = len, .buf = bytes },
	};
	int count = i2c_transfer(client->adapter, messages, ARRAY_SIZE(messages));

	if (count < 0)
		return count;

	return count == ARRAY_SIZE(messages) ? 0 : -EIO;
}

int tfa9894_i2c_write(void *context, const u8 *bytes, u16 len)
{
	int count = i2c_master_send(context, bytes, len);

	if (count < 0)
		return count;

	return count == len ? 0 : -EIO;
}
