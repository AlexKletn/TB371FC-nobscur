//! Служба: сокет, просьбы, выдача состояния, сверка с плагином.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::apply::{self, Control};
use crate::audio_target::AudioTarget;
use crate::content::{self, Content};
use crate::orientation::{self, Orientation};
use crate::presets::Presets;
use crate::protocol::{Request, Snapshot};
use crate::sensor_proxy;
use crate::state::State;
use crate::steering::Steering;

/// Как часто сверять плагин с желаемым.
///
/// ⚠️ ⚠️ СВЕРКА - ЭТО НЕ ПЕРЕСТРАХОВКА, А СУТЬ СЛУЖБЫ.
///
/// Плагин заводится **лениво**: пока после запуска PipeWire ничего не играло,
/// его попросту нет, и правка уходит в никуда - молча. Замерено:
///
/// ```text
///     без звука:  пишу 0.42 -> читается 0.000000
///     со звуком:  пишу 0.73 -> читается 0.730000
/// ```
///
/// Ровно это и выглядело как «выставленное в окне сбрасывается в ноль»: правка
/// не доходила, а опрос честно читал ноль. Служба выставляет желаемое снова,
/// как только плагин появляется.
///
/// ⚠️ Часто нельзя - каждая сверка это подпроцесс. Потому сверка сперва ЧИТАЕТ
/// и пишет, только если разошлось: обычный ход - один подпроцесс на заход.
const RECONCILE: Duration = Duration::from_secs(3);

/// Где слушаем.
pub fn path_socket() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", current_uid())));
    base.join("sonare.sock")
}

fn current_uid() -> u32 {
    unsafe extern "C" {
        fn getuid() -> u32;
    }
    // SAFETY: Linux getuid takes no arguments and returns a uid_t (u32).
    unsafe { getuid() }
}

/// Запустить службу. Возвращается только при беде.
pub fn serve() -> std::io::Result<()> {
    let target_path = std::env::var_os("SONARE_AUDIO_TARGET_CONFIG")
        .unwrap_or_else(|| "/etc/sonare/audio-target.conf".into());
    let target = Arc::new(AudioTarget::load(std::path::Path::new(&target_path))?);
    let path = path_socket();

    // ⚠️ Прежний сокет остаётся на диске после неопрятного завершения, и bind
    // на него не встанет. Убираем - но только если это и правда сокет.
    if path.exists() {
        let eto_soket = std::fs::metadata(&path)
            .map(|m| {
                use std::os::unix::fs::FileTypeExt;
                m.file_type().is_socket()
            })
            .unwrap_or(false);
        if eto_soket {
            let _ = std::fs::remove_file(&path);
        }
    }

    let slushatel = UnixListener::bind(&path)?;
    eprintln!("sonare-audiod: слушаю {}", path.display());

    let state = Arc::new(Mutex::new(State::read()));

    // ⚠️ Настройка наведения читается ОДИН раз при запуске: она не меняется на
    // ходу, а перечитывать её каждые три секунды значило бы лезть на диск ради
    // ничего. Правку применяют перезапуском службы - так и написано в файле.
    let (settings_steering, report) = Steering::read();
    for complaint in &report.complaints {
        eprintln!("sonare-audiod: наведение, {complaint}");
    }
    if settings_steering.empty() {
        eprintln!("sonare-audiod: наведение: профилей нет, вести нечем");
    } else {
        eprintln!(
            "sonare-audiod: наведение: принято величин {}",
            report.accepted
        );
    }
    let settings_steering = Arc::new(settings_steering);

    // ⚠️ Пресеты читаем при запуске и при каждом сохранении: свой файл человек
    // пополняет сам, и перезапускать службу ради этого незачем.
    let (presets, presets_report) = Presets::read();
    for complaint in &presets_report.complaints {
        eprintln!("sonare-audiod: пресеты, {complaint}");
    }
    let presets = Arc::new(Mutex::new(presets));

    // Что играет прямо сейчас. Не хранится между запусками: живёт секунды.
    let content = Arc::new(Mutex::new(Content::Silence));

    // Как держат планшет. Тоже не хранится: при запуске спросим датчик.
    let held = Arc::new(Mutex::new(Orientation::Undefined));

    // Приложить сохранённое сразу: служба поднимается раньше, чем к ней придут.
    apply(&target, &state, &settings_steering, &content, &held);

    // Сверка в своём потоке: приём просьб не должен её ждать, а она - приёма.
    {
        let target = Arc::clone(&target);
        let state = Arc::clone(&state);
        let settings_steering = Arc::clone(&settings_steering);
        let content = Arc::clone(&content);
        let held = Arc::clone(&held);
        std::thread::spawn(move || {
            // Память о прошлом докладе живёт при потоке сверки.
            let mut previous: Option<String> = None;
            loop {
                std::thread::sleep(RECONCILE);
                update_content(&target, &settings_steering, &content);
                reconcile(
                    &target,
                    &state,
                    &settings_steering,
                    &content,
                    &held,
                    &mut previous,
                );
            }
        });
    }

    {
        let target = Arc::clone(&target);
        let state = Arc::clone(&state);
        let settings_steering = Arc::clone(&settings_steering);
        let content = Arc::clone(&content);
        let held = Arc::clone(&held);
        std::thread::spawn(move || {
            if let Err(error) = sensor_proxy::watch(|seen| {
                eprintln!("sonare-audiod: orientation changed to {seen:?}");
                if let Ok(mut slot) = held.lock() {
                    *slot = seen;
                }
                apply(&target, &state, &settings_steering, &content, &held);
            }) {
                eprintln!("sonare-audiod: orientation watcher could not start: {error}");
            }
        });
    }

    for conn in slushatel.incoming() {
        match conn {
            Ok(conn) => {
                let target = Arc::clone(&target);
                let state = Arc::clone(&state);
                let settings_steering = Arc::clone(&settings_steering);
                let content = Arc::clone(&content);
                let held = Arc::clone(&held);
                let presets = Arc::clone(&presets);
                // ⚠️ Свой поток на собеседника: их немного, а один затянувшийся
                // не должен запирать остальных.
                std::thread::spawn(move || {
                    if let Err(e) = handle_client(
                        conn,
                        &target,
                        &state,
                        &settings_steering,
                        &content,
                        &held,
                        &presets,
                    ) {
                        eprintln!("sonare-audiod: собеседник отвалился: {e}");
                    }
                });
            }
            Err(e) => eprintln!("sonare-audiod: не принять связь: {e}"),
        }
    }

    Ok(())
}

