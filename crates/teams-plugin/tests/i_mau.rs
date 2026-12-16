//! Sample workflows in `examples/`: every block is a plugin or AHW builtin kind, every wire lands on a real port.
use serde_json::Value;
use std::collections::HashMap;
use std::fs;

const AHW: [&str; 5] = ["if", "merge", "run_workflow", "ai", "approval"];

fn doc(rel: &str) -> String {
    let p = format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

fn ports(b: &Value, key: &str) -> Vec<String> {
    b[key]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| p["name"].as_str().unwrap().into())
        .collect()
}

#[test]
fn workflow_mau_dung_khoi_va_cong_that() {
    let toml: toml::Value = toml::from_str(&doc("plugin/plugin.toml")).unwrap();
    let mut plugin: HashMap<String, toml::Value> = HashMap::new();
    for b in toml["block"].as_array().unwrap() {
        plugin.insert(b["kind"].as_str().unwrap().into(), b.clone());
    }
    for ten in ["phan-loai", "lam-don"] {
        let wf: Value =
            serde_json::from_str(&doc(&format!("examples/quy-trinh-don/{ten}/workflow.json")))
                .unwrap();
        let mut khoi: HashMap<&str, &Value> = HashMap::new();
        for b in wf["blocks"].as_array().unwrap() {
            let (id, kind) = (b["id"].as_str().unwrap(), b["kind"].as_str().unwrap());
            if let Some(p) = plugin.get(kind) {
                let ra: Vec<String> = p["outputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|o| o["name"].as_str().unwrap().into())
                    .collect();
                assert_eq!(
                    ports(b, "outputs"),
                    ra,
                    "{ten}.{id}: cổng ra lệch plugin.toml"
                );
            } else {
                assert!(AHW.contains(&kind), "{ten}.{id}: kind `{kind}` không có");
            }
            if kind == "run_workflow" {
                let dich = b["config"]["workflow"].as_str().unwrap();
                let dich = if dich == "__self__" { ten } else { dich };
                doc(&format!("examples/quy-trinh-don/{dich}/workflow.json"));
            }
            khoi.insert(id, b);
        }
        for w in wf["wires"].as_array().unwrap() {
            for (k, loai) in [("from", "outputs"), ("to", "inputs")] {
                let (b, p) = w[k].as_str().unwrap().split_once('.').unwrap();
                assert!(
                    ports(khoi[b], loai).iter().any(|x| x == p),
                    "{ten}: dây {k} `{b}.{p}`"
                );
            }
        }
    }
}

#[test]
fn lam_don_goi_lai_chinh_no_o_khoi_don_nhan_job_goi() {
    let wf: Value =
        serde_json::from_str(&doc("examples/quy-trinh-don/lam-don/workflow.json")).unwrap();
    let b: HashMap<&str, &Value> = wf["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| (b["id"].as_str().unwrap(), b))
        .collect();
    assert_eq!(b["goi_lai"]["config"]["workflow"], "__self__");
    assert_eq!(b["goi_lai"]["config"]["block"], "don");
    assert_eq!(b["don"]["config"]["tu_nhan"], false); // DV2
    assert_eq!(b["don"]["config"]["max_in_flight"], 1); // DV8
}
