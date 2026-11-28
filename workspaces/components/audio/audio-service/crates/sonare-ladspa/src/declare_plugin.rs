/// Объявить обработчик плагином: вывести наружу `ladspa_descriptor`.
///
/// ⚠️ Собранный описатель хранится в `OnceLock` **вызывающего крейта**, а не внутри
/// этого. Причина не вкусовая: статические величины внутри обобщённой подпрограммы
/// в Rust общие для всех её воплощений, и два разных обработчика в одной
/// библиотеке молча делили бы один описатель.
#[macro_export]
macro_rules! declare_plugin {
    ($kind:ty) => {
        static SOBRANNOE: ::std::sync::OnceLock<
            ::core::option::Option<$crate::assembly::Assembled>,
        > = ::std::sync::OnceLock::new();

        /// Точка входа, которую ищет хост в библиотеке.
        ///
        /// # Безопасность
        ///
        /// Зовётся хостом. Возвращает либо годный описатель, живущий до конца
        /// работы процесса, либо пустоту.
        #[unsafe(no_mangle)]
        pub extern "C" fn ladspa_descriptor(
            id: ::core::ffi::c_ulong,
        ) -> *const $crate::abi::LADSPA_Descriptor {
            if id != 0 {
                return ::core::ptr::null();
            }
            match SOBRANNOE.get_or_init($crate::assembly::build::<$kind>) {
                ::core::option::Option::Some(s) => s.descriptor(),
                ::core::option::Option::None => ::core::ptr::null(),
            }
        }
    };
}
