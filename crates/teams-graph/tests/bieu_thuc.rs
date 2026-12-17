//! G14 B1 (BG-40 to BG-58): the evaluator of SharePoint format expressions, the kind that
//! gives a row its colour (`additionalRowClass`). All names and values are invented.

use chrono::NaiveDate;
use serde_json::{Value, json};
use teams_graph::bieu_mau::mau_theo_ten;
use teams_graph::bieu_thuc::{BoiCanh, Gt, lay_bieu_thuc, mau_dong, tinh};

fn op(o: &str, operands: Value) -> Value {
    json!({ "operator": o, "operands": operands })
}

fn gio(y: i32, m: u32, d: u32, h: u32) -> chrono::NaiveDateTime {
    NaiveDate::from_ymd_opt(y, m, d)
        .unwrap()
        .and_hms_opt(h, 0, 0)
        .unwrap()
}

/// The values of one row, by the name as written between `[$` and `]`.
fn dong(cot: &Value) -> impl Fn(&str) -> Option<Value> + '_ {
    move |ten| cot.get(ten).cloned()
}

fn run(bt: &Value, cot: &Value) -> Option<Gt> {
    let f = dong(cot);
    let bc = BoiCanh {
        bay_gio: gio(2026, 12, 17, 10),
        toi: Some("a@example.com"),
        cot: &f,
    };
    tinh(bt, &bc).ok()
}

fn chu(s: &str) -> Option<Gt> {
    Some(Gt::Chu(s.into()))
}
fn dung(b: bool) -> Option<Gt> {
    Some(Gt::Dung(b))
}
fn so(n: f64) -> Option<Gt> {
    Some(Gt::So(n))
}

#[test]
fn bg_40_a_bare_string_is_its_own_result() {
    let none = json!({});
    assert_eq!(
        run(&json!("sp-css-backgroundColor-BgGold"), &none),
        chu("sp-css-backgroundColor-BgGold")
    );
}

#[test]
fn bg_41_the_ternary_picks_a_branch_and_nests() {
    let row = json!({ "TT": "B" });
    let t = |v: &str, a: Value, b: Value| op(":", json!([op("==", json!(["[$TT]", v])), a, b]));
    assert_eq!(run(&t("B", json!("yes"), json!("no")), &row), chu("yes"));
    assert_eq!(run(&t("C", json!("yes"), json!("no")), &row), chu("no"));
    let deep = t(
        "A",
        json!("a"),
        t("B", json!("b"), t("C", json!("c"), json!("z"))),
    );
    assert_eq!(run(&deep, &row), chu("b"));
}

#[test]
fn bg_42_equality_on_text_and_numbers_reads_columns() {
    let row = json!({ "TT": "Đang làm", "SL": 3 });
    assert_eq!(
        run(&op("==", json!(["[$TT]", "Đang làm"])), &row),
        dung(true)
    );
    assert_eq!(
        run(&op("!=", json!(["[$TT]", "Đang làm"])), &row),
        dung(false)
    );
    assert_eq!(run(&op("==", json!(["[$SL]", 3])), &row), dung(true));
    assert_eq!(run(&op("!=", json!(["[$SL]", 4])), &row), dung(true));
}

#[test]
fn bg_43_ordering_on_numbers() {
    let row = json!({ "SL": 5 });
    for (o, n, want) in [
        ("<", 6, true),
        ("<", 5, false),
        (">", 4, true),
        (">", 5, false),
        ("<=", 5, true),
        (">=", 5, true),
        (">=", 6, false),
        (">", -1, true),
    ] {
        assert_eq!(
            run(&op(o, json!(["[$SL]", n])), &row),
            dung(want),
            "{o} {n}"
        );
    }
}

#[test]
fn bg_44_and_or_not_follow_their_truth_tables() {
    let none = json!({});
    for (a, b) in [(true, true), (true, false), (false, true), (false, false)] {
        assert_eq!(run(&op("&&", json!([a, b])), &none), dung(a && b));
        assert_eq!(run(&op("||", json!([a, b])), &none), dung(a || b));
    }
    assert_eq!(run(&op("!", json!([true])), &none), dung(false));
    assert_eq!(run(&op("!", json!([false])), &none), dung(true));
}

