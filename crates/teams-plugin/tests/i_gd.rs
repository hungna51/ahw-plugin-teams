//! I-GD-06a from specs/plugin-teams-tests.md, at the library: the people of a channel, and
//! writing a person who is not on the site yet (task P9). The screen that uses it comes with P17.

mod support;

use serde_json::{Value, json};
use support::{FakeServer, MemStore, route};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::ghi::tim_thanh_vien;
use teams_graph::graph_client::GraphClient;
use teams_graph::nguon::SoNguon;
use teams_graph::tai_khoan::TaiKhoan;

#[tokio::test]
async fn i_gd_06a_four_members_and_one_ensureuser_for_a_person_new_to_the_site() {
    let nguoi = |n: u32| json!({"displayName": format!("Người {n}"), "userId": format!("u{n}"), "email": format!("n{n}@example.com")});
    let sv = FakeServer::start(vec![
        route(
            "POST /tenant/oauth2/v2.0/token",
            "200 OK",
            json!({"access_token": "ACC", "refresh_token": "R2", "expires_in": 3600,
            "scope": "ChannelMember.Read.All https://127.0.0.1/AllSites.Manage https://127.0.0.1/AllSites.Write https://127.0.0.1/AllSites.Read"}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/members",
            "200 OK",
            json!({"value": (1..=4).map(nguoi).collect::<Vec<_>>()}),
        ),
        route(
            "POST /sites/A/_api/web/ensureuser",
            "200 OK",
            json!({"Id": 31}),
        )
        .contains("n3@example.com"),
    ]);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);
    let n = SoNguon::doc(&rig.data())
        .unwrap()
        .tim("N1")
        .unwrap()
        .clone();
    let cau_hinh = CauHinh {
        tenant_id: "tenant".into(),
        client_id: "client".into(),
        cong_ty: String::new(),
        goc_dang_nhap: sv.url.clone(),
        goc_graph: sv.url.clone(),
    };
    let tk = TaiKhoan {
        nhan: "AI".into(),
        id: "id-ai".into(),
        ten: "AI".into(),
        email: "ai@example.com".into(),
    };
    let gc = GraphClient::new(cau_hinh, Box::new(MemStore::with("id-ai", "R1")), tk).unwrap();

    let ds = gc.thanh_vien_kenh(&n).await.unwrap();
    let ten: Vec<&str> = ds.iter().map(|t| t.ten.as_str()).collect();
    assert_eq!(
        ten,
        ["Người 1", "Người 2", "Người 3", "Người 4"],
        "exactly the four members"
    );

    // Person 3 has no row on the site: one `ensureuser` adds them and gives the id to write.
    let ba = tim_thanh_vien(&ds, "Người 3").unwrap();
    assert_eq!(gc.ma_nguoi(&n, &ba.email).await.unwrap(), "31");
    let goi: Vec<String> = sv
        .requests()
        .into_iter()
        .filter(|r| r.starts_with("POST /sites/A/_api/web/ensureuser"))
        .collect();
    assert_eq!(goi.len(), 1, "{goi:?}");
}

fn run_tab_env(
    rig: &support::Rig,
    sv_url: &str,
    args: &[&str],
    stdin_json: &Value,
    extra_env: &[(&str, &str)],
) -> Value {
    use std::io::Write;
    use std::process::Stdio;
    let mut cmd = rig.command();
    cmd.args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", sv_url)
        .env("AHW_TEAMS_GRAPH_URL", sv_url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin_json.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("SECRET-TOKEN"),
        "token leaked in stdout: {stdout}"
    );
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("bad json {e}: {stdout}"))
}

fn run_tab(rig: &support::Rig, sv_url: &str, args: &[&str], stdin_json: &Value) -> Value {
    run_tab_env(rig, sv_url, args, stdin_json, &[])
}

fn cmd_of_action<'a>(screen: &'a Value, label: &str) -> Vec<&'a str> {
    let mut all_actions: Vec<&Value> = Vec::new();
    if let Some(arr) = screen["actions"].as_array() {
        all_actions.extend(arr);
    }
    if let Some(secs) = screen["sections"].as_array() {
        for s in secs {
            if let Some(arr) = s["actions"].as_array() {
                all_actions.extend(arr);
            }
        }
    }
    let act = all_actions
        .into_iter()
        .find(|a| a["label"].as_str() == Some(label))
        .unwrap_or_else(|| panic!("action `{label}` not found in {screen}"));
    act["command"]
        .as_array()
        .unwrap()
        .iter()
        .skip(1) // skip exe name (`teams-plugin.exe`)
        .filter_map(Value::as_str)
        .collect()
}

fn detail_routes(token: support::Route) -> Vec<support::Route> {
    let mut rs = support::hanh_dong::routes(token);
    let members = json!({"value": [
        {"displayName": "Nguyễn Văn A", "userId": "u1", "email": "n1@example.com"},
        {"displayName": "Trần Thị B", "userId": "u2", "email": "n2@example.com"}
    ]});
    rs.insert(
        1,
        route("GET /v1.0/teams/g1/channels/k1/members", "200 OK", members),
    );
    rs
}

