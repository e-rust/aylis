//! O dia da semana do `Date`.

use aylis_core::Date;

#[test]
fn the_weekday_goes_from_sunday_0_to_saturday_6() {
    for (y, m, d, expected) in [
        (1970, 1, 1, 4),   // quinta, o dia zero
        (1969, 12, 31, 3), // quarta: antes de 1970 também
        (1900, 1, 1, 1),   // segunda (1900 não foi bissexto)
        (2000, 1, 1, 6),   // sábado
        (2024, 2, 29, 4),  // quinta, num ano bissexto
        (2026, 12, 20, 0), // domingo
        (2026, 12, 23, 3), // quarta
    ] {
        assert_eq!(Date::new(y, m, d).unwrap().weekday(), expected, "{y}-{m}-{d}");
    }
    // Um dia depois do outro, por dois séculos, sem pular nenhum.
    let weekday = |days| Date::from_days(days).unwrap().weekday();
    for days in -40_000..40_000 {
        assert_eq!(weekday(days + 1), (weekday(days) + 1) % 7);
    }
}
