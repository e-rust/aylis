//! Os formatos da região do sistema (`aylis_core::platform::system_formats`): no Windows, as
//! "Configurações regionais" (`GetLocaleInfoEx`); no Linux, o `LC_NUMERIC`, o `LC_TIME` e o
//! `LC_MONETARY` (os formatos do idioma da região deles); no macOS, o `NSLocale` atual (o que a
//! pessoa escolheu em Ajustes do Sistema → Geral → Idioma e Região), com o formato curto de data
//! do `NSDateFormatter` e o primeiro dia da semana do `NSCalendar`. No celular e no navegador,
//! nada (vale o idioma do app).

use aylis_core::platform::LocaleInfo;

/// Os formatos da região do sistema agora (lidos a cada chamada: a pessoa pode mudar nas
/// configurações com o app aberto, e o próximo `set_language` pega).
pub fn system_formats() -> Option<LocaleInfo> {
    read()
}

#[cfg(windows)]
fn read() -> Option<LocaleInfo> {
    use windows::Win32::Globalization::{
        GetLocaleInfoEx, LOCALE_ICURRENCY, LOCALE_IFIRSTDAYOFWEEK, LOCALE_SCURRENCY, LOCALE_SDECIMAL, LOCALE_SGROUPING, LOCALE_SNAME, LOCALE_SSHORTDATE, LOCALE_STHOUSAND,
    };
    let get = |kind: u32| -> Option<String> {
        let mut buffer = [0u16; 128];
        // SAFETY: `None` é o usuário atual (LOCALE_NAME_USER_DEFAULT) e o buffer tem o tamanho
        // que a chamada recebe; ela devolve quantos caracteres escreveu, com o zero do fim.
        let n = unsafe { GetLocaleInfoEx(None, kind, Some(&mut buffer)) };
        (n > 1).then(|| String::from_utf16_lossy(&buffer[..n as usize - 1]))
    };
    // A base: o idioma da região (os nomes e o que o Windows não dá aqui).
    let base = LocaleInfo::for_language(&get(LOCALE_SNAME)?);
    let decimal = get(LOCALE_SDECIMAL).and_then(|s| s.chars().next()).unwrap_or(base.decimal_separator);
    // Sem separador de milhar (o texto vazio): fica um espaço fino que não quebra.
    let thousands = get(LOCALE_STHOUSAND).map(|s| s.chars().next().unwrap_or('\u{202F}')).unwrap_or(base.thousand_separator);
    // `3;0` (de três em três), `3;2;0` (o indiano), `3` (só o primeiro grupo).
    let grouping = get(LOCALE_SGROUPING).map(|g| {
        let sizes: Vec<u8> = g.split(';').filter_map(|p| p.trim().parse().ok()).collect();
        let first = sizes.first().copied().filter(|n| *n > 0).unwrap_or(3);
        let rest = sizes.get(1).copied().filter(|n| *n > 0).unwrap_or(first);
        [first, rest]
    });
    let date = get(LOCALE_SSHORTDATE).and_then(|p| LocaleInfo::date_pattern_from_system(&p));
    // 0: `$1`; 1: `1$`; 2: `$ 1`; 3: `1 $`.
    let after = get(LOCALE_ICURRENCY).and_then(|v| v.parse::<u8>().ok()).map(|v| v == 1 || v == 3);
    // 0 = segunda ... 6 = domingo; o Aylis conta do domingo.
    let first_day = get(LOCALE_IFIRSTDAYOFWEEK).and_then(|v| v.parse::<u8>().ok()).filter(|v| *v <= 6).map(|v| (v + 1) % 7);
    Some(LocaleInfo {
        decimal_separator: decimal,
        thousand_separator: thousands,
        grouping: grouping.unwrap_or(base.grouping),
        short_date_format: date.unwrap_or_else(|| base.short_date_format.clone()),
        currency_symbol: get(LOCALE_SCURRENCY).unwrap_or_else(|| base.currency_symbol.clone()),
        currency_after: after.unwrap_or(base.currency_after),
        first_day_of_week: first_day.unwrap_or(base.first_day_of_week),
        ..base
    })
}

/// O Linux: o idioma de cada área (`de_DE.UTF-8`), na ordem do `setlocale` (`LC_ALL` vence, o
/// `LANG` é a reserva). Sem nenhum (ou `C`/`POSIX`), nada.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn read() -> Option<LocaleInfo> {
    let tag = |area: &str| -> Option<String> {
        ["LC_ALL", area, "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .map(|v| v.split(['.', '@']).next().unwrap_or_default().to_string())
            .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
    };
    let (numeric, time, money) = (tag("LC_NUMERIC"), tag("LC_TIME"), tag("LC_MONETARY"));
    if numeric.is_none() && time.is_none() && money.is_none() {
        return None;
    }
    let of = |t: &Option<String>| t.as_deref().map(LocaleInfo::for_language);
    let base = of(&numeric).or_else(|| of(&time)).or_else(|| of(&money))?;
    let time = of(&time).unwrap_or_else(|| base.clone());
    let money = of(&money).unwrap_or_else(|| base.clone());
    Some(LocaleInfo {
        short_date_format: time.short_date_format,
        long_time_format: time.long_time_format,
        first_day_of_week: time.first_day_of_week,
        currency_symbol: money.currency_symbol,
        currency_after: money.currency_after,
        ..base
    })
}

