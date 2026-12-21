//! Evaluator of SharePoint format expressions, the JSON `{ "operator", "operands" }` kind that
//! gives a row its colour through `additionalRowClass` (G14 item 19). It reads a small, fixed
//! set of operators; anything else is "cannot be computed", never a panic and never a guess.

use crate::bieu_mau::mau_theo_ten;
use chrono::{NaiveDate, NaiveDateTime};
use serde_json::Value;

/// Nesting deeper than this cannot be computed.
const SAU_TOI_DA: usize = 32;
/// More operands than this cannot be computed.
const TOAN_HANG_TOI_DA: usize = 64;
/// A longer text than this cannot be computed.
const CHU_TOI_DA: usize = 100_000;
const LOP_NEN: &str = "sp-css-backgroundColor-Bg";

/// What an expression is computed against.
pub struct BoiCanh<'a> {
    /// `@now`, the clock of the machine, passed in so tests do not depend on the day.
    pub bay_gio: NaiveDateTime,
    /// `@me`: the email of the account chosen at the tab, if one is.
    pub toi: Option<&'a str>,
    /// The value of a column of the row by the name written between `[$` and `]`
    /// (`TT`, `NL.email`); `None` when the row has no such column.
    pub cot: &'a dyn Fn(&str) -> Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Gt {
    Chu(String),
    So(f64),
    Dung(bool),
    Ngay(NaiveDateTime),
}

/// The reason an expression cannot be computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KhongTinhDuoc(pub String);

type Kq = Result<Gt, KhongTinhDuoc>;

fn khong<T>(m: impl Into<String>) -> Result<T, KhongTinhDuoc> {
    Err(KhongTinhDuoc(m.into()))
}

/// `@now`: the clock of this machine (G14, checklist 4).
pub fn bay_gio_may() -> NaiveDateTime {
    chrono::Local::now().naive_local()
}

/// The `additionalRowClass` of the text of a `CustomFormatter`, if it has one.
pub fn lay_bieu_thuc(custom_formatter: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(custom_formatter).ok()?;
    v.get("additionalRowClass")
        .filter(|x| !x.is_null())
        .cloned()
}

/// Computes `bt`.
pub fn tinh(bt: &Value, bc: &BoiCanh) -> Kq {
    gia_tri(bt, bc, 0)
}

/// The colour of the row `bt` stands for: the `sp-css-backgroundColor-Bg<Name>` class it
/// computes to, as `#rrggbb`. No colour when it cannot be computed or names no known colour.
pub fn mau_dong(bt: &Value, bc: &BoiCanh) -> Option<String> {
    let Ok(Gt::Chu(chu)) = tinh(bt, bc) else {
        return None;
    };
    chu.split_whitespace()
        .filter_map(|lop| lop.strip_prefix(LOP_NEN))
        .find_map(|ten| {
            let ten: String = ten
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            mau_theo_ten(&ten)
        })
        .map(str::to_owned)
}

fn gia_tri(v: &Value, bc: &BoiCanh, sau: usize) -> Kq {
    if sau > SAU_TOI_DA {
        return khong("nested too deep");
    }
    match v {
        Value::String(s) => chu_hoac_tham_chieu(s, bc),
        Value::Number(n) => n.as_f64().map(Gt::So).map_or_else(|| khong("number"), Ok),
        Value::Bool(b) => Ok(Gt::Dung(*b)),
        Value::Object(o) => {
            let ten = o
                .get("operator")
                .and_then(Value::as_str)
                .ok_or_else(|| KhongTinhDuoc("no operator".into()))?;
            let toan_hang = match o.get("operands") {
                Some(Value::Array(a)) if a.len() <= TOAN_HANG_TOI_DA => a.as_slice(),
                Some(Value::Array(_)) => return khong("too many operands"),
                _ => return khong("no operands"),
            };
            phep(ten, toan_hang, bc, sau + 1)
        }
        _ => khong("not an expression"),
    }
}

