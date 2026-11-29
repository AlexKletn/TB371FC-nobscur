use std::io::{self, BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc,
    mpsc::{self, RecvTimeoutError, Sender},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub(crate) struct PowerEvents {
    monitor: Option<Child>,
    stop: Sender<()>,
    threads: Vec<JoinHandle<()>>,
}

impl PowerEvents {
    pub fn start(notify: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        let notify = Arc::new(notify);
        let notify_event = Arc::clone(&notify);
        let mut threads = Vec::new();
        let monitor = match Self::subscribe(move || notify_event()) {
            Ok((monitor, reader)) => {
                threads.push(reader);
                Some(monitor)
            }
            Err(error) => {
                eprintln!("Cannot watch power supply events: {error}");
                None
            }
        };
        let (stop, stopped) = mpsc::channel();
        threads.push(thread::spawn(move || {
            if !notify() {
                return;
            }
            while stopped.recv_timeout(Duration::from_secs(5)) == Err(RecvTimeoutError::Timeout) {
                // MM8013 does not emit an event for a current-only change.
                if !notify() {
                    break;
                }
            }
        }));
        Self {
            monitor,
            stop,
            threads,
        }
    }

    fn subscribe(
        notify: impl Fn() -> bool + Send + 'static,
    ) -> io::Result<(Child, JoinHandle<()>)> {
        let mut monitor = Command::new("stdbuf")
            .args([
                "-oL",
                "udevadm",
                "monitor",
                "--udev",
                "--subsystem-match=power_supply",
            ])
            .stdout(Stdio::piped())
            .spawn()?;
        let output = monitor.stdout.take().expect("piped stdout");
        let reader = thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if line.starts_with("UDEV") && !notify() {
                    break;
                }
            }
        });
        Ok((monitor, reader))
    }
}

impl Drop for PowerEvents {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(monitor) = &mut self.monitor {
            let _ = monitor.kill();
            let _ = monitor.wait();
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}