#[test]
fn i_gd_01a_orders_tab_filters_by_role_and_code_with_clickable_rows() {
    let mut items = Vec::new();
    for n in 1..=30usize {
        let mut it = support::hanh_dong::item(n);
        let code = if (11..=20).contains(&n) {
            format!("CD-{n}")
        } else {
            format!("AB-{n}")
        };
        let st = if n <= 20 { "X" } else { "Y" };
        it["fields"]["Title"] = json!(code);
        it["fields"]["TT"] = json!(st);
        items.push(it);
    }
    let mut rs = vec![
        support::hanh_dong::token_ok(),
        support::hanh_dong::raw(
            "GET /v1.0/sites/s1/lists/l1/columns",
            support::hanh_dong::COT,
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/15",
            "200 OK",
            json!({"id": "15", "fields": {"Title": "Nguyễn Văn A"}}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/16",
            "200 OK",
            json!({"id": "16", "fields": {"Title": "Trần Thị B"}}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items",
            "200 OK",
            json!({"value": items}),
        ),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [{"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"}, {"id": "uil", "webUrl": "{URL}/sites/A/_catalogs/users"}]}),
        ),
    ];
    let sv = FakeServer::start(std::mem::take(&mut rs));
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);

    let out = run_tab(
        &rig,
        &sv.url,
        &["tab", "don"],
        &json!({
            "inputs": {
                "nguon": "N1",
                "tai_khoan": "Nguoi",
                "trang_thai": "X",
                "tim": "AB"
            }
        }),
    );
    let sections = out["sections"].as_array().expect("sections array");
    let tbl = sections
        .iter()
        .find(|s| s["view"] == "table")
        .expect("table section");
    let rows = tbl["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 10, "expected 10 matching rows: {rows:?}");
    for (idx, row) in rows.iter().enumerate() {
        let id = row["id"].as_str().expect("row id");
        assert_eq!(id, (idx + 1).to_string());
        let joined = row["cells"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap_or(""))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(joined.contains("AB-") && joined.contains("X"), "{joined}");
    }
    let row_cmd = tbl["row_action"]["command"]
        .as_array()
        .expect("row_action command");
    let cmd_str: Vec<&str> = row_cmd.iter().filter_map(|v| v.as_str()).collect();
    assert!(
        cmd_str.contains(&"chi-tiet") && cmd_str.contains(&"Nguoi"),
        "row_action must pass selected account & detail subcommand: {cmd_str:?}"
    );
    let reqs = sv.requests();
    assert!(
        reqs.iter()
            .any(|r| r.starts_with("POST /tenant/oauth2/v2.0/token")
                && r.contains(support::TOKEN_NGUOI)),
        "expected selected account Nguoi token in requests: {reqs:?}"
    );
}

#[test]
fn i_gd_01b_orders_tab_caps_at_500_rows_and_asks_to_filter() {
    let page1: Vec<Value> = (1..=350).map(support::hanh_dong::item).collect();
    let page2: Vec<Value> = (351..=700).map(support::hanh_dong::item).collect();
    let sv = FakeServer::start(vec![
        support::hanh_dong::token_ok(),
        support::hanh_dong::raw(
            "GET /v1.0/sites/s1/lists/l1/columns",
            support::hanh_dong::COT,
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/15",
            "200 OK",
            json!({"id": "15", "fields": {"Title": "Nguyễn Văn A"}}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/16",
            "200 OK",
            json!({"id": "16", "fields": {"Title": "Trần Thị B"}}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items?page=2",
            "200 OK",
            json!({"value": page2}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/items",
            "200 OK",
            json!({"value": page1, "@odata.nextLink": "{URL}/v1.0/sites/s1/lists/l1/items?page=2"}),
        ),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [{"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"}, {"id": "uil", "webUrl": "{URL}/sites/A/_catalogs/users"}]}),
        ),
    ]);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);

    let out = run_tab(&rig, &sv.url, &["tab", "don"], &json!({}));
    let sections = out["sections"].as_array().expect("sections array");
    let tbl = sections
        .iter()
        .find(|s| s["view"] == "table")
        .expect("table section");
    assert_eq!(tbl["rows"].as_array().unwrap().len(), 500);
    let summary_text = sections
        .iter()
        .filter(|s| s["view"] == "text")
        .filter_map(|s| s["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        summary_text.contains("700")
            && summary_text.contains("500")
            && summary_text.contains("lọc"),
        "expected filter-more notice for 700 orders: {summary_text}"
    );
}

