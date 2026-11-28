//! Что сейчас играет: музыка, видео, речь или неизвестно.
//!
//! У стока это `mi-*` — пять выключателей **наведения**:
//!
//! ```text
//!     mi-dv-leveler-steering-enable            вести автоуровень
//!     mi-ieq-steering-enable                   вести сведение к цели
//!     mi-surround-compressor-steering-enable   вести сжатие окружения
//!     mi-adaptive-virtualizer-steering-enable  вести виртуализатор
//!     mi-virtualizer-binaural-steering-enable  (false во всех 24 случаях)
//! ```
//!
//! Включены только в профиле `Dynamic`. Сам алгоритм разбор не даёт — но даёт
//! кое-что поважнее:
//!
//! ⚠️ **Сток определял содержимое НЕ по звуку.** Он смотрел в
//! `audioeffect_whitelist.xml` — таблицу из 26 музыкальных и 24 видео приложений
//! по именам пакетов — и выбирал режим по тому, какое приложение играет.
//! Приложения не из списка получали режим по умолчанию.
//!
//! ## Что можем мы
//!
//! Померено на планшете: у потоков PipeWire есть `media.role` (`pw-play` сам
//! выставил `Music`), `application.name`, `media.category`, `node.name`. То есть
//! стоковый путь нам открыт целиком, и даже удобнее: не надо разбирать имена
//! пакетов Android.
//!
//! ⚠️ Но у него есть изъян, которого у стока не было заметно: закрытый список
//! бесполезен для **обозревателя**. Один и тот же браузер играет и музыку, и
//! кино, и разговор — а имя у него одно.
//!
//! Потому опираемся на два источника сразу:
//!
//! | источник | когда надёжен | где живёт |
//! |---|---|---|
//! | свойства потока | когда приложение их выставило | здесь |
//! | сам сигнал | всегда | в обнаружителе речи, ступень `speech` |
//!
//! Здесь — только первый. Второй уже написан и работает внутри обработки сам:
//! усиление речи даётся по мере похожести на речь, а не по имени приложения.

/// Что играет.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Content {
    /// Ничего не играет.
    #[default]
    Silence,
    /// Не удалось определить. ⚠️ Отдельно от тишины: наводить нельзя в обоих
    /// случаях, но человеку это разные вести.
    Unknown,
    Music,
    Video,
    /// Разговор: связь, голосовые сообщения.
    Speech,
}

impl Content {
    /// Как назвать человеку.
    pub fn name(&self) -> &'static str {
        match self {
            Content::Silence => "тишина",
            Content::Unknown => "неизвестно",
            Content::Music => "музыка",
            Content::Video => "видео",
            Content::Speech => "речь",
        }
    }

    /// Разобрать имя обратно. Для обмена по сокету.
    pub fn by_name(name: &str) -> Option<Self> {
        Some(match name.trim() {
            "тишина" => Content::Silence,
            "неизвестно" => Content::Unknown,
            "музыка" => Content::Music,
            "видео" => Content::Video,
            "речь" => Content::Speech,
            _ => return None,
        })
    }

    /// Насколько уверенно можно наводить. Тишина и неизвестное - нельзя.
    pub fn can_steer(&self) -> bool {
        matches!(self, Content::Music | Content::Video | Content::Speech)
    }
}

/// Один играющий поток: то немногое, что нам от него нужно.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stream {
    /// `media.role`: `Music`, `Movie`, `Video`, `Communication`, `Notification`…
    pub role: String,
    /// `application.name` или `node.name`.
    pub application: String,
    /// Играет ли он прямо сейчас.
    pub playing: bool,
}

/// Списки приложений по видам содержимого.
///
/// ⚠️ Пустые по умолчанию и наполняются из настройки. Своего списка мы не
/// сочиняем: на планшете сейчас не установлено ни одного проигрывателя, так что
/// любой наш список был бы выдумкой, а не наблюдением.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppLists {
    pub music: Vec<String>,
    pub video: Vec<String>,
    pub speech: Vec<String>,
}

impl AppLists {
    fn find(&self, application: &str) -> Option<Content> {
        let lower = application.to_lowercase();
        let present = |list: &[String]| list.iter().any(|i| lower.contains(&i.to_lowercase()));

        if present(&self.speech) {
            Some(Content::Speech)
        } else if present(&self.video) {
            Some(Content::Video)
        } else if present(&self.music) {
            Some(Content::Music)
        } else {
            None
        }
    }
}

/// Определить содержимое по играющим потокам.
///
/// ⚠️ Порядок предпочтения при нескольких потоках: речь > видео > музыка.
/// Разговор перебивает всё - под него и подстраиваться важнее всего. Видео
/// перебивает музыку: если играет и то и другое, музыка тут скорее фон.
pub fn detect(streams: &[Stream], lists: &AppLists) -> Content {
    let playing: Vec<&Stream> = streams.iter().filter(|p| p.playing).collect();
    if playing.is_empty() {
        return Content::Silence;
    }

    let mut found = Vec::new();
    for p in playing {
        // ⚠️ Оповещения пропускаем совсем. Они коротки и играют поверх всего;
        // подстраивать под них обработку значило бы дёргать её на каждый звонок.
        if looks_like_notification(&p.role) {
            continue;
        }
        if let Some(kind) = by_role(&p.role).or_else(|| lists.find(&p.application)) {
            found.push(kind);
        }
    }

    for preferred in [Content::Speech, Content::Video, Content::Music] {
        if found.contains(&preferred) {
            return preferred;
        }
    }

    // ⚠️ Играет, но чем - не знаем. Это НЕ тишина: наводить нельзя, но и
    // сказать «ничего не играет» было бы неправдой.
    Content::Unknown
}

/// Вид по `media.role`. Имена - те, что приняты в PulseAudio и PipeWire.
fn by_role(role: &str) -> Option<Content> {
    match role.trim().to_lowercase().as_str() {
        "music" => Some(Content::Music),
        "movie" | "video" => Some(Content::Video),
        // ⚠️ `Game` считаем видео, а не отдельным видом: по обработке игра ближе
        // к кино, чем к музыке, а заводить пятый вид ради этого незачем.
        "game" => Some(Content::Video),
        "phone" | "communication" => Some(Content::Speech),
        _ => None,
    }
}

fn looks_like_notification(role: &str) -> bool {
    matches!(
        role.trim().to_lowercase().as_str(),
        "event" | "notification" | "a11y"
    )
}

#[cfg(test)]
#[path = "content.tests.rs"]
mod tests;
