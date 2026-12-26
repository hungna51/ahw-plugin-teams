//! Fixture for the action tests: one list of 150 orders, its people, order 7's attachments and thread.

use super::{FakeServer, Rig, Route, route};
use serde_json::{Value, json};
use std::io::Write;
use std::process::Stdio;

pub const COT: &str = r#"{"value":[
  {"name":"Title","displayName":"Mã đơn","text":{}},
  {"name":"TT","displayName":"Trạng thái","choice":{"choices":["X","Y"]}},
  {"name":"DK","displayName":"Độ khó","number":{}},
  {"name":"HAN","displayName":"Hạn","dateTime":{"format":"dateOnly"}},
  {"name":"NL","displayName":"Người làm","personOrGroup":{}},
  {"name":"NC","displayName":"Người check","personOrGroup":{"allowMultipleSelection":true}},
  {"name":"teamsConversationMetadata","displayName":"teamsConversationMetadata","hidden":true,"text":{}}
]}"#;

pub const META: &str = r#"{"v1":[{"conversationId":"c1","channelId":"k1","teamId":"internal-1"}]}"#;

pub fn item(n: usize) -> Value {
    let mut f = json!({"Title": format!("AB-{n}"), "TT": if n <= 40 { "X" } else { "Y" }, "DK": 1, "NLLookupId": "15", "NCLookupId": ["15", "16"], "HAN": "2026-12-20T00:00:00Z"});
    if n == 7 {
        f["Attachments"] = json!(true);
        f["teamsConversationMetadata_x"] = json!(META);
    }
    json!({"id": n.to_string(), "eTag": format!("e{n}"), "webUrl": "", "fields": f})
}

pub fn token_ok() -> Route {
    let scope = "User.Read Team.ReadBasic.All Channel.ReadBasic.All TeamsTab.Read.All Sites.Read.All ChannelMessage.Read.All ChannelMessage.Send ChannelMember.Read.All Sites.ReadWrite.All https://127.0.0.1/AllSites.Read https://127.0.0.1/AllSites.Write";
    route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({"access_token": "ACC", "refresh_token": "SECRET-TOKEN-R2", "expires_in": 3600, "scope": scope}),
    )
}

pub fn raw(khop: &'static str, body: &str) -> Route {
    Route {
        body: body.to_string(),
        ..route(khop, "200 OK", json!(null))
    }
}

/// The list, its people, order 7's two attachments and its thread.
pub fn routes(token: Route) -> Vec<Route> {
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

pub struct Kq {
    pub ok: bool,
    /// `result` of the tool or `outputs.out` of the block; the error text on failure.
    pub value: Value,
    pub stderr: String,
}

/// Runs one action as a block (`{"job","inputs":{"in":args}}`) or as a tool (`args`).
pub fn act(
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
    run_action(rig, sv, mode, hanh_dong, &stdin, &[], client_id)
}

/// Runs one action as AHW calls a tool: the arguments are in `inputs`, and either answer comes
/// back in `outputs` of a run that went well. `value` is the whole of `outputs`.
pub fn act_ahw(rig: &Rig, sv: &FakeServer, hanh_dong: &str, args: &Value) -> Kq {
    let stdin = json!({"job": "tool", "inputs": args});
    run_action(rig, sv, "tool", hanh_dong, &stdin, &[], true)
}

/// Runs one action in `block` mode with optional `config` and extra environment variables.
pub fn act_block(
    rig: &Rig,
    sv: &FakeServer,
    hanh_dong: &str,
    args: &Value,
    config: Option<&Value>,
    env: &[(&str, &str)],
) -> Kq {
    let mut stdin = json!({"job": "j1", "inputs": {"in": args}});
    if let Some(cfg) = config {
        stdin["config"] = cfg.clone();
    }
    run_action(rig, sv, "block", hanh_dong, &stdin, env, true)
}

fn run_action(
    rig: &Rig,
    sv: &FakeServer,
    mode: &str,
    hanh_dong: &str,
    stdin: &Value,
    env: &[(&str, &str)],
    client_id: bool,
) -> Kq {
    let mut c = rig.command();
    c.args([mode, hanh_dong])
        .current_dir(rig.workspace())
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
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
        (true, _) if tra["outputs"].is_object() => tra["outputs"].clone(),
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
pub fn both(rig: &Rig, sv: &FakeServer, hanh_dong: &str, args: Value) -> Value {
    let [b, t] = ["block", "tool"].map(|m| {
        let kq = act(rig, sv, m, hanh_dong, &args, true);
        assert!(kq.ok, "{m} {hanh_dong} failed: {} {}", kq.value, kq.stderr);
        kq.value
    });
    assert_eq!(b, t, "block and tool answer the same");
    t
}

/// The action must fail both ways; returns the two error texts joined.
pub fn both_fail(rig: &Rig, sv: &FakeServer, hanh_dong: &str, args: Value) -> String {
    ["block", "tool"]
        .map(|m| {
            let kq = act(rig, sv, m, hanh_dong, &args, true);
            assert!(!kq.ok, "{m} {hanh_dong} should fail, got {}", kq.value);
            kq.value.as_str().unwrap().to_string()
        })
        .join("\n")
}

pub fn rig(routes: Vec<Route>) -> (Rig, FakeServer) {
    let (rig, sv) = (Rig::new(), FakeServer::start(routes));
    rig.seed_sources(&sv.url);
    (rig, sv)
}
