//! Setup tab tests (`I-GD-08` from `specs/plugin-teams-tests.md`).

use crate::support;

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::process::Stdio;
use support::{FakeServer, Rig, route};

fn run_tab(rig: &Rig, sv_url: &str, args: &[&str], stdin_json: &Value) -> std::process::Output {
    let mut cmd = rig.command();
    cmd.args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", sv_url)
        .env("AHW_TEAMS_GRAPH_URL", sv_url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin_json.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    for text in [&out.stdout, &out.stderr] {
        let s = String::from_utf8_lossy(text);
        assert!(!s.contains("SECRET-TOKEN"), "token leaked: {s}");
    }
    out
}

fn tab_json(rig: &Rig, sv_url: &str, args: &[&str], stdin_json: &Value) -> Value {
    let out = run_tab(rig, sv_url, args, stdin_json);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("bad json {e}: {s}"))
}

fn setup_server() -> FakeServer {
    let token = route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({
            "access_token": "ACC",
            "refresh_token": "SECRET-TOKEN-R2",
            "expires_in": 3600,
            "scope": "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All"
        }),
    );
    FakeServer::start(vec![
        token,
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [
                {"id": "g1", "displayName": "Nhóm Sản Xuất"},
                {"id": "g2", "displayName": "Nhóm Thiết Kế"}
            ]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels",
            "200 OK",
            json!({"value": [{"id": "k1", "displayName": "Đơn mới"}]}),
        ),
        route(
            "GET /v1.0/teams/g2/channels",
            "200 OK",
            json!({"value": [
                {"id": "k2", "displayName": "Chung"},
                {"id": "k2b", "displayName": "Đơn TK"}
            ]}),
        ),
        route(
            "GET /v1.0/groups/g1/sites/root",
            "200 OK",
            json!({"id": "s1"}),
        ),
        route(
            "GET /v1.0/groups/g2/sites/root",
            "200 OK",
            json!({"id": "s2"}),
        ),
        route(
            "GET /v1.0/sites/s1/lists/l1/columns",
            "200 OK",
            json!({"value": [
                {"name": "Title", "displayName": "Mã đơn", "text": {}},
                {"name": "TT", "displayName": "Trạng thái", "choice": {"choices": ["X"]}}
            ]}),
        ),
        route(
            "GET /v1.0/sites/s2/lists/l2/columns",
            "200 OK",
            json!({"value": [
                {"name": "Title", "displayName": "Mã đơn", "text": {}},
                {"name": "TT2", "displayName": "Trạng thái TK", "choice": {"choices": ["Mới", "Xong"]}},
                {"name": "HAN2", "displayName": "Hạn giao", "dateTime": {}},
                {"name": "NL2", "displayName": "Người làm", "personOrGroup": {}},
                {"name": "NC2", "displayName": "Người check", "personOrGroup": {}},
                {"name": "DK2", "displayName": "Độ khó", "number": {}}
            ]}),
        ),
        route(
            "GET /v1.0/sites/s1/lists",
            "200 OK",
            json!({"value": [
                {"id": "l1", "displayName": "Danh sách đơn", "webUrl": "{URL}/sites/A/Lists/B"},
                {"id": "uil", "displayName": "Users", "webUrl": "{URL}/sites/A/_catalogs/users", "system": {}}
            ]}),
        ),
        route(
            "GET /v1.0/sites/s2/lists",
            "200 OK",
            json!({"value": [
                {"id": "l2", "displayName": "Đơn thiết kế", "webUrl": "{URL}/sites/TK/Lists/Don"}
            ]}),
        ),
    ])
}

