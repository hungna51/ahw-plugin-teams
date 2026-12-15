//! Read actions I-HD-01..05 and I-WF-01, 02, 04, 07 from specs/plugin-teams-tests.md,
//! plus I-TK-11 and I-TK-12 on a real action. Every case runs as a block and as a tool.

mod support;

use serde_json::{Value, json};
use std::io::Write;
use std::process::Stdio;
use support::{FakeServer, Rig, Route, route};

const COT: &str = r#"{"value":[
  {"name":"Title","displayName":"Mã đơn","text":{}},
  {"name":"TT","displayName":"Trạng thái","choice":{"choices":["X","Y"]}},
  {"name":"DK","displayName":"Độ khó","number":{}},
  {"name":"HAN","displayName":"Hạn","dateTime":{"format":"dateOnly"}},
  {"name":"NL","displayName":"Người làm","personOrGroup":{}},
  {"name":"NC","displayName":"Người check","personOrGroup":{"allowMultipleSelection":true}}
]}"#;

const META: &str = r#"{"v1":[{"conversationId":"c1","channelId":"k1","teamId":"internal-1"}]}"#;

fn item(n: usize) -> Value {
    let mut f = json!({"Title": format!("AB-{n}"), "TT": if n <= 40 { "X" } else { "Y" }, "DK": 1, "NLLookupId": "15", "NCLookupId": ["15", "16"], "HAN": "2026-12-20T00:00:00Z"});
    if n == 7 {
        f["Attachments"] = json!(true);
        f["teamsConversationMetadata_x"] = json!(META);
    }
    json!({"id": n.to_string(), "eTag": format!("e{n}"), "webUrl": "", "fields": f})
}

fn token_ok() -> Route {
    let scope = "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All ChannelMessage.Read.All https://127.0.0.1/AllSites.Read";
    route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({"access_token": "ACC", "refresh_token": "SECRET-TOKEN-R2", "expires_in": 3600, "scope": scope}),
    )
}

fn raw(khop: &'static str, body: &str) -> Route {
    Route {
        body: body.to_string(),
        ..route(khop, "200 OK", json!(null))
    }
}

/// The list, its people, order 7's two attachments and its thread.
fn routes(token: Route) -> Vec<Route> {
    let nguoi = |id: &str, ten: &str| json!({"id": id, "fields": {"Title": ten}});
    let tin = |id: &str, gio: &str, ai: &str, chu: &str| json!({"id": id, "messageType": "message", "createdDateTime": format!("2026-12-15T0{gio}:00:00Z"), "from": {"user": {"displayName": ai}}, "body": {"contentType": "html", "content": format!("<p>{chu}</p>")}, "attachments": []});
    let mut tra_loi_2 = tin("m3", "3", "Trần Thị B", "kèm bản vẽ");
    tra_loi_2["attachments"] = json!([{"id": "f1", "contentType": "reference", "contentUrl": "https://contoso.sharepoint.com/bv.dxf", "name": "bv.dxf"}]);
    vec![
        token,
        raw("GET /v1.0/sites/s1/lists/l1/columns", COT),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/15",
            "200 OK",
            nguoi("15", "Nguyễn Văn A"),
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/16",
            "200 OK",
            nguoi("16", "Trần Thị B"),
        ),
        route("GET /v1.0/sites/s1/lists/l1/items/8?", "200 OK", item(8)),
        route("GET /v1.0/sites/s1/lists/l1/items/7?", "200 OK", item(7)),
        route(
            "GET /v1.0/sites/s1/lists/l1/items?",
            "200 OK",
            json!({"value": (1..=150).map(item).collect::<Vec<_>>()}),
        ),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [{"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"}, {"id": "uil", "webUrl": "{URL}/sites/A/_catalogs/users"}]}),
        ),
        route(
            "GET /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles",
            "200 OK",
            json!({"value": [
                {"FileName": "a.pdf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/a.pdf"},
                {"FileName": "b.dxf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/b.dxf"},
            ]}),
        ),
        raw(
            "GET /sites/A/_api/web/GetFileByServerRelativePath",
            "PDF-BYTES-OF-A",
        )
        .contains("a.pdf')/$value"),
        route(
            "GET /sites/A/_api/web/GetFileByServerRelativePath",
            "200 OK",
            json!({"Length": "14", "TimeLastModified": "2026-12-01T08:00:00Z"}),
        )
        .contains("a.pdf"),
        route(
            "GET /sites/A/_api/web/GetFileByServerRelativePath",
            "200 OK",
            json!({"Length": "2048", "TimeLastModified": "2026-12-02T08:00:00Z"}),
        )
        .contains("b.dxf"),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": [tra_loi_2, tin("m2", "2", "Nguyễn Văn A", "đã nhận")]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "200 OK",
            tin("c1", "1", "Trần Thị B", "đơn mới"),
        ),
    ]
}

struct Kq {
    ok: bool,
    /// `result` of the tool or `outputs.out` of the block; the error text on failure.
    value: Value,
    stderr: String,
}

/// Runs one action as a block (`{"job","inputs":{"in":args}}`) or as a tool (`args`).
fn act(
    rig: &Rig,
    sv: &FakeServer,
    mode: &str,
    hanh_dong: &str,
    args: &Value,
    client_id: bool,
) -> Kq {
    let stdin = if mode == "block" {
        json!({"job": "j1", "inputs": {"in": args}})
    } else {
        args.clone()
    };
    let mut c = rig.command();
    c.args([mode, hanh_dong])
        .current_dir(rig.workspace())
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if client_id {
        c.env("AHW_SETTING_CLIENT_ID", "client");
    }
    let mut child = c.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    );
    assert!(
        !stdout.contains("SECRET-TOKEN") && !stderr.contains("SECRET-TOKEN"),
        "token printed by {mode} {hanh_dong}"
    );
    let tra: Value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
    let value = match (out.status.success(), mode) {
        (true, "block") => tra["outputs"]["out"].clone(),
        (true, _) => tra["result"].clone(),
        // A tool reports its error on stdout, a block on stderr.
        (false, "tool") => {
            assert!(
                tra["error"].is_string(),
                "tool error must be {{\"error\"}} on stdout: {stdout} / {stderr}"
            );
            tra["error"].clone()
        }
        (false, _) => json!(stderr),
    };
    Kq {
        ok: out.status.success(),
        value,
        stderr,
    }
}

/// The action must succeed and answer the same as a block and as a tool.
fn both(rig: &Rig, sv: &FakeServer, hanh_dong: &str, args: Value) -> Value {
    let [b, t] = ["block", "tool"].map(|m| {
        let kq = act(rig, sv, m, hanh_dong, &args, true);
        assert!(kq.ok, "{m} {hanh_dong} failed: {} {}", kq.value, kq.stderr);
        kq.value
    });
    assert_eq!(b, t, "block and tool answer the same");
    t
}

/// The action must fail both ways; returns the two error texts joined.
fn both_fail(rig: &Rig, sv: &FakeServer, hanh_dong: &str, args: Value) -> String {
    ["block", "tool"]
        .map(|m| {
            let kq = act(rig, sv, m, hanh_dong, &args, true);
            assert!(!kq.ok, "{m} {hanh_dong} should fail, got {}", kq.value);
            kq.value.as_str().unwrap().to_string()
        })
        .join("\n")
}

fn rig(routes: Vec<Route>) -> (Rig, FakeServer) {
    let (rig, sv) = (Rig::new(), FakeServer::start(routes));
    rig.seed_sources(&sv.url);
    (rig, sv)
}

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
