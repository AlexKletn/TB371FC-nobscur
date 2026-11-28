/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef TFA9894_I2C_BRIDGE_H
#define TFA9894_I2C_BRIDGE_H

#include <linux/types.h>

int tfa9894_i2c_read(void *client, u8 reg, u8 *bytes, u16 len);
int tfa9894_i2c_write(void *client, const u8 *bytes, u16 len);

#endif
