//! Read actions I-HD-01..05 and I-WF-01, 02, 04, 07 from specs/plugin-teams-tests.md,
//! plus I-TK-11 and I-TK-12 on a real action. Every case runs as a block and as a tool.

use crate::support;

use serde_json::json;
use support::hanh_dong::{act, act_ahw, act_block, both, both_fail, rig, routes, token_ok};
use support::{TOKEN_AI, TOKEN_NGUOI, route};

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

/// G25: every call of the assistant in AHW failed, as AHW wraps the arguments and the answer.
#[test]
fn i_hd_16_a_tool_called_by_ahw_answers_in_its_envelope() {
    let (rig, sv) = rig(routes(token_ok()));
    let args = json!({"nguon": "N1", "toi_da": 5});
    let kq = act_ahw(&rig, &sv, "liet-ke-don", &args);
    assert!(kq.ok, "{}", kq.stderr);
    assert_eq!(kq.value["result"]["don"].as_array().unwrap().len(), 5);
    let kq = act_ahw(&rig, &sv, "liet-ke-don", &json!({"nguon": "Không có"}));
    assert!(kq.ok, "{}", kq.stderr);
    assert!(kq.value["error"].as_str().unwrap().contains("Không có"));
}

/// An order code given for the id: SharePoint says it in its own way.
#[test]
fn i_hd_17_the_files_of_an_order_that_is_not_there_say_so() {
    let mut routes = routes(token_ok());
    routes.insert(
        0,
        route(
            "GET /sites/A/_api/web/lists(guid'l1')/items(999)/AttachmentFiles",
            "400 Bad Request",
            json!({"odata.error": {"code": "-2147024809, System.ArgumentException",
                "message": {"lang": "vi-VN", "value": "Khoản mục không tồn tại."}}}),
        ),
    );
    let (rig, sv) = rig(routes);
    let kq = act_ahw(
        &rig,
        &sv,
        "liet-ke-tep",
        &json!({"nguon": "N1", "don": "999"}),
    );
    let why = kq.value["error"].as_str().unwrap();
    assert!(
        why.starts_with("Không có đơn có id `999` trên Lists."),
        "{why}"
    );
}

/// G23: the count, whether an order is done, and columns by the start of their title.
#[test]
fn i_hd_15_list_orders_counts_says_what_is_done_and_gives_named_columns() {
    let (rig, sv) = rig(routes(token_ok()));
    let kq = act_block(
        &rig,
        &sv,
        "liet-ke-don",
        &json!({"nguon": "N1", "toi_da": 41, "cot": ["Người l", "Không có"]}),
        None,
        &[("AHW_SETTING_TRANG_THAI_XONG", "x; Hủy")],
    );
    assert!(kq.ok, "{}", kq.stderr);
    let kq = kq.value;
    assert_eq!(kq["tong"], 150);
    assert_eq!(kq["cac_nguon"], json!(["N1", "N2"]));
    let don = kq["don"].as_array().unwrap();
    assert_eq!(don.len(), 41);
    assert_eq!(don[0]["cot"], json!({"Người làm": "Nguyễn Văn A"}));
    assert_eq!(
        (&don[39]["xong"], &don[40]["xong"]),
        (&json!(true), &json!(false))
    );

    // The count is of what the filter lets through; no columns asked, none given.
    let loc = both(
        &rig,
        &sv,
        "liet-ke-don",
        json!({"nguon": "N1", "toi_da": 5, "loc": {"trang_thai": ["X"]}}),
    );
    assert_eq!(loc["tong"], 40);
    assert!(loc["don"][0].get("cot").is_none());
    // Without the setting only the two usual statuses mean done.
    assert_eq!(loc["don"][0]["xong"], false);

    let sai = both_fail(
        &rig,
        &sv,
        "liet-ke-don",
        json!({"nguon": "N1", "cot": "Hạn"}),
    );
    assert!(sai.contains("cot"), "{sai}");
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

#[test]
fn block_reads_source_from_config_when_in_is_empty() {
    let (rig, sv) = rig(routes(token_ok()));
    let kq = act_block(
        &rig,
        &sv,
        "liet-ke-don",
        &json!({}),
        Some(&json!({"nguon": "N1"})),
        &[],
    );
    assert!(kq.ok, "{}", kq.stderr);
    let don = kq.value["don"].as_array().unwrap();
    assert_eq!(don.len(), 100);
    assert_eq!(don[0]["nguon"], "N1");
}

#[test]
fn block_in_port_overrides_config_source() {
    let (rig, sv) = rig(routes(token_ok()));
    let kq = act_block(
        &rig,
        &sv,
        "liet-ke-don",
        &json!({"nguon": "N1", "loc": {"do_kho": ["1"]}}),
        Some(&json!({"nguon": "N2"})),
        &[],
    );
    assert!(kq.ok, "{}", kq.stderr);
    let don = kq.value["don"].as_array().unwrap();
    assert!(!don.is_empty());
    assert_eq!(don[0]["nguon"], "N1");
}

#[test]
fn block_uses_account_from_config() {
    let token_nguoi = route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({
            "access_token": "ACC-NGUOI",
            "refresh_token": "SECRET-TOKEN-R2",
            "expires_in": 3600,
            "scope": "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All ChannelMessage.Read.All ChannelMessage.Send ChannelMember.Read.All Sites.ReadWrite.All https://127.0.0.1/AllSites.Read https://127.0.0.1/AllSites.Write"
        }),
    )
    .contains(TOKEN_NGUOI);
    let mut r = vec![token_nguoi];
    r.extend(routes(token_ok()));
    let (rig, sv) = rig(r);
    let kq = act_block(
        &rig,
        &sv,
        "liet-ke-don",
        &json!({}),
        Some(&json!({"nguon": "N1", "tai_khoan": "Nguoi"})),
        &[],
    );
    assert!(kq.ok, "{}", kq.stderr);
    let yc = sv.requests();
    assert!(
        yc.iter()
            .any(|x| x.starts_with("POST /tenant") && x.contains(TOKEN_NGUOI)),
        "token request must use Nguoi's refresh token"
    );
    assert!(
        !yc.iter().any(|x| x.contains(TOKEN_AI)),
        "must not use AI's token"
    );
    assert!(
        yc.iter().any(|x| x.starts_with("GET /v1.0/")
            && x.to_ascii_lowercase()
                .contains("authorization: bearer acc-nguoi")),
        "Graph request must carry Nguoi's access token"
    );
}