#[test]
fn i_gd_02_order_detail_edits_each_role_and_renders_new_values() {
    let sv1 = FakeServer::start(detail_routes(support::hanh_dong::token_ok()));
    let rig = support::Rig::new();
    rig.seed_sources(&sv1.url);

    let screen = run_tab(
        &rig,
        &sv1.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let edit_cmd = cmd_of_action(&screen, "Sửa đơn");

    let mut updated = support::hanh_dong::item(7);
    updated["fields"]["TT"] = json!("Y");
    updated["fields"]["DK"] = json!(3);
    updated["fields"]["HAN"] = json!("2026-12-25T00:00:00Z");
    updated["fields"]["NLLookupId"] = json!("16");
    updated["fields"]["NCLookupId"] = json!(["15"]);

    let mut rs2 = detail_routes(support::hanh_dong::token_ok());
    rs2.insert(
        1,
        route(
            "POST /sites/A/_api/web/ensureuser",
            "200 OK",
            json!({"Id": 15}),
        )
        .contains("n1@example.com"),
    );
    rs2.insert(
        1,
        route(
            "POST /sites/A/_api/web/ensureuser",
            "200 OK",
            json!({"Id": 16}),
        )
        .contains("n2@example.com"),
    );
    rs2.insert(
        1,
        route(
            "PATCH /v1.0/sites/s1/lists/l1/items/7/fields",
            "200 OK",
            json!({"TT": "Y"}),
        ),
    );
    if let Some(pos) = rs2
        .iter()
        .position(|r| r.khop == "GET /v1.0/sites/s1/lists/l1/items/7?")
    {
        rs2[pos] = route("GET /v1.0/sites/s1/lists/l1/items/7?", "200 OK", updated);
        let initial = support::hanh_dong::item(7);
        rs2.insert(
            pos,
            route(
                "GET /v1.0/sites/s1/lists/l1/items/7?",
                "200 OK",
                initial.clone(),
            )
            .once(),
        );
        rs2.insert(
            pos,
            route("GET /v1.0/sites/s1/lists/l1/items/7?", "200 OK", initial).once(),
        );
    }
    let sv2 = FakeServer::start(rs2);
    rig.seed_sources(&sv2.url);

    let after = run_tab(
        &rig,
        &sv2.url,
        &edit_cmd,
        &json!({
            "inputs": {
                "trang_thai": "Y",
                "han": "2026-12-25",
                "nguoi_lam": "Trần Thị B",
                "nguoi_check": "Nguyễn Văn A",
                "do_kho": "3"
            }
        }),
    );
    let patch_req = sv2
        .requests()
        .into_iter()
        .find(|r| r.starts_with("PATCH /v1.0/sites/s1/lists/l1/items/7/fields"))
        .expect("PATCH fields request");
    assert!(patch_req.contains("\"TT\":\"Y\""), "{patch_req}");
    assert!(patch_req.contains("\"DK\":3"), "{patch_req}");
    assert!(
        patch_req.contains("\"HAN\":\"2026-12-2"),
        "expected HAN in PATCH payload: {patch_req}"
    );
    assert!(patch_req.contains("\"NLLookupId\":\"16\""), "{patch_req}");
    assert!(patch_req.contains("\"NCLookupId\":[\"15\"]"), "{patch_req}");

    let serialized = after.to_string();
    assert!(
        serialized.contains("2026-12-25") && serialized.contains("Trần Thị B"),
        "expected updated order values on returned screen: {serialized}"
    );
}

#[test]
fn i_gd_02b_order_detail_multi_status_only_sends_changed_roles_and_splits_multi_choice() {
    let cot_multi = r#"{"value":[
      {"name":"Title","displayName":"Mã đơn","text":{}},
      {"name":"TT","displayName":"Trạng thái","choice":{"choices":["A","B","C"],"displayAs":"checkBoxes"}},
      {"name":"DK","displayName":"Độ khó","number":{}},
      {"name":"HAN","displayName":"Hạn","dateTime":{"format":"dateOnly"}},
      {"name":"NL","displayName":"Người làm","personOrGroup":{}},
      {"name":"NC","displayName":"Người check","personOrGroup":{"allowMultipleSelection":true}},
      {"name":"teamsConversationMetadata","displayName":"teamsConversationMetadata","hidden":true,"text":{}}
    ]}"#;
    let mut item7 = support::hanh_dong::item(7);
    item7["fields"]["TT"] = json!(["A", "B"]);

    let setup_routes = |item_before: Option<Value>, item_val: Value| {
        let mut rs = detail_routes(support::hanh_dong::token_ok());
        if let Some(pos) = rs
            .iter()
            .position(|r| r.khop == "GET /v1.0/sites/s1/lists/l1/columns")
        {
            rs[pos] = support::hanh_dong::raw("GET /v1.0/sites/s1/lists/l1/columns", cot_multi);
        }
        if let Some(pos) = rs
            .iter()
            .position(|r| r.khop == "GET /v1.0/sites/s1/lists/l1/items/7?")
        {
            rs[pos] = route("GET /v1.0/sites/s1/lists/l1/items/7?", "200 OK", item_val);
            if let Some(prev) = item_before {
                rs.insert(
                    pos,
                    route(
                        "GET /v1.0/sites/s1/lists/l1/items/7?",
                        "200 OK",
                        prev.clone(),
                    )
                    .once(),
                );
                rs.insert(
                    pos,
                    route("GET /v1.0/sites/s1/lists/l1/items/7?", "200 OK", prev).once(),
                );
            }
        }
        rs
    };

    let sv1 = FakeServer::start(setup_routes(None, item7.clone()));
    let rig = support::Rig::new();
    rig.seed_sources(&sv1.url);

    let screen = run_tab(
        &rig,
        &sv1.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let edit_cmd = cmd_of_action(&screen, "Sửa đơn");

    let mut updated_han = item7.clone();
    updated_han["fields"]["HAN"] = json!("2026-12-30T00:00:00Z");
    let mut rs2 = setup_routes(Some(item7.clone()), updated_han);
    rs2.insert(
        1,
        route(
            "PATCH /v1.0/sites/s1/lists/l1/items/7/fields",
            "200 OK",
            json!({"HAN": "2026-12-30T00:00:00Z"}),
        ),
    );
    let sv2 = FakeServer::start(rs2);
    rig.seed_sources(&sv2.url);

    // Submitting all prefilled values while changing only `han` must not re-send multi-status `"A, B"`.
    run_tab(
        &rig,
        &sv2.url,
        &edit_cmd,
        &json!({
            "inputs": {
                "trang_thai": "A, B",
                "han": "2026-12-30",
                "nguoi_lam": "Nguyễn Văn A",
                "nguoi_check": "",
                "do_kho": "1"
            }
        }),
    );
    let patch_han = sv2
        .requests()
        .into_iter()
        .find(|r| r.starts_with("PATCH /v1.0/sites/s1/lists/l1/items/7/fields"))
        .expect("PATCH fields for han");
    assert!(patch_han.contains("\"HAN\":\"2026-12-"), "{patch_han}");
    assert!(
        !patch_han.contains("\"TT\""),
        "unchanged multi-status must not be sent: {patch_han}"
    );

    // Changing multi-status via comma-separated input splits into Graph Collection array.
    let mut updated_tt = item7.clone();
    updated_tt["fields"]["TT"] = json!(["B", "C"]);
    let mut rs3 = setup_routes(Some(item7), updated_tt);
    rs3.insert(
        1,
        route(
            "PATCH /v1.0/sites/s1/lists/l1/items/7/fields",
            "200 OK",
            json!({"TT": ["B", "C"]}),
        ),
    );
    let sv3 = FakeServer::start(rs3);
    rig.seed_sources(&sv3.url);

    run_tab(
        &rig,
        &sv3.url,
        &edit_cmd,
        &json!({
            "inputs": {
                "trang_thai": "B, C",
                "han": "2026-12-20",
                "nguoi_lam": "Nguyễn Văn A",
                "nguoi_check": "",
                "do_kho": "1"
            }
        }),
    );
    let patch_tt = sv3
        .requests()
        .into_iter()
        .find(|r| r.starts_with("PATCH /v1.0/sites/s1/lists/l1/items/7/fields"))
        .expect("PATCH fields for multi TT");
    assert!(
        patch_tt.contains("\"TT\":[\"B\",\"C\"]"),
        "expected split multi-choice array in PATCH: {patch_tt}"
    );
}

