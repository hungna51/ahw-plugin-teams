//! Row colour rules saved per view on this machine (spec `mau-dong-theo-che-do-xem`).
//! Rules are evaluated in order; the first matching rule wins. When a view has at least
//! one rule, SharePoint's row formatter is ignored for that view.

use crate::bieu_mau::Cot;
use crate::bieu_thuc::doc_ngay;
use crate::che_do_xem::{gia_tri, o_chu};
use crate::parse_graph::bo_dau;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const TOI_DA_QUY_TAC: usize = 10;

pub const DK_TRUOC_HOM_NAY: &str = "truoc_hom_nay";
pub const DK_SAU_HOM_NAY: &str = "sau_hom_nay";
pub const DK_BANG: &str = "bang";
pub const DK_CHUA: &str = "chua";

/// A single row colour rule persisted inside `che-do-xem.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuyTacMau {
    pub cot: String,
    pub dieu_kien: String,
    #[serde(default)]
    pub gia_tri: String,
    pub mau: String,
}

/// Allowed conditions for a column kind (`None` when the kind is unsupported).
pub fn dieu_kien_hop_le(kieu: &str) -> &'static [&'static str] {
    match kieu {
        "date" | "datetime" => &[DK_TRUOC_HOM_NAY, DK_SAU_HOM_NAY],
        "text" | "multiline" | "choice" | "multichoice" | "person" => &[DK_BANG, DK_CHUA],
        _ => &[],
    }
}

/// Validates and normalizes a `#RRGGBB` hex color to uppercase.
pub fn chuan_hoa_mau(s: &str) -> Option<String> {
    let s = s.trim();
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", hex.to_ascii_uppercase()))
}

fn can_gia_tri(dieu_kien: &str) -> bool {
    matches!(dieu_kien, DK_BANG | DK_CHUA)
}

/// Validates an entire list of rules before writing. Errors name the 1-based rule number.
pub fn kiem_danh_sach(ds: &[QuyTacMau], cots: &[Cot]) -> Result<Vec<QuyTacMau>, String> {
    if ds.len() > TOI_DA_QUY_TAC {
        return Err(format!("Mỗi chế độ xem tối đa {TOI_DA_QUY_TAC} quy tắc"));
    }
    let mut out = Vec::with_capacity(ds.len());
    for (i, qt) in ds.iter().enumerate() {
        let so = i + 1;
        let cot_ten = qt.cot.trim();
        let Some(cot) = cots.iter().find(|c| c.ten == cot_ten) else {
            return Err(format!("Quy tắc {so}: không có cột `{cot_ten}`"));
        };
        let dk = qt.dieu_kien.trim();
        let hop_le = dieu_kien_hop_le(&cot.kieu);
        if hop_le.is_empty() {
            return Err(format!(
                "Quy tắc {so}: cột `{}` ({}) chưa hỗ trợ quy tắc màu",
                cot.nhan, cot.kieu
            ));
        }
        if !hop_le.contains(&dk) {
            return Err(format!(
                "Quy tắc {so}: điều kiện `{dk}` không hợp với cột `{}` ({})",
                cot.nhan, cot.kieu
            ));
        }
        let gt = qt.gia_tri.trim().to_string();
        if can_gia_tri(dk) && gt.is_empty() {
            return Err(format!("Quy tắc {so}: thiếu giá trị cần so sánh"));
        }
        let Some(mau) = chuan_hoa_mau(&qt.mau) else {
            return Err(format!(
                "Quy tắc {so}: mã màu `{}` không hợp lệ (#RRGGBB)",
                qt.mau
            ));
        };
        out.push(QuyTacMau {
            cot: cot.ten.clone(),
            dieu_kien: dk.to_string(),
            gia_tri: if can_gia_tri(dk) { gt } else { String::new() },
            mau,
        });
    }
    Ok(out)
}

/// Parses a JSON array of rules from stdin without validating columns yet.
pub fn doc_tu_json(v: &Value) -> Result<Vec<QuyTacMau>, String> {
    if v.is_null() {
        return Ok(Vec::new());
    }
    serde_json::from_value(v.clone()).map_err(|e| format!("Danh sách quy tắc không hợp lệ: {e}"))
}

/// Serializes rules for `ds_che_do_xem[].mau`, adding `khong_con: true` when a column is missing.
pub fn ds_json(ds: &[QuyTacMau], cots: Option<&[Cot]>) -> Vec<Value> {
    ds.iter()
        .map(|qt| {
            let mut o = json!({
                "cot": qt.cot,
                "dieu_kien": qt.dieu_kien,
                "gia_tri": qt.gia_tri,
                "mau": qt.mau,
            });
            if let Some(cs) = cots
                && !cs.iter().any(|c| c.ten == qt.cot)
            {
                o["khong_con"] = json!(true);
            }
            o
        })
        .collect()
}

