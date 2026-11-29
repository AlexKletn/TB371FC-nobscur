#![forbid(unsafe_code)]

mod device;
mod power_events;
mod power_supply;
mod ssh;
mod ui;
mod usb_power;
mod wifi;
mod wifi_status;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [flag, rest @ ..] if flag == "--progress" || flag == "--progress-demo" => {
            ui::run_progress(rest, flag == "--progress-demo")
        }
        [] => ui::run(false),
        [flag] if flag == "--demo" => ui::run(true),
        [flag] if flag == "--help" || flag == "-h" => {
            println!("Usage: nobscur-installer [--demo]");
            Ok(())
        }
        _ => Err("Usage: nobscur-installer [--demo]".into()),
    }
}