#[test]
fn i_gd_02c_multi_choice_single_value_sends_array_and_stale_choices_skip_unchanged_role() {
    let cot_multi = r#"{"value":[
      {"name":"Title","displayName":"Mã đơn","text":{}},
      {"name":"TT","displayName":"Trạng thái","choice":{"choices":["A","B","C"],"displayAs":"checkBoxes"}},
      {"name":"DK","displayName":"Độ khó","number":{}},
      {"name":"HAN","displayName":"Hạn","dateTime":{"format":"dateOnly"}},
      {"name":"NL","displayName":"Người làm","personOrGroup":{}},
      {"name":"NC","displayName":"Người check","personOrGroup":{"allowMultipleSelection":true}},
      {"name":"teamsConversationMetadata","displayName":"teamsConversationMetadata","hidden":true,"text":{}}
    ]}"#;

    let setup_routes =
        |cot: &'static str, item_before: Value, item_after: Value, patch_body: Value| {
            let mut rs = detail_routes(support::hanh_dong::token_ok());
            if let Some(pos) = rs
                .iter()
                .position(|r| r.khop == "GET /v1.0/sites/s1/lists/l1/columns")
            {
                rs[pos] = support::hanh_dong::raw("GET /v1.0/sites/s1/lists/l1/columns", cot);
            }
            if let Some(pos) = rs
                .iter()
                .position(|r| r.khop == "GET /v1.0/sites/s1/lists/l1/items/7?")
            {
                rs[pos] = route("GET /v1.0/sites/s1/lists/l1/items/7?", "200 OK", item_after);
                rs.insert(
                    pos,
                    route(
                        "GET /v1.0/sites/s1/lists/l1/items/7?",
                        "200 OK",
                        item_before.clone(),
                    )
                    .once(),
                );
                rs.insert(
                    pos,
                    route(
                        "GET /v1.0/sites/s1/lists/l1/items/7?",
                        "200 OK",
                        item_before,
                    )
                    .once(),
                );
            }
            rs.insert(
                1,
                route(
                    "PATCH /v1.0/sites/s1/lists/l1/items/7/fields",
                    "200 OK",
                    patch_body,
                ),
            );
            rs
        };

    // 1. Multi-choice edited from ["A", "B"] to a single option "C" (no comma) must send ["C"].
    let mut item_ab = support::hanh_dong::item(7);
    item_ab["fields"]["TT"] = json!(["A", "B"]);
    let mut item_c = item_ab.clone();
    item_c["fields"]["TT"] = json!(["C"]);
    let sv1 = FakeServer::start(setup_routes(
        cot_multi,
        item_ab,
        item_c,
        json!({"TT": ["C"]}),
    ));
    let rig = support::Rig::new();
    rig.seed_sources(&sv1.url);
    let screen1 = run_tab(
        &rig,
        &sv1.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let edit_cmd1 = cmd_of_action(&screen1, "Sửa đơn");
    run_tab(
        &rig,
        &sv1.url,
        &edit_cmd1,
        &json!({
            "inputs": {
                "trang_thai": "C",
                "han": "2026-12-20",
                "nguoi_lam": "Nguyễn Văn A",
                "nguoi_check": "",
                "do_kho": "1"
            }
        }),
    );
    let patch_single_multi = sv1
        .requests()
        .into_iter()
        .find(|r| r.starts_with("PATCH /v1.0/sites/s1/lists/l1/items/7/fields"))
        .expect("PATCH fields for single multi-choice value");
    assert!(
        patch_single_multi.contains("\"TT\":[\"C\"]"),
        "expected single multi-choice value as JSON array: {patch_single_multi}"
    );

    // 2. Stale single-choice value "Cũ" (not in ["X", "Y"]) while editing only `han` omits TT.
    let mut item_stale_single = support::hanh_dong::item(7);
    item_stale_single["fields"]["TT"] = json!("Cũ");
    let mut item_stale_single_after = item_stale_single.clone();
    item_stale_single_after["fields"]["HAN"] = json!("2026-12-30T00:00:00Z");
    let sv2 = FakeServer::start(setup_routes(
        support::hanh_dong::COT,
        item_stale_single,
        item_stale_single_after,
        json!({"HAN": "2026-12-30T00:00:00Z"}),
    ));
    rig.seed_sources(&sv2.url);
    let screen2 = run_tab(
        &rig,
        &sv2.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let edit_cmd2 = cmd_of_action(&screen2, "Sửa đơn");
    run_tab(
        &rig,
        &sv2.url,
        &edit_cmd2,
        &json!({
            "inputs": {
                "trang_thai": "Cũ",
                "han": "2026-12-30",
                "nguoi_lam": "Nguyễn Văn A",
                "nguoi_check": "",
                "do_kho": "1"
            }
        }),
    );
    let patch_stale_single = sv2
        .requests()
        .into_iter()
        .find(|r| r.starts_with("PATCH /v1.0/sites/s1/lists/l1/items/7/fields"))
        .expect("PATCH fields for stale single choice");
    assert!(
        patch_stale_single.contains("\"HAN\":\"2026-12-"),
        "{patch_stale_single}"
    );
    assert!(
        !patch_stale_single.contains("\"TT\""),
        "unchanged stale single choice must be omitted: {patch_stale_single}"
    );

    // 3. Stale multi-choice ["Cũ", "A"] while editing only `han` omits TT.
    let mut item_stale_multi = support::hanh_dong::item(7);
    item_stale_multi["fields"]["TT"] = json!(["Cũ", "A"]);
    let mut item_stale_multi_after = item_stale_multi.clone();
    item_stale_multi_after["fields"]["HAN"] = json!("2026-12-31T00:00:00Z");
    let sv3 = FakeServer::start(setup_routes(
        cot_multi,
        item_stale_multi,
        item_stale_multi_after,
        json!({"HAN": "2026-12-31T00:00:00Z"}),
    ));
    rig.seed_sources(&sv3.url);
    let screen3 = run_tab(
        &rig,
        &sv3.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let edit_cmd3 = cmd_of_action(&screen3, "Sửa đơn");
    run_tab(
        &rig,
        &sv3.url,
        &edit_cmd3,
        &json!({
            "inputs": {
                "trang_thai": "Cũ, A",
                "han": "2026-12-31",
                "nguoi_lam": "Nguyễn Văn A",
                "nguoi_check": "",
                "do_kho": "1"
            }
        }),
    );
    let patch_stale_multi = sv3
        .requests()
        .into_iter()
        .find(|r| r.starts_with("PATCH /v1.0/sites/s1/lists/l1/items/7/fields"))
        .expect("PATCH fields for stale multi choice");
    assert!(
        patch_stale_multi.contains("\"HAN\":\"2026-12-"),
        "{patch_stale_multi}"
    );
    assert!(
        !patch_stale_multi.contains("\"TT\""),
        "unchanged stale multi choice must be omitted: {patch_stale_multi}"
    );
}

#[test]
fn i_gd_03a_order_detail_thread_renders_text_local_images_files_and_card_title() {
    let mut rs = detail_routes(support::hanh_dong::token_ok());
    let png_bytes: &[u8] = b"PNG-FAKE-IMAGE-1";
    let tin_goc = json!({
        "id": "c1",
        "messageType": "message",
        "createdDateTime": "2026-12-15T01:00:00Z",
        "from": {"user": {"displayName": "Trần Thị B"}},
        "body": {"contentType": "html", "content": "<p>đơn mới <img src=\"https://graph.microsoft.com/v1.0/teams/g1/channels/k1/messages/c1/hostedContents/img1/$value\"></p>"},
        "attachments": [
            {
                "id": "card1",
                "contentType": "application/vnd.microsoft.card.adaptive",
                "content": "{\"type\":\"AdaptiveCard\",\"body\":[{\"type\":\"TextBlock\",\"text\":\"Thẻ thông tin AB-7\"}]}"
            }
        ]
    });
    if let Some(pos) = rs
        .iter()
        .position(|r| r.khop == "GET /v1.0/teams/g1/channels/k1/messages/c1")
    {
        rs[pos] = route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "200 OK",
            tin_goc.clone(),
        );
    }
    rs.insert(
        1,
        support::hanh_dong::raw(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/hostedContents/img1/$value",
            "PNG-FAKE-IMAGE-1",
        )
        .header("Content-Type", "image/png"),
    );
    let sv = FakeServer::start(rs);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);

    let out = run_tab(
        &rig,
        &sv.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let thread = out["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "thread")
        .expect("thread section");
    let msgs = thread["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 3, "expected root + 2 replies: {msgs:?}");
    let root_text = msgs[0]["text"].as_str().unwrap_or("");
    assert!(
        root_text.contains("đơn mới") && root_text.contains("Thẻ thông tin AB-7"),
        "expected text + card title: {root_text}"
    );
    let imgs = msgs[0]["images"].as_array().expect("images array");
    assert_eq!(imgs.len(), 1, "{imgs:?}");
    let img_path = std::path::Path::new(imgs[0].as_str().unwrap());
    assert!(img_path.is_absolute() && img_path.exists(), "{img_path:?}");
    assert_eq!(std::fs::read(img_path).unwrap(), png_bytes);
    let all_files: Vec<String> = msgs
        .iter()
        .filter_map(|m| m["files"].as_array())
        .flatten()
        .filter_map(|f| f["name"].as_str().map(String::from))
        .collect();
    assert!(all_files.contains(&"bv.dxf".to_string()), "{all_files:?}");
}

#[test]
fn i_gd_03b_order_detail_sends_reply_with_tag_and_file_and_returns_updated_thread() {
    let rig = support::Rig::new();
    let note_path = rig.dir.path().join("ghi_chu.txt");
    std::fs::write(&note_path, b"NOI-DUNG-TEP").unwrap();

    let mut rs1 = detail_routes(support::hanh_dong::token_ok());
    let sv1 = FakeServer::start(std::mem::take(&mut rs1));
    rig.seed_sources(&sv1.url);
    let screen = run_tab(
        &rig,
        &sv1.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let send_cmd = cmd_of_action(&screen, "Gửi tin");

    let mut rs2 = detail_routes(support::hanh_dong::token_ok());
    rs2.insert(
        1,
        route(
            "GET /v1.0/teams/g1/channels/k1/filesFolder",
            "200 OK",
            json!({"id": "muc1", "parentReference": {"driveId": "d1"}}),
        ),
    );
    rs2.insert(
        1,
        route(
            "GET /v1.0/drives/d1/items/muc1",
            "404 Not Found",
            json!({"error": {"code": "itemNotFound"}}),
        ),
    );
    rs2.insert(
        1,
        route(
            "PUT /v1.0/drives/d1/items/muc1",
            "201 Created",
            json!({"name": "ghi_chu.txt", "webUrl": "https://contoso.sharepoint.com/ghi_chu.txt", "eTag": "\"{00000000-0000-0000-0000-00000000000B},1\""}),
        ),
    );
    rs2.insert(
        1,
        route(
            "POST /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "201 Created",
            json!({"id": "m4"}),
        ),
    );
    if let Some(pos) = rs2
        .iter()
        .position(|r| r.khop == "GET /v1.0/teams/g1/channels/k1/messages/c1/replies")
    {
        rs2[pos] = route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": [
                {"id": "m2", "messageType": "message", "createdDateTime": "2026-12-15T02:00:00Z", "from": {"user": {"displayName": "Nguyễn Văn A"}}, "body": {"contentType": "html", "content": "<p>đã nhận</p>"}, "attachments": []},
                {"id": "m4", "messageType": "message", "createdDateTime": "2026-12-15T04:00:00Z", "from": {"user": {"displayName": "AI"}}, "body": {"contentType": "html", "content": "<p>@Trần Thị B Xong rồi</p>"}, "attachments": []}
            ]}),
        );
    }
    let sv2 = FakeServer::start(rs2);
    rig.seed_sources(&sv2.url);

    let after = run_tab(
        &rig,
        &sv2.url,
        &send_cmd,
        &json!({
            "inputs": {
                "noi_dung": "Xong rồi",
                "tag": "Trần Thị B",
                "tep": note_path.to_str().unwrap()
            }
        }),
    );
    let post_req = sv2
        .requests()
        .into_iter()
        .find(|r| r.starts_with("POST /v1.0/teams/g1/channels/k1/messages/c1/replies"))
        .expect("POST reply");
    assert!(
        post_req.contains("Trần Thị B")
            && post_req.contains("Xong rồi")
            && post_req.contains("ghi_chu.txt"),
        "{post_req}"
    );
    let thread = after["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "thread")
        .unwrap();
    let texts: Vec<&str> = thread["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["text"].as_str())
        .collect();
    assert!(
        texts.iter().any(|t| t.contains("Xong rồi")),
        "expected new reply in returned thread: {texts:?}"
    );
}

#[test]
fn i_gd_04_order_detail_downloads_and_attaches_files() {
    let rig = support::Rig::new();
    let dl_dir = rig.dir.path().join("downloads");
    let new_file = rig.dir.path().join("moi.dxf");
    std::fs::write(&new_file, b"DXF-NEW").unwrap();

    let mut rs = detail_routes(support::hanh_dong::token_ok());
    rs.insert(
        1,
        route(
            "POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add",
            "200 OK",
            json!({"FileName": "moi.dxf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/moi.dxf"}),
        ),
    );
    let sv = FakeServer::start(rs);
    rig.seed_sources(&sv.url);

    let screen = run_tab_env(
        &rig,
        &sv.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
        &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
    );
    let dl_cmd = cmd_of_action(&screen, "Tải tệp");
    run_tab_env(
        &rig,
        &sv.url,
        &dl_cmd,
        &json!({"inputs": {"tep": "/sites/A/Lists/B/Attachments/7/a.pdf"}}),
        &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
    );
    let saved = dl_dir.join("a.pdf");
    assert!(saved.exists(), "downloaded file must exist at {saved:?}");
    assert_eq!(std::fs::read(&saved).unwrap(), b"PDF-BYTES-OF-A");

    let attach_cmd = cmd_of_action(&screen, "Đính tệp");
    run_tab_env(
        &rig,
        &sv.url,
        &attach_cmd,
        &json!({"inputs": {"tep": new_file.to_str().unwrap()}}),
        &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
    );
    let reqs = sv.requests();
    assert!(
        reqs.iter().any(|r| r
            .starts_with("POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add")),
        "expected SharePoint attachment upload: {reqs:?}"
    );
}

#[test]
fn i_gd_05_send_message_from_detail_uses_selected_account_nguoi() {
    let token_keep_nguoi = route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({
            "access_token": "ACC",
            "refresh_token": support::TOKEN_NGUOI,
            "expires_in": 3600,
            "scope": "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All ChannelMessage.Read.All ChannelMessage.Send ChannelMember.Read.All Sites.ReadWrite.All https://127.0.0.1/AllSites.Read https://127.0.0.1/AllSites.Write"
        }),
    );
    let sv1 = FakeServer::start(detail_routes(token_keep_nguoi));
    let rig = support::Rig::new();
    rig.seed_sources(&sv1.url);

    let screen = run_tab(
        &rig,
        &sv1.url,
        &["tab", "chi-tiet", "N1", "Nguoi"],
        &json!({"row": "7"}),
    );
    let send_cmd = cmd_of_action(&screen, "Gửi tin");

    let mut rs2 = detail_routes(support::hanh_dong::token_ok());
    rs2.insert(
        1,
        route(
            "POST /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "201 Created",
            json!({"id": "m5"}),
        ),
    );
    let sv2 = FakeServer::start(rs2);
    rig.seed_sources(&sv2.url);

    run_tab(
        &rig,
        &sv2.url,
        &send_cmd,
        &json!({"inputs": {"noi_dung": "Gửi bằng Người"}}),
    );
    let reqs = sv2.requests();
    assert!(
        reqs.iter()
            .any(|r| r.starts_with("POST /tenant/oauth2/v2.0/token")
                && r.contains(support::TOKEN_NGUOI)),
        "expected Nguoi refresh token on detail send action: {reqs:?}"
    );
    assert!(
        reqs.iter()
            .any(|r| r.starts_with("POST /v1.0/teams/g1/channels/k1/messages/c1/replies")),
        "expected POST reply on send server: {reqs:?}"
    );
}

#[test]
fn i_gd_06b_denied_channel_members_reports_clear_error_while_showing_columns_thread_files() {
    let mut rs = support::hanh_dong::routes(support::hanh_dong::token_ok());
    rs.insert(
        1,
        route(
            "GET /v1.0/teams/g1/channels/k1/members",
            "403 Forbidden",
            json!({"error": {"code": "Authorization_RequestDenied", "message": "Insufficient privileges"}}),
        ),
    );
    let sv = FakeServer::start(rs);
    let rig = support::Rig::new();
    rig.seed_sources(&sv.url);

    let out = run_tab(
        &rig,
        &sv.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let serialized = out.to_string();
    assert!(
        serialized.contains("AB-7"),
        "expected order columns visible"
    );
    assert!(serialized.contains("đơn mới"), "expected thread visible");
    assert!(serialized.contains("a.pdf"), "expected attachments visible");
    assert!(
        serialized.contains("thành viên") && serialized.contains("403"),
        "expected clear channel-members permission error in detail screen: {serialized}"
    );
}

#[test]
fn i_gd_04b_download_avoids_overwrite_and_image_cache_skips_refetch() {
    let rig = support::Rig::new();
    let dl_dir = rig.dir.path().join("downloads");
    std::fs::create_dir_all(&dl_dir).unwrap();
    std::fs::write(dl_dir.join("a.pdf"), b"EXISTING-FILE").unwrap();

    let mut rs = detail_routes(support::hanh_dong::token_ok());
    let mut tin_goc = serde_json::from_str::<Value>(
        &support::hanh_dong::routes(support::hanh_dong::token_ok())
            .into_iter()
            .find(|r| r.khop == "GET /v1.0/teams/g1/channels/k1/messages/c1")
            .unwrap()
            .body,
    )
    .unwrap();
    tin_goc["body"]["content"] = json!(
        "<p>đơn mới <img src=\"https://graph.microsoft.com/v1.0/teams/g1/channels/k1/messages/c1/hostedContents/img1/$value\"></p>"
    );
    if let Some(pos) = rs
        .iter()
        .position(|r| r.khop == "GET /v1.0/teams/g1/channels/k1/messages/c1")
    {
        rs[pos] = route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "200 OK",
            tin_goc.clone(),
        );
    }
    rs.insert(
        1,
        support::hanh_dong::raw(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/hostedContents/img1/$value",
            "PNG-CACHED",
        )
        .header("Content-Type", "image/png"),
    );
    let sv1 = FakeServer::start(rs);
    rig.seed_sources(&sv1.url);

    let screen = run_tab_env(
        &rig,
        &sv1.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
        &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
    );
    let dl_cmd = cmd_of_action(&screen, "Tải tệp");
    run_tab_env(
        &rig,
        &sv1.url,
        &dl_cmd,
        &json!({"inputs": {"tep": "/sites/A/Lists/B/Attachments/7/a.pdf"}}),
        &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
    );
    assert_eq!(
        std::fs::read(dl_dir.join("a.pdf")).unwrap(),
        b"EXISTING-FILE"
    );
    let renamed = std::fs::read_dir(&dl_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n != "a.pdf")
        .expect("non-overwriting download file");
    assert_eq!(
        std::fs::read(dl_dir.join(renamed)).unwrap(),
        b"PDF-BYTES-OF-A"
    );

    // Reopening detail without image route on sv2 still serves cached image from disk.
    let mut rs2 = detail_routes(support::hanh_dong::token_ok());
    if let Some(pos) = rs2
        .iter()
        .position(|r| r.khop == "GET /v1.0/teams/g1/channels/k1/messages/c1")
    {
        rs2[pos] = route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "200 OK",
            tin_goc,
        );
    }
    let sv2 = FakeServer::start(rs2);
    rig.seed_sources(&sv2.url);
    let screen2 = run_tab(
        &rig,
        &sv2.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let thread2 = screen2["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "thread")
        .unwrap();
    let imgs = thread2["messages"][0]["images"].as_array().unwrap();
    assert_eq!(imgs.len(), 1, "{imgs:?}");
    assert!(
        !sv2.requests().iter().any(|r| r.contains("hostedContents")),
        "cached image must not re-fetch from server"
    );
}

#[test]
fn i_gd_04c_duplicate_attachment_filenames_select_by_path() {
    let rig = support::Rig::new();
    let dl_dir = rig.dir.path().join("downloads_dup");
    std::fs::create_dir_all(&dl_dir).unwrap();

    let mut rs = detail_routes(support::hanh_dong::token_ok());
    rs.retain(|r| !r.khop.contains("GetFileByServerRelativePath"));
    if let Some(pos) = rs.iter().position(|r| r.khop.contains("AttachmentFiles")) {
        rs[pos] = route(
            "GET /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles",
            "200 OK",
            json!({"value": [
                {"FileName": "a.pdf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/dir1/a.pdf"},
                {"FileName": "a.pdf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/dir2/a.pdf"},
            ]}),
        );
    }
    rs.insert(
        1,
        route(
            "GET /sites/A/_api/web/GetFileByServerRelativePath",
            "200 OK",
            json!({"Length": "8", "TimeLastModified": "2026-12-01T08:00:00Z"}),
        )
        .contains("dir1%2Fa.pdf"),
    );
    rs.insert(
        1,
        route(
            "GET /sites/A/_api/web/GetFileByServerRelativePath",
            "200 OK",
            json!({"Length": "8", "TimeLastModified": "2026-12-01T08:00:00Z"}),
        )
        .contains("dir2%2Fa.pdf"),
    );
    rs.insert(
        1,
        support::hanh_dong::raw(
            "GET /sites/A/_api/web/GetFileByServerRelativePath",
            "PDF-DIR1",
        )
        .contains("dir1%2Fa.pdf')/$value"),
    );
    rs.insert(
        1,
        support::hanh_dong::raw(
            "GET /sites/A/_api/web/GetFileByServerRelativePath",
            "PDF-DIR2",
        )
        .contains("dir2%2Fa.pdf')/$value"),
    );
    let sv = FakeServer::start(rs);
    rig.seed_sources(&sv.url);

    let screen = run_tab_env(
        &rig,
        &sv.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
        &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
    );
    let dl_cmd = cmd_of_action(&screen, "Tải tệp");
    run_tab_env(
        &rig,
        &sv.url,
        &dl_cmd,
        &json!({"inputs": {"tep": "/sites/A/Lists/B/Attachments/7/dir2/a.pdf"}}),
        &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
    );
    assert_eq!(std::fs::read(dl_dir.join("a.pdf")).unwrap(), b"PDF-DIR2");
}

#[test]
fn i_gd_04d_download_by_file_name_is_rejected_only_path_identifies_file() {
    let rig = support::Rig::new();
    let dl_dir = rig.dir.path().join("downloads_name");
    std::fs::create_dir_all(&dl_dir).unwrap();
    let sv = FakeServer::start(detail_routes(support::hanh_dong::token_ok()));
    rig.seed_sources(&sv.url);
    let screen = run_tab(
        &rig,
        &sv.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let dl_cmd = cmd_of_action(&screen, "Tải tệp");
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_tab_env(
            &rig,
            &sv.url,
            &dl_cmd,
            &json!({"inputs": {"tep": "a.pdf"}}),
            &[("AHW_SETTING_THU_MUC_TAI", dl_dir.to_str().unwrap())],
        )
    }));
    assert!(r.is_err(), "file name alone must not select an attachment");
    assert!(!dl_dir.join("a.pdf").exists());
}