/// Internal names of active rule columns (those still present in `cots`) to include in `ViewFields`.
pub fn cot_can_doc(ds: &[QuyTacMau], cots: &[Cot]) -> Vec<String> {
    let mut out = Vec::new();
    for qt in ds {
        if cots.iter().any(|c| c.ten == qt.cot) && !out.contains(&qt.cot) {
            out.push(qt.cot.clone());
        }
    }
    out
}

fn norm(s: &str) -> String {
    bo_dau(s.trim()).to_lowercase()
}

fn phan_tu_o(v: &Value) -> Vec<String> {
    match v {
        Value::Null => Vec::new(),
        Value::Array(a) => a.iter().map(o_chu).filter(|s| !s.is_empty()).collect(),
        Value::String(s) if s.contains(";#") => s
            .split(";#")
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => {
            let s = o_chu(v);
            if s.is_empty() { Vec::new() } else { vec![s] }
        }
    }
}

fn khop_quy_tac(qt: &QuyTacMau, v: &Value, hom_nay: NaiveDate) -> bool {
    match qt.dieu_kien.as_str() {
        DK_TRUOC_HOM_NAY => {
            let s = o_chu(v);
            doc_ngay(&s).is_some_and(|dt| dt.date() < hom_nay)
        }
        DK_SAU_HOM_NAY => {
            let s = o_chu(v);
            doc_ngay(&s).is_some_and(|dt| dt.date() > hom_nay)
        }
        DK_BANG => {
            let can = norm(&qt.gia_tri);
            if can.is_empty() {
                return false;
            }
            phan_tu_o(v).iter().any(|p| norm(p) == can)
        }
        DK_CHUA => {
            let can = norm(&qt.gia_tri);
            if can.is_empty() {
                return false;
            }
            let chu = phan_tu_o(v).join(", ");
            norm(&chu).contains(&can)
        }
        _ => false,
    }
}

