//! Служба обработки звука.
//!
//! Запускается как служба пользователя; сокет - в его же каталоге времени
//! работы. Разбор устройства - в `lib.rs`.

fn main() {
    if let Err(e) = sonare_audiod::service::serve() {
        eprintln!("sonare-audiod: не служить: {e}");
        std::process::exit(1);
    }
}