/// Приложить желаемое к плагину, если оно разошлось с настоящим.
///
/// ⚠️ Сперва читаем: писать вслепую каждые три секунды - это лишний подпроцесс
/// на ровном месте, а разойтись состояние может только при пересоздании плагина.
/// Сверка. `previous` - о чём доложили в прошлый раз.
///
/// ⚠️ Докладываем только об ИЗМЕНЕНИИ расхождения. Пока не сыграл первый звук,
/// плагина ещё нет вовсе (`filter-chain` заводит его лениво), и его ручки стоят
/// в нуле - расхождение честное, но одно и то же. Без этой памяти журнал
/// наполнялся одинаковыми строками каждые три секунды, и настоящая беда в нём
/// потонула бы - собственно, так и вышло.
/// Узнать, что сейчас играет, и запомнить.
///
/// ⚠️ Тут же, в потоке сверки, а не отдельным: обход потоков стоит двух-трёх
/// подпроцессов, и делать это чаще, чем прикладываем, незачем.
fn update_content(target: &AudioTarget, settings: &Arc<Steering>, dest: &Arc<Mutex<Content>>) {
    let Ok(streams) = apply::streams(target) else {
        return;
    };
    let now = content::detect(&streams, &settings.lists);

    if let Ok(mut slot) = dest.lock() {
        if *slot != now {
            eprintln!("sonare-audiod: играет {}", now.name());
        }
        *slot = now;
    }
}

/// Что уходит в плагин: желаемое человеком, поверх которого легло наведение.
///
/// ⚠️ Желаемое при этом НЕ меняется. Наведение подменяет значение по дороге, и
/// только - иначе у состояния стало бы два хозяина, а на этом мы уже теряли
/// сутки (разбор, раздел 20.2).
fn compose_with_steering(
    snapshot: &State,
    settings: &Steering,
    what: Content,
    held: Orientation,
) -> (Vec<(String, f32)>, Vec<(String, f32)>) {
    let mut values = snapshot.list();

    // ⚠️ Поворот дописываем ПОСЛЕ наведения, а не кладём в желаемое: он
    // производный - его сообщает акселерометр, и в `snapshot.list()` его нет
    // вовсе. Наведение по содержимому его не касается: как держат планшет, не
    // зависит от того, кино играет или музыка.
    //
    // ⚠️ Пока датчик молчит, ручку НЕ трогаем совсем. Написать сюда ноль было бы
    // хуже молчания: при павшем `iio-sensor-proxy` панорама разворачивалась бы
    // в «прямо», хотя планшет лежит боком.
    let rotation = held.number().map(|n| (orientation::KNOB.to_string(), n));

    if !snapshot.steered() {
        values.extend(rotation);
        return (values, Vec::new());
    }

    let corrections = settings.corrections(what);
    for (name, value) in &corrections {
        if let Some(slot) = values.iter_mut().find(|(i, _)| i == name) {
            slot.1 = *value;
        }
    }
    values.extend(rotation);
    (values, corrections)
}

