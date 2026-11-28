pub trait Delay {
    fn sleep_us(&mut self, minimum_us: u32, maximum_us: u32);
}