#[test]
fn bg_45_index_of_finds_a_value_in_a_multi_choice_column() {
    let row = json!({ "KQ": ["Đang check", "Gấp"] });
    assert_eq!(run(&op("indexOf", json!(["[$KQ]", "Gấp"])), &row), so(12.0));
    assert_eq!(
        run(&op("indexOf", json!(["[$KQ]", "Khác"])), &row),
        so(-1.0)
    );
    let has = op("!=", json!([op("indexOf", json!(["[$KQ]", "Gấp"])), -1]));
    assert_eq!(run(&has, &row), dung(true));
}

#[test]
fn bg_46_lower_case_and_to_string() {
    let row = json!({ "TT": "ĐANG Làm", "SL": 3 });
    assert_eq!(
        run(&op("toLowerCase", json!(["[$TT]"])), &row),
        chu("đang làm")
    );
    assert_eq!(run(&op("toString", json!(["[$SL]"])), &row), chu("3"));
}

#[test]
fn bg_47_a_column_the_row_lacks_cannot_be_computed() {
    assert_eq!(run(&op("==", json!(["[$KHONG]", "x"])), &json!({})), None);
}

#[test]
fn bg_48_an_unsupported_operator_cannot_be_computed() {
    for o in ["+", "Number", "cos", "length", ""] {
        assert_eq!(run(&op(o, json!([1, 2])), &json!({})), None, "{o}");
    }
}

#[test]
fn bg_49_limits_hold_and_garbage_never_panics() {
    let none = json!({});
    let mut deep = json!("x");
    for _ in 0..40 {
        deep = op("toString", json!([deep]));
    }
    assert_eq!(run(&deep, &none), None, "nested past 32");
    assert_eq!(
        run(&op("&&", json!(vec![true; 65])), &none),
        None,
        "65 operands"
    );
    let long = "x".repeat(100_001);
    assert_eq!(run(&op("toLowerCase", json!([long])), &none), None);
    let junk = [
        json!(null),
        json!(true),
        json!(7),
        json!("[$"),
        json!([]),
        json!({}),
        json!([1, [2]]),
        json!({ "operator": 5 }),
    ];
    for o in [
        "==",
        "<",
        ":",
        "&&",
        "!",
        "indexOf",
        "Date",
        "toDateString",
        "toString",
        "",
    ] {
        for a in &junk {
            for b in &junk {
                for c in &junk {
                    let _ = run(&op(o, json!([a, b, c])), &none);
                    let _ = run(&op(o, json!([a, b])), &none);
                    let _ = run(&op(o, json!([a])), &none);
                }
            }
        }
        let _ = run(&json!({ "operator": o }), &none);
        let _ = run(&json!({ "operator": o, "operands": 3 }), &none);
    }
}

#[test]
fn bg_50_now_comes_from_the_injected_clock() {
    let old = json!({ "HAN": "2000-01-01T00:00:00Z" });
    let new = json!({ "HAN": "2099-01-01T00:00:00Z" });
    let late = op("<", json!(["[$HAN]", "@now"]));
    assert_eq!(run(&late, &old), dung(true));
    assert_eq!(run(&late, &new), dung(false));
    // The same moment, as the clock says it.
    let f = dong(&old);
    let bc = |h| BoiCanh {
        bay_gio: gio(2000, 1, 1, h),
        toi: None,
        cot: &f,
    };
    assert_eq!(
        tinh(&op("<", json!(["[$HAN]", "@now"])), &bc(5)).ok(),
        dung(true)
    );
    assert_eq!(
        tinh(&op("<", json!(["[$HAN]", "@now"])), &bc(0)).ok(),
        dung(false)
    );
}

#[test]
fn bg_51_dates_compare_by_day_after_to_date_string_and_do_not_shift() {
    let none = json!({});
    let same_day = op(
        "==",
        json!([
            op(
                "toDateString",
                json!([op("Date", json!(["2026-12-17T23:59:00Z"]))])
            ),
            op("toDateString", json!(["@now"])),
        ]),
    );
    assert_eq!(run(&same_day, &none), dung(true), "clock says 17/12 10:00");
    let next = op(
        "==",
        json!([
            op(
                "toDateString",
                json!([op("Date", json!(["2026-12-18T00:00:00Z"]))])
            ),
            op("toDateString", json!(["@now"]))
        ]),
    );
    assert_eq!(run(&next, &none), dung(false));
    // A date written as the 17th is the 17th, whatever the zone of the machine.
    let is17 = op(
        "==",
        json!([
            op(
                "toDateString",
                json!([op("Date", json!(["2026-12-17T00:00:00Z"]))])
            ),
            op("toDateString", json!([op("Date", json!(["2026-12-17"]))]))
        ]),
    );
    assert_eq!(run(&is17, &none), dung(true));
}