/// A text, or `[$Column]`, `@now`, `@me`.
fn chu_hoac_tham_chieu(s: &str, bc: &BoiCanh) -> Kq {
    if s.chars().count() > CHU_TOI_DA {
        return khong("text too long");
    }
    match s {
        "@now" => return Ok(Gt::Ngay(bc.bay_gio)),
        "@me" => {
            return bc
                .toi
                .map(|m| Gt::Chu(m.to_owned()))
                .ok_or_else(|| KhongTinhDuoc("no account for @me".into()));
        }
        _ => {}
    }
    let Some(ten) = s.strip_prefix("[$").and_then(|r| r.strip_suffix(']')) else {
        return Ok(Gt::Chu(s.to_owned()));
    };
    match (bc.cot)(ten) {
        None => khong(format!("no column {ten}")),
        Some(Value::String(t)) if t.chars().count() > CHU_TOI_DA => khong("text too long"),
        Some(Value::String(t)) => Ok(Gt::Chu(t)),
        Some(Value::Number(n)) => n.as_f64().map(Gt::So).map_or_else(|| khong("number"), Ok),
        Some(Value::Bool(b)) => Ok(Gt::Dung(b)),
        Some(Value::Null) => Ok(Gt::Chu(String::new())),
        // Several choices or people: one text, for `indexOf`.
        Some(Value::Array(a)) => Ok(Gt::Chu(
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
                .collect::<Vec<_>>()
                .join("; "),
        )),
        Some(_) => khong("column value"),
    }
}

fn dung(v: &Gt) -> Result<bool, KhongTinhDuoc> {
    match v {
        Gt::Dung(b) => Ok(*b),
        _ => khong("not true or false"),
    }
}

fn phep(ten: &str, a: &[Value], bc: &BoiCanh, sau: usize) -> Kq {
    // SharePoint writes a function operator with brackets (`Date()`, `toDateString()`).
    let ten = ten.strip_suffix("()").unwrap_or(ten);
    let tinh1 = |i: usize| {
        a.get(i)
            .map_or_else(|| khong("missing operand"), |x| gia_tri(x, bc, sau))
    };
    let dung_ket = |b: bool| Ok(Gt::Dung(b));
    match (ten, a.len()) {
        (":", 3) => {
            let nhanh = if dung(&tinh1(0)?)? { 1 } else { 2 };
            tinh1(nhanh)
        }
        ("==" | "!=", 2) => {
            let (x, y) = (tinh1(0)?, tinh1(1)?);
            // An email is not case-sensitive: `@me` against a column compares as lower case.
            let la_toi = |v: &Value| v.as_str() == Some("@me");
            let eq = match (&x, &y) {
                (Gt::Chu(p), Gt::Chu(q)) if a.iter().any(la_toi) => {
                    p.to_lowercase() == q.to_lowercase()
                }
                _ => bang(&x, &y)?,
            };
            dung_ket(eq == (ten == "=="))
        }
        ("<" | ">" | "<=" | ">=", 2) => {
            let Some(o) = so_sanh(&tinh1(0)?, &tinh1(1)?)? else {
                return dung_ket(false);
            };
            dung_ket(match ten {
                "<" => o.is_lt(),
                ">" => o.is_gt(),
                "<=" => o.is_le(),
                _ => o.is_ge(),
            })
        }
        ("&&", n) if n >= 2 => {
            for i in 0..n {
                if !dung(&tinh1(i)?)? {
                    return dung_ket(false);
                }
            }
            dung_ket(true)
        }
        ("||", n) if n >= 2 => {
            for i in 0..n {
                if dung(&tinh1(i)?)? {
                    return dung_ket(true);
                }
            }
            dung_ket(false)
        }
        ("!", 1) => dung_ket(!dung(&tinh1(0)?)?),
        ("indexOf", 2) => match (tinh1(0)?, tinh1(1)?) {
            (Gt::Chu(h), Gt::Chu(k)) => Ok(Gt::So(
                h.find(&k)
                    .map_or(-1.0, |byte| h[..byte].chars().count() as f64),
            )),
            _ => khong("indexOf needs texts"),
        },
        ("toLowerCase", 1) => match tinh1(0)? {
            Gt::Chu(t) => Ok(Gt::Chu(t.to_lowercase())),
            _ => khong("toLowerCase needs text"),
        },
        ("toString", 1) => Ok(Gt::Chu(ra_chu(&tinh1(0)?))),
        ("Date", 1) => Ok(ngay_hoac_khong(&tinh1(0)?)?),
        ("toDateString", 1) => match ngay_hoac_khong(&tinh1(0)?)? {
            Gt::Ngay(d) => Ok(Gt::Ngay(d.date().and_hms_opt(0, 0, 0).unwrap_or(d))),
            khong_phai_ngay => Ok(khong_phai_ngay),
        },
        _ => khong(format!("operator {ten}")),
    }
}

