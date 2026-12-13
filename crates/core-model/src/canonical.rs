//! The canonical JSON encoding of `docs/format/project-v1.md`: byte for byte what Python writes
//! with `json.dumps(doc, indent=2, ensure_ascii=False) + "\n"`.

/// A JSON value with its key order fixed by the writer's caller.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum J {
    Null,
    Bool(bool),
    Int(i128),
    Real(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub(crate) fn obj(fields: Vec<(&str, J)>) -> J {
        J::Obj(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }
}

/// The whole file: the value, then a newline.
pub(crate) fn write_document(value: &J) -> String {
    let mut out = String::new();
    write_value(&mut out, value, 0);
    out.push('\n');
    out
}

fn indent(out: &mut String, level: usize) {
    out.push('\n');
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn write_value(out: &mut String, value: &J, level: usize) {
    match value {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Int(i) => out.push_str(&i.to_string()),
        J::Real(x) => out.push_str(&python_float_repr(*x)),
        J::Str(s) => write_string(out, s),
        J::Arr(items) if items.is_empty() => out.push_str("[]"),
        J::Obj(fields) if fields.is_empty() => out.push_str("{}"),
        J::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                indent(out, level + 1);
                write_value(out, item, level + 1);
            }
            indent(out, level);
            out.push(']');
        }
        J::Obj(fields) => {
            out.push('{');
            for (i, (key, item)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                indent(out, level + 1);
                write_string(out, key);
                out.push_str(": ");
                write_value(out, item, level + 1);
            }
            indent(out, level);
            out.push('}');
        }
    }
}

/// Python's `json` escaping with `ensure_ascii=False`.
fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Python's `repr(float)` for a finite value: shortest round-trip digits, positional notation for
/// decimal exponents -4 to 15, scientific outside that with a signed exponent of at least two digits.
pub(crate) fn python_float_repr(x: f64) -> String {
    debug_assert!(x.is_finite());
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0" } else { "0.0" }.to_owned();
    }
    let (digits, exp) = python_digits(x.abs());
    let sign = if x.is_sign_negative() { "-" } else { "" };
    let mut out = String::from(sign);
    if !(-4..16).contains(&exp) {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push_str(&format!(
            "e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        ));
    } else if exp < 0 {
        out.push_str("0.");
        for _ in 0..(-exp - 1) {
            out.push('0');
        }
        out.push_str(&digits);
    } else {
        let int_len = exp as usize + 1;
        if digits.len() <= int_len {
            out.push_str(&digits);
            for _ in digits.len()..int_len {
                out.push('0');
            }
            out.push_str(".0");
        } else {
            out.push_str(&digits[..int_len]);
            out.push('.');
            out.push_str(&digits[int_len..]);
        }
    }
    out
}

/// Python's shortest digits and decimal exponent of the first digit, for `x > 0`.
///
/// Rust's `{:e}` gives the shortest length that round-trips, but when the exact value lies halfway
/// between two such decimals it rounds up, while Python (David Gay's dtoa) rounds the exact value
/// half to even: 745643756158865.25 is "…865.2" in Python. So take the length from Rust and round
/// the exact decimal expansion to it.
fn python_digits(x: f64) -> (String, i32) {
    let (shortest, _) = sci_parts(&format!("{:e}", x));
    let n = shortest.len();
    // Enough digits to decide the rounding, unless everything after digit n + 1 is zero: then it
    // may be an exact tie, so use the full expansion (every f64 has at most 767 significant digits).
    let (mut exact, mut exp) = sci_parts(&format!("{:.*e}", n + 30, x));
    if exact.as_bytes()[n + 1..].iter().all(|&b| b == b'0') {
        (exact, exp) = sci_parts(&format!("{:.800e}", x));
    }
    let exact = exact.trim_end_matches('0');
    if exact.len() <= n {
        return (exact.to_owned(), exp);
    }
    let bytes = exact.as_bytes();
    let next = bytes[n];
    let rest_nonzero = bytes[n + 1..].iter().any(|&b| b != b'0');
    let round_up =
        next > b'5' || (next == b'5' && (rest_nonzero || (bytes[n - 1] - b'0') % 2 == 1));
    let mut kept: Vec<u8> = bytes[..n].to_vec();
    if round_up {
        let mut i = n;
        loop {
            if i == 0 {
                // Carried past the first digit: 9.99… becomes 10.
                kept.insert(0, b'1');
                kept.pop();
                exp += 1;
                break;
            }
            i -= 1;
            if kept[i] == b'9' {
                kept[i] = b'0';
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let digits = String::from_utf8(kept).expect("ASCII digits");
    let digits = digits.trim_end_matches('0');
    (if digits.is_empty() { "0" } else { digits }.to_owned(), exp)
}

/// "d.ddde-7" → ("dddd", -7).
fn sci_parts(sci: &str) -> (String, i32) {
    let (mantissa, exp) = sci
        .split_once('e')
        .expect("LowerExp always writes an exponent");
    (
        mantissa.chars().filter(|c| *c != '.').collect(),
        exp.parse().expect("LowerExp exponent is an integer"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_repr_matches_python() {
        // Expected strings are Python 3.12's repr() of the same values.
        let cases: &[(f64, &str)] = &[
            (1.0, "1.0"),
            (0.1, "0.1"),
            (1e-7, "1e-07"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (0.0001, "0.0001"),
            (0.00012, "0.00012"),
            (-0.0, "-0.0"),
            (5e-324, "5e-324"),
            (1.5e300, "1.5e+300"),
            (123456789.0, "123456789.0"),
            (-2.5, "-2.5"),
            (f64::from_bits(0x4305_3145_b9b7_fc8a), "745643756158865.2"), // exactly …865.25
            (9.5, "9.5"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
        ];
        for (x, want) in cases {
            assert_eq!(python_float_repr(*x), *want, "{x:e}");
        }
    }

    #[test]
    fn layout_matches_python_indent_2() {
        let v = J::obj(vec![
            ("a", J::Arr(vec![J::Int(1), J::Str("é\u{1b}\"".into())])),
            ("b", J::Obj(vec![])),
            ("c", J::Arr(vec![])),
        ]);
        assert_eq!(
            write_document(&v),
            "{\n  \"a\": [\n    1,\n    \"é\\u001b\\\"\"\n  ],\n  \"b\": {},\n  \"c\": []\n}\n"
        );
    }
}
