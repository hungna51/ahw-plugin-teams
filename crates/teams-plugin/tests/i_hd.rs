//! Read actions I-HD-01..05 and I-WF-01, 02, 04, 07 from specs/plugin-teams-tests.md,
//! plus I-TK-11 and I-TK-12 on a real action. Every case runs as a block and as a tool.

mod support;

use serde_json::json;
use support::hanh_dong::{act, both, both_fail, rig, routes, token_ok};
use support::route;

#[test]
fn i_hd_01_list_orders_with_a_status_filter() {
    let (rig, sv) = rig(routes(token_ok()));
    let kq = both(
        &rig,
        &sv,
        "liet-ke-don",
        json!({"nguon": "N1", "loc": {"trang_thai": ["X"]}}),
    );
    let don = kq["don"].as_array().unwrap();
    assert_eq!(don.len(), 40);
    assert!(don.iter().all(|d| d["trang_thai"] == "X"));
    assert_eq!(kq["con_nua"], false);
}

#[test]
fn i_hd_02_list_orders_stops_at_the_limit() {
    let (rig, sv) = rig(routes(token_ok()));
    let kq = both(&rig, &sv, "liet-ke-don", json!({"nguon": "N1"}));
    assert_eq!(kq["don"].as_array().unwrap().len(), 100);
    assert_eq!(kq["con_nua"], true);
    let it = both(
        &rig,
        &sv,
        "liet-ke-don",
        json!({"nguon": "N1", "toi_da": 5}),
    );
    assert_eq!(
        (it["don"].as_array().unwrap().len(), &it["con_nua"]),
        (5, &json!(true))
    );
}

#[test]
fn i_hd_03_read_one_order() {
    let (rig, sv) = rig(routes(token_ok()));
    let d = both(&rig, &sv, "doc-don", json!({"nguon": "N1", "don": "7"}));
    assert_eq!(
        (&d["id"], &d["ma"], &d["nguon"]),
        (&json!("7"), &json!("AB-7"), &json!("N1"))
    );
    assert_eq!(d["trang_thai"], "X");
    assert_eq!(d["do_kho"], "1");
    assert_eq!(d["nguoi_lam"], "Nguyễn Văn A");
    assert_eq!(d["nguoi_check"], "Nguyễn Văn A, Trần Thị B");
    assert!(d["han"].as_str().unwrap().starts_with("2026-12-"));
    assert_eq!(d["co_tep"], true);
    let cot = d["cot"].as_object().unwrap();
    assert_eq!(cot.len(), 6, "every column of the list: {cot:?}");
    assert_eq!(cot["Mã đơn"], "AB-7");
}

#[test]
fn i_hd_04_list_and_download_attachments() {
    let (rig, sv) = rig(routes(token_ok()));
    let ds = both(&rig, &sv, "liet-ke-tep", json!({"nguon": "N1", "don": "7"}));
    assert_eq!(
        ds["tep"],
        json!([
            {"ten": "a.pdf", "kich_thuoc": 14, "ngay": "2026-12-01T08:00:00Z"},
            {"ten": "b.dxf", "kich_thuoc": 2048, "ngay": "2026-12-02T08:00:00Z"},
        ])
    );

    let kq = act(
        &rig,
        &sv,
        "block",
        "tai-tep",
        &json!({"nguon": "N1", "don": "7", "ten": "a.pdf"}),
        true,
    );
    assert!(kq.ok, "{}", kq.stderr);
    assert_eq!(kq.value["tep"], json!(["tep/a.pdf"]));
    assert_eq!(
        std::fs::read_to_string(rig.workspace().join("tep").join("a.pdf")).unwrap(),
        "PDF-BYTES-OF-A"
    );
    let khong = both_fail(
        &rig,
        &sv,
        "tai-tep",
        json!({"nguon": "N1", "don": "7", "ten": "khong.pdf"}),
    );
    assert!(
        khong.contains("khong.pdf") && khong.contains("a.pdf"),
        "{khong}"
    );
}