#[test]
fn i_gd_08_setup_tab_adds_assigns_roles_renames_removes_and_rejects_duplicate() {
    let sv = setup_server();
    let rig = Rig::new();
    let sources_path = rig.data().join("sources.json");

    // Initial view offers the two teams.
    let init = tab_json(&rig, &sv.url, &["tab", "thiet-lap"], &json!({}));
    let init_s = init.to_string();
    assert!(init_s.contains("Nhóm Sản Xuất") && init_s.contains("Nhóm Thiết Kế"));

    // Select team g2 to verify channel/list loading for team 2.
    let g2_screen = tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "chon-nhom"],
        &json!({"inputs": {"nhom": "g2"}}),
    );
    let g2_s = g2_screen.to_string();
    assert!(g2_s.contains("Đơn TK") && g2_s.contains("Đơn thiết kế"));

    // Add source "TK" in team g2 / channel k2b / list l2.
    tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "them"],
        &json!({
            "inputs": {
                "ten": "TK",
                "nhom": "g2",
                "kenh": "k2b",
                "danh_sach": "l2"
            }
        }),
    );
    let saved1: Value = serde_json::from_str(&fs::read_to_string(&sources_path).unwrap()).unwrap();
    assert_eq!(saved1["nguon"].as_array().unwrap().len(), 1);
    assert_eq!(saved1["nguon"][0]["ten"], "TK");
    assert_eq!(saved1["nguon"][0]["nhom_id"], "g2");
    assert_eq!(saved1["nguon"][0]["kenh_id"], "k2b");
    assert_eq!(saved1["nguon"][0]["site_id"], "s2");
    assert_eq!(saved1["nguon"][0]["list_id"], "l2");

    // Adding duplicate name "TK" fails clearly and leaves sources.json untouched.
    let sources_before = fs::read_to_string(&sources_path).unwrap();
    let dup = run_tab(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "them"],
        &json!({
            "inputs": {
                "ten": "TK",
                "nhom": "g1",
                "kenh": "k1",
                "danh_sach": "l1"
            }
        }),
    );
    assert!(!dup.status.success());
    let dup_err = String::from_utf8_lossy(&dup.stderr);
    assert!(
        dup_err.contains("TK"),
        "expected duplicate error: {dup_err}"
    );
    assert_eq!(
        fs::read_to_string(&sources_path).unwrap(),
        sources_before,
        "duplicate add must leave sources.json untouched"
    );

    // Assign column roles for "TK".
    tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "gan-vai"],
        &json!({
            "inputs": {
                "nguon": "TK",
                "trang_thai": "TT2",
                "han": "HAN2",
                "nguoi_lam": "NL2",
                "nguoi_check": "NC2",
                "do_kho": "DK2"
            }
        }),
    );
    let saved2: Value = serde_json::from_str(&fs::read_to_string(&sources_path).unwrap()).unwrap();
    assert_eq!(saved2["nguon"][0]["vai"]["trang_thai"], "TT2");
    assert_eq!(saved2["nguon"][0]["vai"]["han"], "HAN2");
    assert_eq!(saved2["nguon"][0]["vai"]["nguoi_lam"], "NL2");
    assert_eq!(saved2["nguon"][0]["vai"]["nguoi_check"], "NC2");
    assert_eq!(saved2["nguon"][0]["vai"]["do_kho"], "DK2");

    // Rename "TK" -> "ThietKe".
    tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "doi-ten"],
        &json!({"inputs": {"cu": "TK", "moi": "ThietKe"}}),
    );
    let saved3: Value = serde_json::from_str(&fs::read_to_string(&sources_path).unwrap()).unwrap();
    assert_eq!(saved3["nguon"][0]["ten"], "ThietKe");
    assert_eq!(saved3["nguon"][0]["vai"]["trang_thai"], "TT2");

    // Remove "ThietKe".
    tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "xoa"],
        &json!({"inputs": {"ten": "ThietKe"}}),
    );
    let saved4: Value = serde_json::from_str(&fs::read_to_string(&sources_path).unwrap()).unwrap();
    assert!(saved4["nguon"].as_array().unwrap().is_empty());
}