#[test]
fn bg_52_me_is_the_chosen_account_and_ignores_case() {
    let eq = op("==", json!(["[$NL.email]", "@me"]));
    assert_eq!(
        run(&eq, &json!({ "NL.email": "A@Example.com" })),
        dung(true)
    );
    assert_eq!(
        run(&eq, &json!({ "NL.email": "b@example.com" })),
        dung(false)
    );
}

#[test]
fn bg_53_without_an_account_me_cannot_be_computed_but_the_rest_can() {
    let null = Value::Null;
    let f = dong(&null);
    let row = json!({ "TT": "X" });
    let g = dong(&row);
    let none_me = BoiCanh {
        bay_gio: gio(2026, 12, 17, 10),
        toi: None,
        cot: &f,
    };
    assert!(tinh(&op("==", json!(["@me", "a"])), &none_me).is_err());
    let none_me = BoiCanh {
        bay_gio: gio(2026, 12, 17, 10),
        toi: None,
        cot: &g,
    };
    assert_eq!(
        tinh(&op("==", json!(["[$TT]", "X"])), &none_me).ok(),
        dung(true)
    );
}

#[test]
fn bg_54_person_parts_and_several_people() {
    let row = json!({ "NL.title": "Nguyễn A", "NL.email": "a@example.com", "NG": ["An", "Bình"] });
    assert_eq!(
        run(&op("==", json!(["[$NL.title]", "Nguyễn A"])), &row),
        dung(true)
    );
    assert_eq!(
        run(&op("==", json!(["[$NL.email]", "a@example.com"])), &row),
        dung(true)
    );
    let has = op("!=", json!([op("indexOf", json!(["[$NG]", "Bình"])), -1]));
    assert_eq!(run(&has, &row), dung(true));
}

#[test]
fn bg_55_a_class_turns_into_a_colour_by_the_shared_table() {
    let none = json!({});
    let f = dong(&none);
    let bc = BoiCanh {
        bay_gio: gio(2026, 12, 17, 10),
        toi: None,
        cot: &f,
    };
    let mau = |e: Value| mau_dong(&e, &bc);
    assert_eq!(
        mau(json!("sp-css-backgroundColor-BgGold")),
        Some("#F2C94C".into())
    );
    assert_eq!(
        mau(json!("ms-bgColor-x sp-css-backgroundColor-BgPink other")),
        Some("#F5A9D0".into())
    );
    assert_eq!(mau(json!("sp-css-backgroundColor-BgNoSuchColor")), None);
    assert_eq!(mau(json!("ms-fontColor-red")), None);
    assert_eq!(mau(op("+", json!([1, 2]))), None);
}

#[test]
fn bg_56_the_table_of_colours_exists_once() {
    assert_eq!(mau_theo_ten("Gold"), Some("#F2C94C"));
    assert_eq!(mau_theo_ten("NoSuchColor"), None);
    let none = json!({});
    let f = dong(&none);
    let bc = BoiCanh {
        bay_gio: gio(2026, 12, 17, 10),
        toi: None,
        cot: &f,
    };
    for ten in ["Lavender", "Gold", "Pink", "Gray", "Blue"] {
        let from_row = mau_dong(&json!(format!("sp-css-backgroundColor-Bg{ten}")), &bc);
        assert_eq!(from_row.as_deref(), mau_theo_ten(ten), "{ten}");
    }
}