#[test]
fn i_hd_05_read_the_order_thread() {
    let (rig, sv) = rig(routes(token_ok()));
    let kq = both(&rig, &sv, "doc-chuoi", json!({"nguon": "N1", "don": "7"}));
    let tin = kq["tin"].as_array().unwrap();
    assert_eq!(
        tin.iter()
            .map(|t| t["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["c1", "m2", "m3"],
        "oldest first"
    );
    assert_eq!(tin[0]["nguoi"], "Trần Thị B");
    assert_eq!(tin[1]["noi_dung"], "đã nhận");
    assert!(tin[1]["luc"].as_str().unwrap().starts_with("2026-12-15T"));
    assert_eq!(
        tin[2]["tep"],
        json!([{"ten": "bv.dxf", "url": "https://contoso.sharepoint.com/bv.dxf"}])
    );

    let chua_co = both_fail(&rig, &sv, "doc-chuoi", json!({"nguon": "N1", "don": "8"}));
    assert!(chua_co.contains("chưa có chuỗi"), "{chua_co}");
}

#[test]
fn i_wf_01_unknown_label_lists_the_labels() {
    let (rig, sv) = rig(routes(token_ok()));
    let loi = both_fail(
        &rig,
        &sv,
        "doc-don",
        json!({"nguon": "N1", "don": "7", "tai_khoan": "Khong"}),
    );
    assert!(
        loi.contains("`Khong`") && loi.contains("AI") && loi.contains("Nguoi"),
        "{loi}"
    );
    assert!(sv.requests().is_empty());
}

#[test]
fn i_wf_02_no_label_and_no_default_points_at_the_accounts_tab() {
    let (rig, sv) = rig(routes(token_ok()));
    rig.run(&["tab", "tai-khoan", "dang-xuat", "AI"]);
    let loi = both_fail(&rig, &sv, "doc-don", json!({"nguon": "N1", "don": "7"}));
    assert_eq!(loi.matches("tab Tài khoản").count(), 2, "{loi}");
    let d = both(
        &rig,
        &sv,
        "doc-don",
        json!({"nguon": "N1", "don": "7", "tai_khoan": "Nguoi"}),
    );
    assert_eq!(d["ma"], "AB-7");
}

#[test]
fn i_wf_04_tool_reports_sign_in_again() {
    let (rig, sv) = rig(routes(route(
        "POST /tenant/oauth2/v2.0/token",
        "400 Bad Request",
        json!({"error": "invalid_grant"}),
    )));
    let kq = act(
        &rig,
        &sv,
        "tool",
        "doc-don",
        &json!({"nguon": "N1", "don": "7"}),
        true,
    );
    assert!(!kq.ok);
    assert_eq!(kq.value, "Tài khoản `AI` cần đăng nhập lại");
}

#[test]
fn i_wf_07_unknown_source_and_missing_role() {
    let (rig, sv) = rig(routes(token_ok()));
    let thieu = both_fail(
        &rig,
        &sv,
        "liet-ke-don",
        json!({"nguon": "N2", "loc": {"do_kho": ["1"]}}),
    );
    assert!(
        thieu.contains("`N2`") && thieu.contains("độ khó"),
        "{thieu}"
    );
    let khong = both_fail(&rig, &sv, "liet-ke-don", json!({"nguon": "Khong"}));
    assert!(khong.contains("`Khong`") && khong.contains("N1"), "{khong}");
    assert!(sv.requests().is_empty());
}

#[test]
fn i_tk_11_action_without_client_id_sends_nothing() {
    let (rig, sv) = rig(routes(token_ok()));
    for mode in ["block", "tool"] {
        let kq = act(
            &rig,
            &sv,
            mode,
            "doc-don",
            &json!({"nguon": "N1", "don": "7"}),
            false,
        );
        assert!(!kq.ok);
        let loi = kq.value.as_str().unwrap();
        assert!(
            loi.contains("client_id") && loi.contains("cài đặt"),
            "{loi}"
        );
    }
    assert!(sv.requests().is_empty());
}

#[test]
fn i_tk_12_action_keeps_microsofts_reason() {
    let mut r = routes(token_ok());
    r.insert(1, route("GET /v1.0/teams/g1/channels/k1/messages", "403 Forbidden", json!({"error": {"code": "Forbidden", "message": "User is not a member of the channel"}})));
    let (rig, sv) = rig(r);
    let loi = both_fail(&rig, &sv, "doc-chuoi", json!({"nguon": "N1", "don": "7"}));
    assert_eq!(
        loi.matches("User is not a member of the channel").count(),
        2,
        "{loi}"
    );
}

#[test]
fn unknown_action_and_bad_input_are_errors() {
    let (rig, sv) = rig(routes(token_ok()));
    assert!(!act(&rig, &sv, "block", "khong-co", &json!({}), true).ok);
    let thieu = both_fail(&rig, &sv, "doc-don", json!({"nguon": "N1"}));
    assert!(thieu.contains("`don`"), "{thieu}");
}