#[test]
fn i_gd_08b_rejects_mismatched_channel_invalid_column_and_surfaces_graph_error() {
    let mut sv_rs = vec![
        support::hanh_dong::token_ok(),
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [
                {"id": "g1", "displayName": "Nhóm Sản Xuất"},
                {"id": "g2", "displayName": "Nhóm Thiết Kế"}
            ]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels",
            "200 OK",
            json!({"value": [{"id": "k1", "displayName": "Đơn mới"}]}),
        ),
        route(
            "GET /v1.0/teams/g2/channels",
            "200 OK",
            json!({"value": [{"id": "k2b", "displayName": "Đơn TK"}]}),
        ),
        route(
            "GET /v1.0/groups/g1/sites/root",
            "200 OK",
            json!({"id": "contoso.sharepoint.com,s1,w1"}),
        ),
        route(
            "GET /v1.0/sites/contoso.sharepoint.com,s1,w1/lists/l1/columns",
            "200 OK",
            json!({"value": [
                {"name": "Title", "displayName": "Mã đơn", "text": {}},
                {"name": "TT", "displayName": "Trạng thái", "choice": {"choices": ["X"]}}
            ]}),
        ),
        route(
            "GET /v1.0/sites/contoso.sharepoint.com,s1,w1/lists",
            "200 OK",
            json!({"value": [{"id": "l1", "displayName": "Danh sách đơn", "webUrl": "{URL}/sites/A/Lists/B"}]}),
        ),
    ];
    let sv = FakeServer::start(std::mem::take(&mut sv_rs));
    let rig = Rig::new();
    let sources_path = rig.data().join("sources.json");

    // Changing team to g1 while leaving channel k2b (belonging to g2) must be refused.
    let bad_ch = run_tab(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "them"],
        &json!({
            "inputs": {
                "ten": "SaiKenh",
                "nhom": "g1",
                "kenh": "k2b",
                "danh_sach": "l1"
            }
        }),
    );
    assert!(!bad_ch.status.success());
    assert!(
        String::from_utf8_lossy(&bad_ch.stderr).contains("k2b"),
        "expected channel/team mismatch error"
    );
    assert!(!sources_path.exists());

    // Valid source add with composite comma site_id works without %2C encoding mismatch.
    let added = tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "them"],
        &json!({
            "inputs": {
                "ten": "SX",
                "nhom": "g1",
                "kenh": "k1",
                "danh_sach": "l1"
            }
        }),
    );
    assert!(added.to_string().contains("Tài khoản: `AI`"));

    // Verify "Gán vai cột" binds to the selected source and has no cross-source nguon switcher.
    let tbl = added["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "table")
        .unwrap();
    let role_act = tbl["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["label"].as_str().unwrap_or("").starts_with("Gán vai cột"))
        .expect("role assignment action");
    let role_cmd: Vec<&str> = role_act["command"]
        .as_array()
        .unwrap()
        .iter()
        .skip(1)
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(role_cmd, ["tab", "thiet-lap", "gan-vai", "SX"]);
    assert!(
        !role_act["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["name"] == "nguon"),
        "gan-vai popup must stay locked to active source SX"
    );

    // Assigning a column not present in SX's list fails without altering sources.json.
    let before = fs::read_to_string(&sources_path).unwrap();
    let bad_col = run_tab(
        &rig,
        &sv.url,
        &role_cmd,
        &json!({"inputs": {"trang_thai": "TT2"}}),
    );
    assert!(!bad_col.status.success());
    assert!(String::from_utf8_lossy(&bad_col.stderr).contains("TT2"));
    assert_eq!(fs::read_to_string(&sources_path).unwrap(), before);

    // Graph errors on channel/list/column fetch must surface instead of being swallowed.
    let err_sv = FakeServer::start(vec![
        support::hanh_dong::token_ok(),
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [{"id": "g1", "displayName": "Nhóm Sản Xuất"}]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels",
            "500 Internal Server Error",
            json!({"error": {"message": "channel boom"}}),
        ),
        route(
            "GET /v1.0/groups/g1/sites/root",
            "200 OK",
            json!({"id": "contoso.sharepoint.com,s1,w1"}),
        ),
        route(
            "GET /v1.0/sites/contoso.sharepoint.com,s1,w1/lists/l1/columns",
            "200 OK",
            json!({"value": [{"name": "Title", "displayName": "Mã đơn", "text": {}}]}),
        ),
        route(
            "GET /v1.0/sites/contoso.sharepoint.com,s1,w1/lists",
            "200 OK",
            json!({"value": [{"id": "l1", "displayName": "Danh sách đơn", "webUrl": "{URL}/sites/A/Lists/B"}]}),
        ),
    ]);
    let screen_err = tab_json(&rig, &err_sv.url, &["tab", "thiet-lap"], &json!({}));
    assert!(
        screen_err.to_string().contains("Lỗi đọc danh sách kênh"),
        "expected surfaced channel error: {screen_err}"
    );
}

/// The add-source form has no group box of its own: its command carries the group chosen
/// above, so channel and list can never belong to another group.
#[test]
fn the_add_form_takes_the_chosen_group_from_its_command() {
    let sv = setup_server();
    let rig = Rig::new();
    let screen = tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "chon-nhom"],
        &json!({"inputs": {"nhom": "g2"}}),
    );
    assert!(
        screen.to_string().contains("\"thiet-lap\",\"them\",\"g2\""),
        "the add command carries the chosen group: {screen}"
    );
    assert_eq!(
        screen.to_string().matches("\"name\":\"nhom\"").count(),
        1,
        "only the change-group form has a group box: {screen}"
    );

    tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "them", "g2"],
        &json!({"inputs": {"ten": "TK", "kenh": "k2b", "danh_sach": "l2"}}),
    );
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(rig.data().join("sources.json")).unwrap())
            .unwrap();
    assert_eq!(saved["nguon"][0]["nhom_id"], "g2");
    assert_eq!(saved["nguon"][0]["list_id"], "l2");
}