/// O macOS: o `NSLocale.currentLocale` (os separadores e a moeda), o formato curto de data do
/// `NSDateFormatter` nessa região (o padrão do ICU, `dd/MM/y`) e o `firstWeekday` do calendário
/// atual (1 = domingo).
#[cfg(target_os = "macos")]
fn read() -> Option<LocaleInfo> {
    use objc2::rc::autoreleasepool;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    type Object = *mut AnyObject;
    /// Um `NSString` (ou nulo) em texto.
    ///
    /// # Safety
    /// `value` é nulo ou um `NSString` válido.
    unsafe fn text(value: Object) -> Option<String> {
        if value.is_null() {
            return None;
        }
        // SAFETY: o contrato; o `UTF8String` do `NSString`.
        let utf8: *const std::ffi::c_char = unsafe { msg_send![value, UTF8String] };
        // SAFETY: o texto C do objeto, válido enquanto ele existir.
        (!utf8.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(utf8) }.to_string_lossy().into_owned())
    }
    autoreleasepool(|_| {
        // SAFETY: as classes do Foundation e os métodos documentados, com os tipos de retorno
        // deles; os objetos novos (`alloc`/`init`) são soltos no fim (`release`); os nulos são
        // conferidos antes de usar.
        unsafe {
            let locale: Object = msg_send![class!(NSLocale), currentLocale];
            if locale.is_null() {
                return None;
            }
            let identifier = text(msg_send![locale, localeIdentifier])?;
            let base = LocaleInfo::for_language(&identifier);
            let decimal = text(msg_send![locale, decimalSeparator]).and_then(|s| s.chars().next()).unwrap_or(base.decimal_separator);
            // Sem separador de milhar (o texto vazio): o espaço fino que não quebra.
            let thousands = text(msg_send![locale, groupingSeparator]).map(|s| s.chars().next().unwrap_or('\u{202F}')).unwrap_or(base.thousand_separator);
            let currency = text(msg_send![locale, currencySymbol]).filter(|s| !s.is_empty()).unwrap_or_else(|| base.currency_symbol.clone());
            // O formato curto de data (`NSDateFormatterShortStyle` = 1, sem hora).
            let formatter: Object = msg_send![class!(NSDateFormatter), alloc];
            let formatter: Object = msg_send![formatter, init];
            let date = if formatter.is_null() {
                None
            } else {
                let _: () = msg_send![formatter, setLocale: locale];
                let _: () = msg_send![formatter, setDateStyle: 1usize];
                let _: () = msg_send![formatter, setTimeStyle: 0usize];
                let pattern = text(msg_send![formatter, dateFormat]);
                let _: () = msg_send![formatter, release];
                pattern.and_then(|p| LocaleInfo::date_pattern_from_system(&p))
            };
            // A moeda depois do número: o `¤` depois dos dígitos no formato da moeda
            // (`NSNumberFormatterCurrencyStyle` = 2).
            let money: Object = msg_send![class!(NSNumberFormatter), alloc];
            let money: Object = msg_send![money, init];
            let after = if money.is_null() {
                None
            } else {
                let _: () = msg_send![money, setLocale: locale];
                let _: () = msg_send![money, setNumberStyle: 2usize];
                let pattern = text(msg_send![money, positiveFormat]);
                let _: () = msg_send![money, release];
                pattern.and_then(|p| Some(p.find('¤')? > p.find(['#', '0'])?))
            };
            let calendar: Object = msg_send![class!(NSCalendar), currentCalendar];
            let first_day = if calendar.is_null() {
                None
            } else {
                let day: usize = msg_send![calendar, firstWeekday];
                (1..=7).contains(&day).then(|| (day - 1) as u8)
            };
            Some(LocaleInfo {
                decimal_separator: decimal,
                thousand_separator: thousands,
                short_date_format: date.unwrap_or_else(|| base.short_date_format.clone()),
                currency_symbol: currency,
                currency_after: after.unwrap_or(base.currency_after),
                first_day_of_week: first_day.unwrap_or(base.first_day_of_week),
                ..base
            })
        }
    })
}

#[cfg(not(any(windows, target_os = "macos", all(target_os = "linux", not(target_os = "android")))))]
fn read() -> Option<LocaleInfo> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    /// A região desta máquina chega com separadores diferentes e uma data com os três campos.
    #[test]
    fn the_windows_region_is_read() {
        let formats = super::system_formats().expect("o Windows sempre tem uma região");
        assert_ne!(formats.decimal_separator, formats.thousand_separator);
        let date = &formats.short_date_format;
        assert!(date.contains("dd") && date.contains("mm") && date.contains("yyyy"), "{date}");
        assert!(formats.first_day_of_week <= 6);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod mac_tests {
    /// A região do Mac chega com separadores diferentes e uma data com os três campos.
    #[test]
    #[ignore = "precisa do macOS (a VM do macOS)"]
    fn the_mac_region_is_read() {
        let formats = super::system_formats().expect("o macOS sempre tem uma região");
        assert_ne!(formats.decimal_separator, formats.thousand_separator);
        let date = &formats.short_date_format;
        assert!(date.contains("dd") && date.contains("mm") && date.contains("yyyy"), "{date}");
        assert!(formats.first_day_of_week <= 6);
    }
}
