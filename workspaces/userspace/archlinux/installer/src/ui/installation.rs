use std::{
    cell::RefCell,
    io::{self, BufRead, BufReader, Seek, Write, pipe},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::{Arc, Mutex, mpsc},
};

use obscur_kit::{App, RenderBackend, ScreenData, identity::InternedSymbol};

use super::{
    installation_progress::InstallationProgress,
    l10n::{Language, Localizer},
};

const EXECUTOR: &str = "/usr/local/libexec/nobscur-install-arch";

enum Update {
    Output(String),
    Finished(Result<(), String>),
}

pub(super) fn open(language: Language, demo: bool, args: &[String], password: &str) -> io::Error {
    let result = (|| {
        let mut input = tempfile::tempfile()?;
        input.write_all(password.as_bytes())?;
        input.write_all(b"\n")?;
        input.rewind()?;
        Ok::<_, io::Error>(
            Command::new(std::env::current_exe()?)
                .arg(if demo {
                    "--progress-demo"
                } else {
                    "--progress"
                })
                .arg(language.tag())
                .args(args)
                .stdin(Stdio::from(input))
                .exec(),
        )
    })();
    result.unwrap_or_else(|error| error)
}

pub(crate) fn run(args: &[String], demo: bool) -> Result<(), Box<dyn std::error::Error>> {
    let (tag, plan) = args.split_first().ok_or("missing installer language")?;
    let language = match tag.as_str() {
        "en" => Language::English,
        "ru" => Language::Russian,
        _ => return Err("invalid installer language".into()),
    };
    let l10n = Localizer::default();
    l10n.set_language(language);
    let data = ScreenData::new();
    data.set("message", l10n.text("install-preparing"));
    data.set("detail", "");
    data.set("finished", false);
    let progress = RefCell::new(InstallationProgress::default());
    progress.borrow().publish(&l10n, &data);
    let screen = l10n.compile(include_str!("installation.okui"), data.clone())?;
    let (tx, rx) = mpsc::channel();
    let plan = plan.to_vec();
    let worker = Arc::new(Mutex::new(Some((tx, plan))));
    App::new("Nobscur — Arch Linux ARM")
        .app_id("org.nobscur.Installer")
        .with_renderer(RenderBackend::Lyon)
        .with_size(900.0, 620.0)
        .with_min_size(588.0, 530.0)
        .with_decorations(demo)
        .stylesheet(include_str!("setup.css"))
        .stylesheet(include_str!("installation.css"))
        .on_window_waker(move |wake| {
            let Some((tx, plan)) = worker.lock().expect("installer worker").take() else {
                return;
            };
            std::thread::spawn(move || {
                let report = |update| {
                    let _ = tx.send(update);
                    wake();
                };
                let result = if demo {
                    for stage in InstallationProgress::stages() {
                        report(Update::Output(format!("== {stage} ==")));
                        std::thread::sleep(std::time::Duration::from_millis(600));
                    }
                    Ok(())
                } else {
                    execute(&plan, |line| report(Update::Output(line)))
                };
                report(Update::Finished(result.map_err(|error| error.to_string())));
            });
        })
        .view(move || {
            for update in rx.try_iter() {
                match update {
                    Update::Output(line) => {
                        if let Some(stage) =
                            line.strip_prefix("== ").and_then(|s| s.strip_suffix(" =="))
                        {
                            let mut progress = progress.borrow_mut();
                            if progress.enter(stage) {
                                data.set("message", progress.label(&l10n));
                                data.set("detail", "");
                                progress.publish(&l10n, &data);
                            }
                        } else if !line.trim().is_empty() {
                            data.set("detail", line);
                        }
                    }
                    Update::Finished(result) => {
                        let mut progress = progress.borrow_mut();
                        progress.finish(result.is_ok());
                        progress.publish(&l10n, &data);
                        data.set("finished", true);
                        match result {
                            Ok(()) => {
                                data.set(
                                    "message",
                                    l10n.text(if demo {
                                        "install-demo-complete"
                                    } else {
                                        "install-complete"
                                    }),
                                );
                                data.set("detail", "");
                            }
                            Err(error) => {
                                data.set("message", l10n.text("install-failed"));
                                if !error.is_empty() {
                                    data.set("detail", error);
                                }
                            }
                        }
                    }
                }
            }
            screen.view()
        })
        .on_command(InternedSymbol::named("install_restart_wizard"), move || {
            if let Ok(exe) = std::env::current_exe() {
                let mut command = Command::new(exe);
                if demo {
                    command.arg("--demo");
                }
                let _ = command.stdin(Stdio::null()).exec();
            }
        })
        .run()?;
    Ok(())
}

fn execute(plan: &[String], mut report: impl FnMut(String)) -> io::Result<()> {
    let (reader, output) = pipe()?;
    let mut child = Command::new("/usr/bin/sudo")
        .args(["-n", "--", EXECUTOR, "--network"])
        .args(plan)
        .stdout(Stdio::from(output.try_clone()?))
        .stderr(Stdio::from(output))
        .spawn()?;
    let mut last = String::new();
    for line in BufReader::new(reader).lines().map_while(Result::ok) {
        if !line.trim().is_empty() {
            eprintln!("nobscur-install: {line}");
            last.clone_from(&line);
        }
        report(line);
    }
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(last))
    }
}

pub(super) fn packages(
    desktops: impl Iterator<Item = &'static str>,
    keyboard: &str,
    apps: Vec<&'static str>,
) -> std::collections::BTreeSet<&'static str> {
    let mut packages: std::collections::BTreeSet<_> = apps.into_iter().collect();
    for desktop in desktops {
        packages.extend(match desktop {
            "gnome" => &[
                "gnome-shell",
                "gnome-session",
                "gnome-control-center",
                "nautilus",
            ][..],
            "plasma" => &["plasma-meta", "dolphin"],
            "plasma_mobile" => &["plasma-mobile"],
            "phosh" => &["phosh"],
            "hyprland" => &["hyprland", "xdg-desktop-portal-hyprland"],
            _ => &[],
        });
    }
    if let Some(package) = match keyboard {
        "plasma" => Some("plasma-keyboard"),
        "squeekboard" => Some("squeekboard"),
        "stevia" => Some("stevia"),
        "obscur-keyboard" => Some("obscur-virtual-keyboard"),
        "wvkbd" => Some("wvkbd"),
        "vboard" => Some("vboard"),
        _ => None,
    } {
        packages.insert(package);
    }
    packages
}