/// Lists pinned as channel tabs are offered as "channel › tab" and carry their channel; adding
/// one finds its list through its URL, even in another site, and keeps the tab's channel.
#[test]
fn a_list_pinned_as_a_channel_tab_is_offered_with_its_channel_and_added() {
    let token = route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({
            "access_token": "ACC",
            "refresh_token": "SECRET-TOKEN-R2",
            "expires_in": 3600,
            "scope": "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All"
        }),
    );
    let fb = json!({"entry": {"sharePoint": {"byPath": {"list": "/sites/VN/Lists/DonVN"}}}});
    let content = format!(
        "https://contoso.example/sites/VN/_layouts/15/FileBrowser.aspx?fileBrowser={}",
        urlencoding::encode(&fb.to_string())
    );
    let sv = FakeServer::start(vec![
        token,
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [{"id": "g1", "displayName": "Nhóm Sản Xuất"}]}),
        ),
        // Before the channel list: the server matches by prefix, first route wins.
        route(
            "GET /v1.0/teams/g1/channels/k2/tabs",
            "200 OK",
            json!({"value": [
                {"id": "t1", "displayName": "Đơn VN", "configuration": {"websiteUrl": null, "contentUrl": content}},
                {"id": "t2", "displayName": "Notes", "configuration": {"websiteUrl": "https://onenote.com/"}}
            ]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/tabs",
            "200 OK",
            json!({"value": []}),
        ),
        route(
            "GET /v1.0/teams/g1/channels",
            "200 OK",
            json!({"value": [
                {"id": "k1", "displayName": "Chung"},
                {"id": "k2", "displayName": "Đơn mới"}
            ]}),
        ),
        route(
            "GET /v1.0/groups/g1/sites/root",
            "200 OK",
            json!({"id": "s1"}),
        ),
        route(
            "GET /v1.0/sites/contoso.example:/sites/VN",
            "200 OK",
            json!({"id": "s3"}),
        ),
        route(
            "GET /v1.0/sites/s1/lists",
            "200 OK",
            json!({"value": [{"id": "l1", "displayName": "Danh sách đơn", "webUrl": "{URL}/sites/A/Lists/B"}]}),
        ),
        route(
            "GET /v1.0/sites/s3/lists",
            "200 OK",
            json!({"value": [
                {"id": "l3", "displayName": "Đơn 2026", "webUrl": "https://contoso.example/sites/VN/Lists/DonVN"},
                {"id": "l4", "displayName": "Khác", "webUrl": "https://contoso.example/sites/VN/Lists/Khac"}
            ]}),
        ),
    ]);
    let rig = Rig::new();
    let s = tab_json(&rig, &sv.url, &["tab", "thiet-lap"], &json!({})).to_string();
    assert!(
        s.contains("Đơn mới › Đơn VN"),
        "the tab, named with its channel: {s}"
    );
    assert!(s.contains("Danh sách đơn (chưa ghim vào kênh)"), "{s}");
    assert!(!s.contains("Khác") && !s.contains("Notes"), "{s}");

    // The add uses the tab's channel, whatever the channel box says.
    let value = "tab:k2\u{1f}https://contoso.example/sites/VN/Lists/DonVN";
    tab_json(
        &rig,
        &sv.url,
        &["tab", "thiet-lap", "them", "g1"],
        &json!({"inputs": {"ten": "VN", "kenh": "k1", "danh_sach": value}}),
    );
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(rig.data().join("sources.json")).unwrap())
            .unwrap();
    assert_eq!(saved["nguon"][0]["kenh_id"], "k2");
    assert_eq!(saved["nguon"][0]["site_id"], "s3");
    assert_eq!(saved["nguon"][0]["list_id"], "l3");
}

