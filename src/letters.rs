use crate::{
    catalog::Currency,
    error::{GreenterError, Result},
    model::Legend,
    ubl::rounded,
};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;

const UNITS: [&str; 16] = [
    "CERO", "UNO", "DOS", "TRES", "CUATRO", "CINCO", "SEIS", "SIETE", "OCHO", "NUEVE", "DIEZ",
    "ONCE", "DOCE", "TRECE", "CATORCE", "QUINCE",
];
const TEENS: [&str; 4] = ["DIECISÉIS", "DIECISIETE", "DIECIOCHO", "DIECINUEVE"];
const VEINTI: [&str; 9] = [
    "UNO", "DÓS", "TRÉS", "CUATRO", "CINCO", "SÉIS", "SIETE", "OCHO", "NUEVE",
];
const TENS: [&str; 10] = [
    "",
    "",
    "VEINTE",
    "TREINTA",
    "CUARENTA",
    "CINCUENTA",
    "SESENTA",
    "SETENTA",
    "OCHENTA",
    "NOVENTA",
];
const HUNDREDS: [&str; 10] = [
    "",
    "CIENTO",
    "DOSCIENTOS",
    "TRESCIENTOS",
    "CUATROCIENTOS",
    "QUINIENTOS",
    "SEISCIENTOS",
    "SETECIENTOS",
    "OCHOCIENTOS",
    "NOVECIENTOS",
];

/// Converts an amount to the text used by SUNAT legend `1000`, for example
/// `SON CIENTO DIECIOCHO CON 00/100 SOLES`.
#[deprecated(
    since = "0.8.2",
    note = "use `amount_in_words_currency` to avoid silent negative amounts"
)]
pub fn amount_in_words(amount: Decimal, currency_code: &str) -> String {
    amount_in_words_raw(amount, currency_code)
}

fn amount_in_words_raw(amount: Decimal, currency_code: &str) -> String {
    let amount = rounded(amount.max(Decimal::ZERO));
    let integer = amount.trunc();
    let cents = rounded((amount - integer) * Decimal::from(100));
    let integer = integer.to_u64().unwrap_or_default();
    let cents = cents.to_u64().unwrap_or_default();
    let words = if integer == 0 {
        "CERO".to_owned()
    } else {
        integer_to_words(integer)
    };
    format!(
        "SON {words} CON {cents:02}/100 {}",
        currency_name(currency_code)
    )
}

/// Builds the SUNAT legend `1000` with the amount in words.
#[deprecated(
    since = "0.8.2",
    note = "use `legend_1000_currency` to avoid silent negative amounts"
)]
pub fn legend_1000(amount: Decimal, currency_code: &str) -> Legend {
    Legend {
        code: "1000".into(),
        value: amount_in_words_raw(amount, currency_code),
    }
}

/// Typed variant of [`amount_in_words`] that rejects negative amounts.
pub fn amount_in_words_currency(amount: Decimal, currency: Currency) -> Result<String> {
    if amount.is_sign_negative() {
        return Err(GreenterError::Validation(
            "amount in words cannot be negative".into(),
        ));
    }
    Ok(amount_in_words_raw(amount, currency.code()))
}

/// Typed variant of [`legend_1000`] that rejects negative amounts.
pub fn legend_1000_currency(amount: Decimal, currency: Currency) -> Result<Legend> {
    Ok(Legend {
        code: "1000".into(),
        value: amount_in_words_currency(amount, currency)?,
    })
}

fn currency_name(code: &str) -> &str {
    match code {
        "PEN" => "SOLES",
        "USD" => "DÓLARES AMERICANOS",
        "EUR" => "EUROS",
        other => other,
    }
}

fn integer_to_words(value: u64) -> String {
    if value >= 1_000_000_000_000 {
        return "MONTO FUERA DE RANGO".into();
    }
    if value == 0 {
        return String::new();
    }
    if value < 1_000 {
        return under_1000(value as u16);
    }
    if value < 1_000_000 {
        let thousands = value / 1_000;
        let rest = value % 1_000;
        let prefix = if thousands == 1 {
            "MIL".to_owned()
        } else {
            format!("{} MIL", apocopate(&under_1000(thousands as u16)))
        };
        join(prefix, integer_to_words(rest))
    } else {
        let millions = value / 1_000_000;
        let rest = value % 1_000_000;
        let prefix = if millions == 1 {
            "UN MILLÓN".to_owned()
        } else {
            format!("{} MILLONES", apocopate(&integer_to_words(millions)))
        };
        join(prefix, integer_to_words(rest))
    }
}

