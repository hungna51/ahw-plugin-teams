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

fn run_tab(rig: &support::Rig, sv_url: &str, args: &[&str], stdin_json: &Value) -> Value {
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
