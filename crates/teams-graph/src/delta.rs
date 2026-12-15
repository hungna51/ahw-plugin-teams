//! Reading `items/delta` pages of a list.

use serde_json::Value;

/// Ids of changed and of removed items across the pages of one delta round.
pub fn doc_delta(trang: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut doi, mut xoa) = (Vec::<String>::new(), Vec::<String>::new());
    for t in trang {
        let Ok(v) = serde_json::from_str::<Value>(t) else {
            continue;
        };
        for it in v["value"].as_array().into_iter().flatten() {
            let Some(id) = it["id"].as_str() else {
                continue;
            };
            let ds = if it.get("@removed").is_some() || it.get("deleted").is_some() {
                &mut xoa
            } else {
                &mut doi
            };
            if !ds.iter().any(|x| x == id) {
                ds.push(id.to_string());
            }
        }
    }
    doi.retain(|x| !xoa.contains(x));
    (doi, xoa)
}

/// `(next page, delta link)` of one page. The delta link is on the last page only.
pub fn lien_ket(trang: &str) -> (Option<String>, Option<String>) {
    let v: Value = serde_json::from_str(trang).unwrap_or_default();
    let lay = |k: &str| v[k].as_str().map(str::to_string);
    (lay("@odata.nextLink"), lay("@odata.deltaLink"))
}