fn join(prefix: String, rest: String) -> String {
    if rest.is_empty() {
        prefix
    } else {
        format!("{prefix} {rest}")
    }
}

fn apocopate(value: &str) -> String {
    if value == "VEINTIUNO" {
        "VEINTIÚN".to_owned()
    } else if let Some(stem) = value.strip_suffix("UNO") {
        format!("{stem}UN")
    } else {
        value.to_owned()
    }
}

fn under_1000(value: u16) -> String {
    if value == 100 {
        return "CIEN".to_owned();
    }
    let hundreds = value / 100;
    let rest = value % 100;
    if hundreds == 0 {
        return under_100(rest);
    }
    let prefix = HUNDREDS[hundreds as usize];
    if rest == 0 {
        prefix.to_owned()
    } else {
        format!("{prefix} {}", under_100(rest))
    }
}

fn under_100(value: u16) -> String {
    if value < 16 {
        return UNITS[value as usize].to_owned();
    }
    if value < 20 {
        return TEENS[(value - 16) as usize].to_owned();
    }
    if value < 30 {
        if value == 20 {
            return "VEINTE".to_owned();
        }
        return format!("VEINTI{}", VEINTI[(value - 21) as usize]);
    }
    let tens = value / 10;
    let unit = value % 10;
    if unit == 0 {
        TENS[tens as usize].to_owned()
    } else {
        format!("{} Y {}", TENS[tens as usize], UNITS[unit as usize])
    }
}

#[cfg(test)]
#[allow(deprecated)]
mod tests {
    use super::{amount_in_words, legend_1000};
    use rust_decimal_macros::dec;

    #[test]
    fn writes_common_amounts_in_words() {
        assert_eq!(
            amount_in_words(dec!(118), "PEN"),
            "SON CIENTO DIECIOCHO CON 00/100 SOLES"
        );
        assert_eq!(
            amount_in_words(dec!(118.50), "PEN"),
            "SON CIENTO DIECIOCHO CON 50/100 SOLES"
        );
        assert_eq!(amount_in_words(dec!(0), "PEN"), "SON CERO CON 00/100 SOLES");
        assert_eq!(
            amount_in_words(dec!(21), "PEN"),
            "SON VEINTIUNO CON 00/100 SOLES"
        );
        assert_eq!(
            amount_in_words(dec!(21000), "PEN"),
            "SON VEINTIÚN MIL CON 00/100 SOLES"
        );
        assert_eq!(
            amount_in_words(dec!(1000000), "PEN"),
            "SON UN MILLÓN CON 00/100 SOLES"
        );
        assert_eq!(
            amount_in_words(dec!(100), "PEN"),
            "SON CIEN CON 00/100 SOLES"
        );
        assert_eq!(
            amount_in_words(dec!(16), "PEN"),
            "SON DIECISÉIS CON 00/100 SOLES"
        );
    }

    #[test]
    fn rounds_cents_half_up_and_labels_currency() {
        assert_eq!(
            amount_in_words(dec!(0.125), "PEN"),
            "SON CERO CON 13/100 SOLES"
        );
        assert_eq!(
            amount_in_words(dec!(10.50), "USD"),
            "SON DIEZ CON 50/100 DÓLARES AMERICANOS"
        );
        assert_eq!(
            amount_in_words(dec!(10.50), "EUR"),
            "SON DIEZ CON 50/100 EUROS"
        );
    }

    #[test]
    fn builds_the_legend_1000() {
        let legend = legend_1000(dec!(118), "PEN");
        assert_eq!(legend.code, "1000");
        assert_eq!(legend.value, "SON CIENTO DIECIOCHO CON 00/100 SOLES");
    }

    #[test]
    fn typed_helpers_reject_negative_amounts() {
        use crate::catalog::Currency;

        assert!(super::amount_in_words_currency(dec!(-1), Currency::Pen).is_err());
        assert_eq!(
            super::amount_in_words_currency(dec!(118), Currency::Pen).unwrap(),
            "SON CIENTO DIECIOCHO CON 00/100 SOLES"
        );
        let legend = super::legend_1000_currency(dec!(118), Currency::Usd).unwrap();
        assert_eq!(
            legend.value,
            "SON CIENTO DIECIOCHO CON 00/100 DÓLARES AMERICANOS"
        );
    }
}