fn reconcile(
    target: &AudioTarget,
    state: &Arc<Mutex<State>>,
    settings: &Arc<Steering>,
    content: &Arc<Mutex<Content>>,
    held: &Arc<Mutex<Orientation>>,
    previous: &mut Option<String>,
) {
    let snapshot = match state.lock() {
        Ok(s) => s.clone(),
        Err(_) => return,
    };
    let what = content.lock().map(|c| *c).unwrap_or_default();
    let held = held.lock().map(|o| *o).unwrap_or_default();
    let (desired, _) = compose_with_steering(&snapshot, settings, what, held);

    let Ok(u) = Control::find(target) else {
        // Обработка ещё не поднята - не беда, зайдём снова.
        return;
    };

    let Ok(actual) = u.values() else {
        return;
    };

    // ⚠️ Плагин ещё не заведён - он не отдаёт своих ручек вовсе. Тогда и
    // применять некуда: подождём, пока появится.
    if actual.is_empty() {
        return;
    }

    // ⚠️ Собираем ИМЕНА разошедшихся, а не просто «да/нет». Сообщение «плагин
    // разошёлся» без имени бесполезно: сверка может не сходиться сутками, а по
    // журналу не понять, какая ручка не берётся. Один раз уже поймали.
    let diverged: Vec<String> = desired
        .iter()
        .filter_map(|(name, desired)| match actual.get(name) {
            None => Some(format!("{name}: плагин её не знает")),
            Some(present) if (present - desired).abs() > 1e-4 => {
                Some(format!("{name}: хотим {desired}, там {present}"))
            }
            Some(_) => None,
        })
        .collect();

    if diverged.is_empty() {
        if previous.take().is_some() {
            eprintln!("sonare-audiod: плагин сошёлся с желаемым");
        }
        return;
    }

    // ⚠️ Не больше четырёх имён: расхождение обычно идёт разом по всем ручкам
    // (плагин пересоздался), и стена из двадцати шести строк ничего не добавляет.
    let count = diverged.len();
    let seen = diverged
        .iter()
        .take(4)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    let more = if count > 4 {
        format!(" и ещё {}", count - 4)
    } else {
        String::new()
    };
    let report = format!("{seen}{more}");
    if previous.as_deref() != Some(report.as_str()) {
        eprintln!("sonare-audiod: выставляю заново - {report}");
        *previous = Some(report);
    }
    if let Err(e) = u.apply(target, &desired, snapshot.bypassed()) {
        eprintln!("sonare-audiod: не приложить: {e}");
    }
}

/// Приложить желаемое к плагину.
fn apply(
    target: &AudioTarget,
    state: &Arc<Mutex<State>>,
    settings: &Arc<Steering>,
    content: &Arc<Mutex<Content>>,
    held: &Arc<Mutex<Orientation>>,
) {
    let snapshot = match state.lock() {
        Ok(s) => s.clone(),
        Err(e) => {
            eprintln!("sonare-audiod: состояние испорчено: {e}");
            return;
        }
    };
    let what = content.lock().map(|c| *c).unwrap_or_default();
    let held = held.lock().map(|o| *o).unwrap_or_default();
    let (desired, _) = compose_with_steering(&snapshot, settings, what, held);

    // ⚠️ Узел ищем каждый раз заново: его номер меняется при перезапуске
    // PipeWire, и запомненный устарел бы молча.
    //
    // ⚠️ О неудаче ГОВОРИМ, а не глотаем. Первая написанная мной сверка молчала
    // при любой беде - и служба «работала», не применяя ничего. Ровно тот
    // молчаливый отказ, из-за которого разбор всего этого и затянулся.
    match Control::find(target) {
        Ok(u) => match u.apply(target, &desired, snapshot.bypassed()) {
            Ok(()) => {}
            Err(e) => eprintln!("sonare-audiod: не приложить: {e}"),
        },
        Err(e) => eprintln!("sonare-audiod: не найти обработку: {e}"),
    }
}