/// Evaluates rules top-to-bottom on row `r` and returns the colour of the first matching rule.
/// Rules referencing columns no longer in `cots` are skipped.
pub fn quy_tac_mau<'a>(
    ds: &'a [QuyTacMau],
    r: &Value,
    cots: &[Cot],
    hom_nay: NaiveDate,
) -> Option<&'a str> {
    for qt in ds {
        if !cots.iter().any(|c| c.ten == qt.cot) {
            continue;
        }
        let v = gia_tri(r, &qt.cot);
        if khop_quy_tac(qt, v, hom_nay) {
            return Some(qt.mau.as_str());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cot(ten: &str, nhan: &str, kieu: &str) -> Cot {
        Cot {
            ten: ten.into(),
            nhan: nhan.into(),
            kieu: kieu.into(),
            bat_buoc: false,
            chi_doc: false,
            rich_text: false,
            lua_chon: vec![],
            mau_nguoi: None,
            nhieu: kieu == "multichoice",
            gia_tri: vec![],
        }
    }

    fn cots() -> Vec<Cot> {
        vec![
            cot("HAN", "Hạn", "date"),
            cot("TT", "Trạng thái", "choice"),
            cot("TAG", "Nhãn", "multichoice"),
            cot("NL", "Người làm", "person"),
            cot("Title", "Tên đơn", "text"),
            cot("SL", "Số lượng", "number"),
        ]
    }

    #[test]
    fn date_rules_compare_day_only_and_skip_today_and_blank() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let ds = vec![
            QuyTacMau {
                cot: "HAN".into(),
                dieu_kien: DK_TRUOC_HOM_NAY.into(),
                gia_tri: String::new(),
                mau: "#F4B6B6".into(),
            },
            QuyTacMau {
                cot: "HAN".into(),
                dieu_kien: DK_SAU_HOM_NAY.into(),
                gia_tri: String::new(),
                mau: "#B6F4C0".into(),
            },
        ];
        assert_eq!(
            quy_tac_mau(&ds, &json!({"HAN": "2026-12-20T23:59:59Z"}), &cots(), today),
            Some("#F4B6B6")
        );
        assert_eq!(
            quy_tac_mau(&ds, &json!({"HAN": "20/12/2026"}), &cots(), today),
            Some("#F4B6B6")
        );
        assert_eq!(
            quy_tac_mau(&ds, &json!({"HAN": "2026-12-21T00:00:00Z"}), &cots(), today),
            None
        );
        assert_eq!(
            quy_tac_mau(&ds, &json!({"HAN": "2026-12-21T18:30:00Z"}), &cots(), today),
            None
        );
        assert_eq!(
            quy_tac_mau(&ds, &json!({"HAN": "2026-12-22T00:00:00Z"}), &cots(), today),
            Some("#B6F4C0")
        );
        assert_eq!(quy_tac_mau(&ds, &json!({"HAN": ""}), &cots(), today), None);
        assert_eq!(quy_tac_mau(&ds, &json!({}), &cots(), today), None);
    }

    #[test]
    fn text_choice_multi_and_person_rules_ignore_case_and_diacritics() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let ds = vec![
            QuyTacMau {
                cot: "TT".into(),
                dieu_kien: DK_BANG.into(),
                gia_tri: "dang trien khai".into(),
                mau: "#B6D8F4".into(),
            },
            QuyTacMau {
                cot: "TAG".into(),
                dieu_kien: DK_BANG.into(),
                gia_tri: "gap".into(),
                mau: "#F4D0B6".into(),
            },
            QuyTacMau {
                cot: "NL".into(),
                dieu_kien: DK_CHUA.into(),
                gia_tri: "an binh".into(),
                mau: "#D6B6F4".into(),
            },
        ];
        // First matching rule wins.
        let r_both = json!({"TT": "Đang triển khai", "TAG": ["Gấp", "VIP"]});
        assert_eq!(quy_tac_mau(&ds, &r_both, &cots(), today), Some("#B6D8F4"));

        // Multi-value column matches if any item equals.
        let r_multi = json!({"TT": "Xong", "TAG": ["Thường", "Gấp"]});
        assert_eq!(quy_tac_mau(&ds, &r_multi, &cots(), today), Some("#F4D0B6"));

        // Person cell as object array matches `chua`.
        let r_person = json!({"NL": [{"title": "Nguyễn An Bình"}]});
        assert_eq!(quy_tac_mau(&ds, &r_person, &cots(), today), Some("#D6B6F4"));

        // No match -> None.
        assert_eq!(
            quy_tac_mau(&ds, &json!({"TT": "Xong"}), &cots(), today),
            None
        );
    }

    #[test]
    fn validation_refuses_overflow_bad_column_bad_kind_empty_value_and_bad_hex() {
        let cs = cots();
        let ok = QuyTacMau {
            cot: "TT".into(),
            dieu_kien: DK_BANG.into(),
            gia_tri: "A".into(),
            mau: "#aabbcc".into(),
        };
        let norm = kiem_danh_sach(std::slice::from_ref(&ok), &cs).unwrap();
        assert_eq!(norm[0].mau, "#AABBCC");

        let eleven = vec![ok.clone(); 11];
        assert!(kiem_danh_sach(&eleven, &cs).unwrap_err().contains("10"));

        let bad_col = QuyTacMau {
            cot: "NOPE".into(),
            ..ok.clone()
        };
        assert!(
            kiem_danh_sach(&[bad_col], &cs)
                .unwrap_err()
                .contains("Quy tắc 1")
        );

        let num_col = QuyTacMau {
            cot: "SL".into(),
            ..ok.clone()
        };
        assert!(kiem_danh_sach(&[num_col], &cs).is_err());

        let wrong_op = QuyTacMau {
            cot: "HAN".into(),
            dieu_kien: DK_BANG.into(),
            ..ok.clone()
        };
        assert!(kiem_danh_sach(&[wrong_op], &cs).is_err());

        let empty_val = QuyTacMau {
            gia_tri: "  ".into(),
            ..ok.clone()
        };
        assert!(kiem_danh_sach(&[empty_val], &cs).is_err());

        let bad_hex = QuyTacMau {
            mau: "red".into(),
            ..ok
        };
        assert!(kiem_danh_sach(&[bad_hex], &cs).is_err());
    }

    #[test]
    fn missing_column_rule_is_skipped_and_flagged_in_json() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let ds = vec![
            QuyTacMau {
                cot: "GONE".into(),
                dieu_kien: DK_BANG.into(),
                gia_tri: "x".into(),
                mau: "#111111".into(),
            },
            QuyTacMau {
                cot: "TT".into(),
                dieu_kien: DK_BANG.into(),
                gia_tri: "A".into(),
                mau: "#222222".into(),
            },
        ];
        let cs = cots();
        assert_eq!(
            quy_tac_mau(&ds, &json!({"GONE": "x", "TT": "A"}), &cs, today),
            Some("#222222")
        );
        let j = ds_json(&ds, Some(&cs));
        assert_eq!(j[0]["khong_con"], true);
        assert!(j[1].get("khong_con").is_none());
        assert_eq!(cot_can_doc(&ds, &cs), ["TT"]);
    }
}
