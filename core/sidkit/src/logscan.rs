/// Декодує фрагмент, зберігаючи оригінал у результаті.
pub fn decode_fragment(log: String) -> String {
    let decoded = process(&log);
    format!("{} / оригінал: {}", decoded, log)
}

fn process(s: &str) -> String {
    s.to_uppercase()
}

/// Результат позичений з одного із входів і не може пережити жоден із них.
/// За однакової довжини повертає перший аргумент.
pub fn pick_longer_coordinate<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() {
        a
    } else {
        b
    }
}

/// Обробляє фрагменти без зайвих копій вхідних рядків.
pub fn decode_all(fragments: Vec<String>) -> Vec<String> {
    fragments.iter().map(|f| f.to_uppercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_fragment_smoke() {
        assert_eq!(
            decode_fragment("sector-a4-hotel".into()),
            "SECTOR-A4-HOTEL / оригінал: sector-a4-hotel"
        );
    }

    #[test]
    fn picks_longer_and_first_on_tie() {
        let a = String::from("50.45N");
        let b = String::from("30.5234E");
        assert!(std::ptr::eq(pick_longer_coordinate(&a, &b), b.as_str()));
        assert!(std::ptr::eq(pick_longer_coordinate(&b, &a), b.as_str()));
        let equal = String::from("00.0000N");
        assert!(std::ptr::eq(pick_longer_coordinate(&b, &equal), b.as_str()));
        assert_eq!(pick_longer_coordinate("", ""), "");
    }

    #[test]
    fn decode_all_keeps_order_unicode_and_empty_inputs() {
        assert_eq!(
            decode_all(vec!["a1".into(), "координати".into(), "".into()]),
            vec!["A1", "КООРДИНАТИ", ""]
        );
        assert!(decode_all(vec![]).is_empty());
    }
}