#[test]
fn bg_57_the_row_class_is_taken_from_the_custom_formatter_text() {
    let ok = r#"{"$schema":"x","additionalRowClass":{"operator":":","operands":["a","b","c"]}}"#;
    assert_eq!(
        lay_bieu_thuc(ok),
        Some(json!({"operator":":","operands":["a","b","c"]}))
    );
    assert_eq!(
        lay_bieu_thuc(r#"{"additionalRowClass":"sp-css-backgroundColor-BgGold"}"#),
        Some(json!("sp-css-backgroundColor-BgGold"))
    );
    for bad in [
        "",
        "null",
        "{",
        "[]",
        r#"{"rowFormatter":{}}"#,
        r#"{"additionalRowClass":null}"#,
    ] {
        assert_eq!(lay_bieu_thuc(bad), None, "{bad:?}");
    }
}

#[test]
fn bg_58_a_formatter_shaped_like_the_real_one_colours_six_orders() {
    let eq = |c: &str, v: &str| op("==", json!([format!("[${c}]"), v]));
    // check -> yellow; in progress and not late -> blue; a due date before today -> pink.
    let late = op(
        "<",
        json!([
            op("Date", json!(["[$HAN]"])),
            op("Date", json!([op("toDateString", json!(["@now"]))]))
        ]),
    );
    let expr = op(
        ":",
        json!([
            eq("TT", "Đang check"),
            "sp-css-backgroundColor-BgYellow",
            op(
                ":",
                json!([
                    op("&&", json!([eq("TT", "Đang triển khai"), late.clone()])),
                    "sp-css-backgroundColor-BgPink",
                    op(
                        ":",
                        json!([
                            eq("TT", "Đang triển khai"),
                            "sp-css-backgroundColor-BgBlue",
                            ""
                        ])
                    )
                ])
            )
        ]),
    );
    let rows = [
        (
            json!({ "TT": "Đang check", "HAN": "2000-01-01T00:00:00Z" }),
            Some("#F7E26B"),
        ),
        (
            json!({ "TT": "Đang triển khai", "HAN": "2099-01-01T00:00:00Z" }),
            Some("#7FB2F0"),
        ),
        (
            json!({ "TT": "Đang triển khai", "HAN": "2000-01-01T00:00:00Z" }),
            Some("#F5A9D0"),
        ),
        (
            json!({ "TT": "Đã xong", "HAN": "2000-01-01T00:00:00Z" }),
            None,
        ),
        (
            json!({ "TT": "Đang check", "HAN": "2099-01-01T00:00:00Z" }),
            Some("#F7E26B"),
        ),
        (
            json!({ "TT": "Đang triển khai", "HAN": "2026-12-17T00:00:00Z" }),
            Some("#7FB2F0"),
        ),
    ];
    for (row, want) in rows {
        let f = dong(&row);
        let bc = BoiCanh {
            bay_gio: gio(2026, 12, 17, 10),
            toi: None,
            cot: &f,
        };
        assert_eq!(mau_dong(&expr, &bc).as_deref(), want, "{row}");
    }
}

/// Found on a real list: SharePoint names its function operators with brackets.
#[test]
fn bg_51b_function_operators_may_carry_brackets() {
    let none = json!({});
    let day = op(
        "toDateString()",
        json!([op("Date()", json!(["2026-12-17T23:59:00Z"]))]),
    );
    let same = op("==", json!([day, op("toDateString()", json!(["@now"]))]));
    assert_eq!(run(&same, &none), dung(true));
    assert_eq!(run(&op("toString()", json!([3])), &none), chu("3"));
}

/// Found on a real list: an empty date is not an error; every comparison with it is false.
#[test]
fn bg_51c_an_empty_date_compares_false_and_does_not_break() {
    let row = json!({ "HAN": "" });
    for o in ["<", ">", "<=", ">=", "=="] {
        let e = op(
            o,
            json!([
                op("Date()", json!(["[$HAN]"])),
                op("Date()", json!(["@now"]))
            ]),
        );
        assert_eq!(run(&e, &row), dung(false), "{o}");
    }
    let ne = op(
        "!=",
        json!([
            op("Date()", json!(["[$HAN]"])),
            op("Date()", json!(["@now"]))
        ]),
    );
    assert_eq!(run(&ne, &row), dung(true));
    let day = op("toDateString()", json!([op("Date()", json!(["[$HAN]"]))]));
    assert_eq!(run(&op("<", json!([day, "@now"])), &row), dung(false));
}

/// Found on a real list: these class names are in use.
#[test]
fn bg_55b_the_colours_seen_on_a_real_list_are_known() {
    for ten in ["Gold", "LightBlue", "LightPurple", "Mauve", "Peach"] {
        assert!(mau_theo_ten(ten).is_some(), "{ten}");
    }
}