/// Обслужить одного собеседника.
fn handle_client(
    conn: UnixStream,
    target: &AudioTarget,
    state: &Arc<Mutex<State>>,
    settings: &Arc<Steering>,
    content: &Arc<Mutex<Content>>,
    held: &Arc<Mutex<Orientation>>,
    presets: &Arc<Mutex<Presets>>,
) -> std::io::Result<()> {
    let for_reading = conn.try_clone()?;
    let mut writer = conn;
    let reader = BufReader::new(for_reading);

    // ⚠️ Состояние отдаём СРАЗУ, не дожидаясь просьбы: собеседник ничего не
    // хранит и без этого ему нечего рисовать.
    send(&mut writer, state, settings, content, held, presets)?;

    for line in reader.lines() {
        let line = line?;

        match Request::parse(&line) {
            Ok(request) => {
                execute(request, target, state, settings, content, held, presets);
                send(&mut writer, state, settings, content, held, presets)?;
            }
            Err(why) => {
                // ⚠️ Жалуемся, но связь не рвём: одна кривая строка не повод
                // терять собеседника.
                eprintln!("sonare-audiod: не понял: {why}");
            }
        }
    }

    Ok(())
}

fn execute(
    request: Request,
    target: &AudioTarget,
    state: &Arc<Mutex<State>>,
    settings: &Arc<Steering>,
    content: &Arc<Mutex<Content>>,
    held: &Arc<Mutex<Orientation>>,
    presets: &Arc<Mutex<Presets>>,
) {
    {
        let Ok(mut s) = state.lock() else { return };

        match request {
            Request::State => return,
            Request::Set { name, value } => {
                if !s.set(&name, value) {
                    eprintln!("sonare-audiod: незнакомая ручка «{name}»");
                    return;
                }
            }
            Request::Bypass(yes) => s.set_bypass(yes),
            Request::Steering(yes) => s.set_steering(yes),
            Request::Reset => s.reset(),
            Request::Preset(name) => {
                let values = presets.lock().map(|p| p.values(&name)).unwrap_or_default();
                if values.is_empty() {
                    eprintln!("sonare-audiod: нет пресета «{name}»");
                    return;
                }
                if !s.apply_preset(&values) {
                    eprintln!("sonare-audiod: пресет «{name}» ничего не выставил");
                    return;
                }
                eprintln!("sonare-audiod: взят пресет «{name}»");
            }
            Request::SavePreset { name, label } => {
                let bands = s.bands();
                match Presets::save(&name, &label, &bands) {
                    Ok(path) => {
                        eprintln!(
                            "sonare-audiod: пресет «{name}» сохранён в {}",
                            path.display()
                        );
                        // ⚠️ Перечитываем сразу: иначе окно не увидит нового
                        // пресета до перезапуска службы.
                        if let Ok(mut mesto) = presets.lock() {
                            let (fresh, _) = Presets::read();
                            *mesto = fresh;
                        }
                    }
                    Err(e) => eprintln!("sonare-audiod: не сохранить пресет: {e}"),
                }
                return;
            }
        }

        if let Err(e) = s.save() {
            eprintln!("sonare-audiod: не сохранить состояние: {e}");
        }
    }

    apply(target, state, settings, content, held);
}

fn send(
    dest: &mut UnixStream,
    state: &Arc<Mutex<State>>,
    settings: &Arc<Steering>,
    content: &Arc<Mutex<Content>>,
    held: &Arc<Mutex<Orientation>>,
    presets: &Arc<Mutex<Presets>>,
) -> std::io::Result<()> {
    let snapshot = match state.lock() {
        Ok(s) => s.clone(),
        Err(_) => return Ok(()),
    };
    let what = content.lock().map(|c| *c).unwrap_or_default();
    let held = held.lock().map(|o| *o).unwrap_or_default();
    let (_, steers) = compose_with_steering(&snapshot, settings, what, held);

    let snapshot = crate::protocol::format_snapshot(&Snapshot {
        bypassed: snapshot.bypassed(),
        steered: snapshot.steered(),
        content: what.name().to_string(),
        // ⚠️ Отдаём ЖЕЛАЕМОЕ ЧЕЛОВЕКОМ, а не итог: ползунок в окне должен стоять
        // там, где его поставили. Что подменило наведение - отдельным списком.
        values: snapshot.list(),
        steers,
        presets: presets.lock().map(|p| p.list()).unwrap_or_default(),
    });
    dest.write_all(snapshot.as_bytes())?;
    dest.flush()
}

#[cfg(test)]
#[path = "service.tests.rs"]
mod tests;