#[test]
fn empty_config_strings_keep_defaults() {
    let (rig, sv) = rig(routes(token_ok()));
    let empty_cfg = json!({"nguon": "", "tai_khoan": ""});
    // Rig has N1 and N2, so empty nguon must fail just like missing config.
    let thieu = act_block(&rig, &sv, "liet-ke-don", &json!({}), Some(&empty_cfg), &[]);
    assert!(!thieu.ok);
    let loi = thieu.value.as_str().unwrap();
    assert!(loi.contains("nguon"), "{loi}");
    assert!(sv.requests().is_empty());

    // Passing nguon on `in` with empty tai_khoan in config uses the default workflow account (AI).
    let kq = act_block(
        &rig,
        &sv,
        "liet-ke-don",
        &json!({"nguon": "N1"}),
        Some(&empty_cfg),
        &[],
    );
    assert!(kq.ok, "{}", kq.stderr);
    let yc = sv.requests();
    assert!(
        yc.iter()
            .any(|x| x.starts_with("POST /tenant") && x.contains(TOKEN_AI))
    );
    assert!(!yc.iter().any(|x| x.contains(TOKEN_NGUOI)));
}

#[test]
fn ahw_teams_tham_so_env_has_no_effect() {
    let (rig, sv) = rig(routes(token_ok()));
    let env = [("AHW_TEAMS_THAM_SO", r#"{"nguon":"N1","tai_khoan":"Nguoi"}"#)];
    let thieu = act_block(&rig, &sv, "liet-ke-don", &json!({}), None, &env);
    assert!(!thieu.ok, "AHW_TEAMS_THAM_SO must no longer supply nguon");
    assert!(thieu.value.as_str().unwrap().contains("nguon"));
    assert!(sv.requests().is_empty());

    let kq = act_block(
        &rig,
        &sv,
        "liet-ke-don",
        &json!({"nguon": "N1"}),
        None,
        &env,
    );
    assert!(kq.ok, "{}", kq.stderr);
    let yc = sv.requests();
    assert!(
        yc.iter()
            .any(|x| x.starts_with("POST /tenant") && x.contains(TOKEN_AI)),
        "AHW_TEAMS_THAM_SO must not override the default account"
    );
    assert!(!yc.iter().any(|x| x.contains(TOKEN_NGUOI)));
}
