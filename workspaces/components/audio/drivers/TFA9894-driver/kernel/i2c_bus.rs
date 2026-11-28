// SPDX-License-Identifier: GPL-2.0-only

use core::{ffi::c_void, ptr::NonNull};
use kernel::error::{code::EINVAL, to_result, Result};

use crate::{dsp::RawBus, RegisterBus};

const MAX_REGISTER_PAYLOAD: usize = 252;

unsafe extern "C" {
    fn tfa9894_i2c_read(client: *mut c_void, reg: u8, bytes: *mut u8, len: u16) -> i32;
    fn tfa9894_i2c_write(client: *mut c_void, bytes: *const u8, len: u16) -> i32;
}

pub(crate) struct I2cBus<'a> {
    client: NonNull<c_void>,
    lifetime: core::marker::PhantomData<&'a c_void>,
}

impl<'a> I2cBus<'a> {
    pub(crate) unsafe fn new(client: NonNull<c_void>) -> Self {
        Self {
            client,
            lifetime: core::marker::PhantomData,
        }
    }
}

impl RegisterBus for I2cBus<'_> {
    type Error = kernel::error::Error;

    fn read(&mut self, register: u8) -> Result<u16> {
        let mut bytes = [0; 2];
        self.read_register_bytes(register, &mut bytes)?;
        Ok(u16::from_be_bytes(bytes))
    }

    fn write(&mut self, register: u8, value: u16) -> Result {
        self.write_register_bytes(register, &value.to_be_bytes())
    }
}

impl RawBus for I2cBus<'_> {
    fn read_register_bytes(&mut self, register: u8, bytes: &mut [u8]) -> Result {
        let len = u16::try_from(bytes.len()).map_err(|_| EINVAL)?;
        // SAFETY: The borrowed client and the exclusive buffer live through the synchronous call.
        to_result(unsafe {
            tfa9894_i2c_read(self.client.as_ptr(), register, bytes.as_mut_ptr(), len)
        })
    }

    fn write_register_bytes(&mut self, register: u8, bytes: &[u8]) -> Result {
        let mut frame = [0; MAX_REGISTER_PAYLOAD + 1];
        let payload = frame.get_mut(1..=bytes.len()).ok_or(EINVAL)?;
        payload.copy_from_slice(bytes);
        frame[0] = register;
        self.write_frame(&frame[..bytes.len() + 1])
    }

    fn write_frame(&mut self, bytes: &[u8]) -> Result {
        let len = u16::try_from(bytes.len()).map_err(|_| EINVAL)?;
        // SAFETY: The borrowed client and buffer live through the synchronous call.
        to_result(unsafe { tfa9894_i2c_write(self.client.as_ptr(), bytes.as_ptr(), len) })
    }
}