/// Document libraries, wikis and hidden lists of a site are not offered as order lists.
#[test]
fn libraries_wikis_and_hidden_lists_are_not_offered() {
    let token = route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({
            "access_token": "ACC",
            "refresh_token": "SECRET-TOKEN-R2",
            "expires_in": 3600,
            "scope": "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All"
        }),
    );
    let sv = FakeServer::start(vec![
        token,
        route(
            "GET /v1.0/me/joinedTeams",
            "200 OK",
            json!({"value": [{"id": "g1", "displayName": "Nhóm Sản Xuất"}]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/tabs",
            "200 OK",
            json!({"value": []}),
        ),
        route(
            "GET /v1.0/teams/g1/channels",
            "200 OK",
            json!({"value": [{"id": "k1", "displayName": "Chung"}]}),
        ),
        route(
            "GET /v1.0/groups/g1/sites/root",
            "200 OK",
            json!({"id": "s1"}),
        ),
        route(
            "GET /v1.0/sites/s1/lists",
            "200 OK",
            json!({"value": [
                {"id": "l1", "displayName": "Đơn 2026", "webUrl": "{URL}/sites/A/Lists/D", "list": {"template": "genericList", "hidden": false}},
                {"id": "l2", "displayName": "Documents", "webUrl": "{URL}/sites/A/Shared Documents", "list": {"template": "documentLibrary", "hidden": false}},
                {"id": "l3", "displayName": "Teams Wiki Data", "webUrl": "{URL}/sites/A/Teams Wiki Data", "list": {"template": "webPageLibrary", "hidden": false}},
                {"id": "l4", "displayName": "Yêu cầu Truy nhập", "webUrl": "{URL}/sites/A/Lists/AR", "list": {"template": "genericList", "hidden": true}}
            ]}),
        ),
    ]);
    let rig = Rig::new();
    let s = tab_json(&rig, &sv.url, &["tab", "thiet-lap"], &json!({})).to_string();
    assert!(s.contains("Đơn 2026"), "{s}");
    for gone in ["Documents", "Teams Wiki Data", "Yêu cầu Truy nhập"] {
        assert!(!s.contains(gone), "{gone} is offered: {s}");
    }
}