/// `Date(x)`: the date, or NaN for an empty text, which is how JavaScript reads it and then
/// every comparison with it is false.
fn ngay_hoac_khong(v: &Gt) -> Kq {
    match v {
        Gt::Chu(t) if t.trim().is_empty() => Ok(Gt::So(f64::NAN)),
        Gt::So(n) if n.is_nan() => Ok(Gt::So(f64::NAN)),
        other => Ok(Gt::Ngay(ra_ngay(other)?)),
    }
}

fn la_nan(v: &Gt) -> bool {
    matches!(v, Gt::So(n) if n.is_nan())
}

fn ra_chu(v: &Gt) -> String {
    match v {
        Gt::Chu(t) => t.clone(),
        Gt::So(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
        Gt::So(n) => n.to_string(),
        Gt::Dung(b) => b.to_string(),
        Gt::Ngay(d) => d.format("%Y-%m-%d").to_string(),
    }
}

/// The date part as it is written, no change of zone: `2026-12-17T00:00:00Z` is the 17th.
pub(crate) fn doc_ngay(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim();
    let phan_ngay = s.get(..10)?;
    let ngay = NaiveDate::parse_from_str(phan_ngay, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(phan_ngay, "%d/%m/%Y"))
        .ok()?;
    let gio = s
        .get(11..19)
        .and_then(|g| chrono::NaiveTime::parse_from_str(g, "%H:%M:%S").ok())
        .unwrap_or_default();
    Some(ngay.and_time(gio))
}

fn ra_ngay(v: &Gt) -> Result<NaiveDateTime, KhongTinhDuoc> {
    match v {
        Gt::Ngay(d) => Ok(*d),
        Gt::Chu(t) => doc_ngay(t).map_or_else(|| khong("not a date"), Ok),
        _ => khong("not a date"),
    }
}

fn ra_so(v: &Gt) -> Option<f64> {
    match v {
        Gt::So(n) => Some(*n),
        Gt::Chu(t) => t.trim().parse().ok(),
        _ => None,
    }
}

fn bang(a: &Gt, b: &Gt) -> Result<bool, KhongTinhDuoc> {
    if la_nan(a) || la_nan(b) {
        return Ok(false);
    }
    Ok(match (a, b) {
        (Gt::Chu(x), Gt::Chu(y)) => x == y,
        (Gt::Dung(x), Gt::Dung(y)) => x == y,
        (Gt::Ngay(_), _) | (_, Gt::Ngay(_)) => ra_ngay(a)? == ra_ngay(b)?,
        (Gt::So(_), _) | (_, Gt::So(_)) => {
            matches!((ra_so(a), ra_so(b)), (Some(x), Some(y)) if x == y)
        }
        _ => false,
    })
}

fn so_sanh(a: &Gt, b: &Gt) -> Result<Option<std::cmp::Ordering>, KhongTinhDuoc> {
    if la_nan(a) || la_nan(b) {
        return Ok(None);
    }
    if matches!(a, Gt::Ngay(_)) || matches!(b, Gt::Ngay(_)) {
        return Ok(Some(ra_ngay(a)?.cmp(&ra_ngay(b)?)));
    }
    match (ra_so(a), ra_so(b)) {
        (Some(x), Some(y)) => Ok(x.partial_cmp(&y)),
        _ => khong("cannot order these"),
    }
}