#[test]
fn i_gd_03b_thread_over_500_messages_fetches_newest_image_skips_cutoff() {
    let rig = support::Rig::new();
    let mut rs = detail_routes(support::hanh_dong::token_ok());

    let tin_old = json!({
        "id": "c1",
        "messageType": "message",
        "createdDateTime": "2026-12-10T00:00:00Z",
        "from": {"user": {"displayName": "Trần Thị B"}},
        "body": {"contentType": "html", "content": "<p>old <img src=\"https://graph.microsoft.com/v1.0/teams/g1/channels/k1/messages/c1/hostedContents/img_old/$value\"></p>"},
        "attachments": []
    });
    let mut replies = Vec::new();
    for i in 1..=500usize {
        replies.push(json!({
            "id": format!("r{i}"),
            "messageType": "message",
            "createdDateTime": format!("2026-12-11T{:02}:{:02}:00Z", (i / 60) % 24, i % 60),
            "from": {"user": {"displayName": "Nguyễn Văn A"}},
            "body": {"contentType": "html", "content": format!("<p>msg {i}</p>")},
            "attachments": []
        }));
    }
    replies.push(json!({
        "id": "r501",
        "messageType": "message",
        "createdDateTime": "2026-12-16T12:00:00Z",
        "from": {"user": {"displayName": "Trần Thị B"}},
        "body": {"contentType": "html", "content": "<p>newest <img src=\"https://graph.microsoft.com/v1.0/teams/g1/channels/k1/messages/c1/replies/r501/hostedContents/img_new/$value\"></p>"},
        "attachments": []
    }));

    if let Some(pos) = rs
        .iter()
        .position(|r| r.khop == "GET /v1.0/teams/g1/channels/k1/messages/c1")
    {
        rs[pos] = route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "200 OK",
            tin_old,
        );
    }
    if let Some(pos) = rs
        .iter()
        .position(|r| r.khop == "GET /v1.0/teams/g1/channels/k1/messages/c1/replies")
    {
        rs[pos] = route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": replies}),
        );
    }
    rs.insert(
        1,
        support::hanh_dong::raw(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies/r501/hostedContents/img_new/$value",
            "PNG-NEWEST",
        )
        .header("Content-Type", "image/png"),
    );
    rs.insert(
        1,
        support::hanh_dong::raw(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/hostedContents/img_old/$value",
            "PNG-OLD",
        )
        .header("Content-Type", "image/png"),
    );

    let sv = FakeServer::start(rs);
    rig.seed_sources(&sv.url);
    let screen = run_tab(
        &rig,
        &sv.url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
    );
    let thread = screen["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "thread")
        .unwrap();
    let msgs = thread["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 500, "thread should cap at 500 newest messages");
    assert!(
        sv.requests().iter().any(|r| r.contains("img_new")),
        "newest visible image must be fetched: {:?}",
        sv.requests()
    );
    assert!(
        !sv.requests().iter().any(|r| r.contains("img_old")),
        "cut-off oldest message image must not be fetched"
    );
}

#[test]
fn i_gd_07_tai_bytes_url_refuses_external_host() {
    struct MemStore;
    impl teams_graph::tai_khoan::TokenStore for MemStore {
        fn doc(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some("tok".into()))
        }
        fn ghi(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn xoa(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    let rig = support::Rig::new();
    rig.seed_sources("https://contoso.sharepoint.com");
    let sv_evil = FakeServer::start(vec![route(
        "GET /steal",
        "200 OK",
        json!({"secret": "leaked"}),
    )]);
    let cfg = teams_graph::cau_hinh::CauHinh {
        cong_ty: "tenant".into(),
        tenant_id: "tenant".into(),
        client_id: "app-ai".into(),
        goc_dang_nhap: "https://login.microsoftonline.com".into(),
        goc_graph: "https://graph.microsoft.com".into(),
    };
    let so_nguon = teams_graph::nguon::SoNguon::doc(&rig.data()).unwrap();
    let so_tk = teams_graph::tai_khoan::SoTaiKhoan::doc(&rig.data()).unwrap();
    let nguon = so_nguon.tim("N1").unwrap();
    let tk = so_tk.tim("AI").unwrap().clone();
    let gc = teams_graph::graph_client::GraphClient::new(cfg, Box::new(MemStore), tk).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let external = format!("{}/steal", sv_evil.url);
    let err = rt.block_on(gc.tai_bytes_url(nguon, &external)).unwrap_err();
    assert!(
        err.msg().contains("Từ chối"),
        "expected external URL rejection: {}",
        err.msg()
    );
    assert!(
        sv_evil.requests().is_empty(),
        "bearer token must never be sent to external host: {:?}",
        sv_evil.requests()
    );
}
