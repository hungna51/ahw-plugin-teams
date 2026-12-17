//! Reading orders, their attachments and their thread, for one source.

use crate::chat::{doc_hoi_thoai, doc_tep, doc_tin, url_tai_tep};
use crate::graph_client::{GraphClient, SCOPE_CHAT_DOC, YeuCau};
use crate::models::{CotList, DonTeams, LoiTeams, TepDinhKem, ThoList, TinNhan};
use crate::nguon::Nguon;
use crate::parse_graph::{doc_cot, doc_danh_sach, doc_toan_bo, id_nguoi_can, tim_list_nguoi};
use serde_json::Value;

const NOMETADATA: &str = "application/json;odata=nometadata";

fn loi(s: impl Into<String>) -> LoiTeams {
    LoiTeams::ThongThuong(s.into())
}

/// `(SharePoint scope, web address of the site)` of a list URL.
/// The scheme and port of the list URL are kept, so a test server works.
pub(crate) fn web_cua_list(list_url: &str) -> Result<(String, String), LoiTeams> {
    let u = reqwest::Url::parse(list_url).map_err(|e| loi(format!("URL danh sách lỗi: {e}")))?;
    let host = u
        .host_str()
        .ok_or_else(|| loi("URL danh sách thiếu host"))?
        .to_string();
    let duong = u.path();
    let site = duong
        .to_ascii_lowercase()
        .find("/lists/")
        .map_or("", |i| &duong[..i]);
    let goc = u.origin().ascii_serialization();
    Ok((scope_sharepoint(&host), format!("{goc}{site}")))
}

fn ma_hoa_site_id(site_id: &str) -> String {
    urlencoding::encode(site_id).replace("%2C", ",")
}

/// (host, site path, list segment) of a SharePoint list URL, as a Lists tab holds it:
/// `https://host/sites/X/Lists/Y/AllItems.aspx`, also when it sits encoded inside a query.
pub fn list_tu_url(url: &str) -> Option<(String, String, String)> {
    let url = urlencoding::decode(url).ok()?.into_owned();
    let host = url.strip_prefix("https://")?.split('/').next()?.to_owned();
    let lower = url.to_lowercase();
    let at = lower.rfind("/lists/")?;
    let seg: String = url[at + 7..].split(['/', '?', '&', '#']).next()?.to_owned();
    let before = &url[..at];
    let from = ["/sites/", "/teams/"]
        .iter()
        .filter_map(|p| before.to_lowercase().rfind(p))
        .max()?;
    let site_path = before[from..].to_owned();
    if seg.is_empty() || site_path.split('/').count() < 3 {
        return None;
    }
    Some((host, site_path, seg))
}

fn scope_sharepoint(host: &str) -> String {
    format!("offline_access https://{host}/AllSites.Read")
}

/// A SharePoint list inside a team's root site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DanhSachSite {
    pub site_id: String,
    pub list_id: String,
    pub ten: String,
    pub web_url: String,
}

/// The columns of a source's list and its orders.
pub struct DanhSach {
    pub cots: Vec<CotList>,
    pub don: Vec<DonTeams>,
}

impl GraphClient {
    /// Names of the people in the person columns of `t`, read from the site's user list.
    // shortcut: one request per person, in turn; batch them when a list has hundreds of people.
    async fn tai_nguoi(&self, site_id: &str, t: &ThoList) -> Result<Vec<String>, LoiTeams> {
        let ids = id_nguoi_can(t);
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ds = self
            .get_json(YeuCau::get(&format!(
                "/sites/{site_id}/lists?$select=id,webUrl,system&$top=999"
            )))
            .await?;
        let Some(uil) = tim_list_nguoi(&ds) else {
            return Ok(Vec::new());
        };
        let mut muc = Vec::new();
        for id in ids {
            let url = format!(
                "/sites/{site_id}/lists/{uil}/items/{}?$select=id&$expand=fields($select=Title)",
                urlencoding::encode(&id)
            );
            // A person who left the site has no row: the order then shows `#id`.
            if let Ok(js) = self.get_json(YeuCau::get(&url)).await {
                muc.push(js);
            }
        }
        Ok(vec![format!("{{\"value\":[{}]}}", muc.join(","))])
    }

    async fn doc_trang(&self, n: &Nguon, dong: Vec<String>) -> Result<DanhSach, LoiTeams> {
        let cot = self
            .get_json(YeuCau::get(&format!(
                "/sites/{}/lists/{}/columns",
                n.site_id, n.list_id
            )))
            .await?;
        let mut t = ThoList {
            cot,
            nguoi: Vec::new(),
            dong,
        };
        t.nguoi = self.tai_nguoi(&n.site_id, &t).await?;
        Ok(DanhSach {
            cots: doc_cot(&t.cot),
            don: doc_toan_bo(&t, &n.cot_chinh()),
        })
    }

    /// The orders in pages of list items (`{"value": [...]}`), as `tai_danh_sach` reads them.
    pub async fn doc_dong(&self, n: &Nguon, dong: Vec<String>) -> Result<DanhSach, LoiTeams> {
        self.doc_trang(n, dong).await
    }

    /// One delta round of the source's list: its pages and the link for the next round.
    /// `link` is the link the last round gave; `None` reads the whole list.
    pub async fn hoi_delta(
        &self,
        n: &Nguon,
        link: Option<&str>,
    ) -> Result<(Vec<String>, Option<String>), LoiTeams> {
        let dau = format!("/sites/{}/lists/{}/items/delta", n.site_id, n.list_id);
        let mut url = link.unwrap_or(&dau).to_string();
        let mut trang = Vec::new();
        // 200 pages of 200 items cover the 50 000 rows `tai_danh_sach` reads.
        for _ in 0..200 {
            let t = self.get_json(YeuCau::get(&url)).await?;
            let (sau, delta) = crate::delta::lien_ket(&t);
            trang.push(t);
            match (sau, delta) {
                (Some(sau), _) => url = sau,
                (None, delta) => return Ok((trang, delta)),
            }
        }
        Ok((trang, None))
    }

    /// Every order of the source (up to 50 000 rows).
    pub async fn tai_danh_sach(&self, n: &Nguon) -> Result<DanhSach, LoiTeams> {
        let url = format!(
            "/sites/{}/lists/{}/items?$expand=fields&$top=5000",
            n.site_id, n.list_id
        );
        let dong = self.get_trang(YeuCau::get(&url), 10).await?;
        self.doc_trang(n, dong).await
    }

    pub async fn tai_mot_don(
        &self,
        n: &Nguon,
        id: &str,
    ) -> Result<(Vec<CotList>, DonTeams), LoiTeams> {
        let url = format!(
            "/sites/{}/lists/{}/items/{}?$expand=fields",
            n.site_id,
            n.list_id,
            urlencoding::encode(id)
        );
        let muc = self.get_json(YeuCau::get(&url)).await?;
        let ds = self
            .doc_trang(n, vec![format!("{{\"value\":[{muc}]}}")])
            .await?;
        let don = ds
            .don
            .into_iter()
            .next()
            .ok_or_else(|| loi(format!("Không đọc được đơn `{id}` của nguồn `{}`", n.ten)))?;
        Ok((ds.cots, don))
    }

    /// Attachments of an order. They are SharePoint list-item attachments, read over SharePoint REST.
    pub async fn tep_cua_don(&self, n: &Nguon, id: &str) -> Result<Vec<TepDinhKem>, LoiTeams> {
        let (scope, web) = web_cua_list(&n.list_url)?;
        let url = format!(
            "{web}/_api/web/lists(guid'{}')/items({})/AttachmentFiles",
            n.list_id,
            urlencoding::encode(id)
        );
        let yc = YeuCau {
            accept: Some(NOMETADATA),
            ..YeuCau::get(&url).scope(&scope)
        };
        Ok(doc_tep(&self.get_json(yc).await?))
    }

    /// `(size in bytes, last modified)` of one attachment.
    pub async fn thong_tin_tep(
        &self,
        n: &Nguon,
        tep: &TepDinhKem,
    ) -> Result<(u64, String), LoiTeams> {
        let (scope, web) = web_cua_list(&n.list_url)?;
        let url = url_tai_tep(&web, &tep.duong_dan)
            .replace("/$value", "?$select=Length,TimeLastModified");
        let yc = YeuCau {
            accept: Some(NOMETADATA),
            ..YeuCau::get(&url).scope(&scope)
        };
        let v: Value =
            serde_json::from_str(&self.get_json(yc).await?).map_err(|e| loi(e.to_string()))?;
        // SharePoint sends the length as a string.
        let dai = v["Length"]
            .as_u64()
            .or_else(|| v["Length"].as_str()?.parse().ok())
            .unwrap_or(0);
        Ok((
            dai,
            v["TimeLastModified"].as_str().unwrap_or("").to_string(),
        ))
    }

    pub async fn tai_tep(&self, n: &Nguon, tep: &TepDinhKem) -> Result<Vec<u8>, LoiTeams> {
        let (scope, web) = web_cua_list(&n.list_url)?;
        let url = url_tai_tep(&web, &tep.duong_dan);
        let res = self.gui(YeuCau::get(&url).scope(&scope)).await?;
        res.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| loi(e.to_string()))
    }

    /// Downloads raw bytes from a hosted Microsoft Graph image or the source's SharePoint host.
    pub async fn tai_bytes_url(&self, n: &Nguon, url: &str) -> Result<Vec<u8>, LoiTeams> {
        let (muc, scope) = if url.starts_with('/') && !url.starts_with("//") {
            (url.to_string(), SCOPE_CHAT_DOC.to_string())
        } else {
            let parsed = reqwest::Url::parse(url)
                .map_err(|e| loi(format!("URL ảnh không hợp lệ `{url}`: {e}")))?;
            let path_and_query = || {
                let path = parsed
                    .path()
                    .strip_prefix("/v1.0")
                    .or_else(|| parsed.path().strip_prefix("/V1.0"))
                    .unwrap_or(parsed.path());
                match parsed.query() {
                    Some(q) => format!("{path}?{q}"),
                    None => path.to_string(),
                }
            };
            let is_graph_host = parsed.scheme().eq_ignore_ascii_case("https")
                && parsed
                    .host_str()
                    .is_some_and(|h| h.eq_ignore_ascii_case("graph.microsoft.com"))
                && (parsed.path().starts_with("/v1.0/") || parsed.path().starts_with("/V1.0/"));
            let matches_cfg_graph = reqwest::Url::parse(self.goc_graph())
                .ok()
                .is_some_and(|g| g.origin() == parsed.origin());
            if is_graph_host || matches_cfg_graph {
                (path_and_query(), SCOPE_CHAT_DOC.to_string())
            } else if let Ok((sc, web)) = web_cua_list(&n.list_url)
                && let Ok(web_u) = reqwest::Url::parse(&web)
                && web_u.origin() == parsed.origin()
            {
                (url.to_string(), sc)
            } else {
                return Err(loi(format!(
                    "Từ chối tải URL ngoài Microsoft Graph hoặc SharePoint của nguồn: {url}"
                )));
            }
        };
        let res = self.gui(YeuCau::get(&muc).scope(&scope)).await?;
        res.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| loi(e.to_string()))
    }

    /// The order's thread, oldest message first.
    // shortcut: the thread is found only through the order's conversation column, in the
    // source's team. Add the search and channel-scan fallbacks when an order lacks the column.
    pub async fn tai_chuoi(&self, n: &Nguon, don: &DonTeams) -> Result<Vec<TinNhan>, LoiTeams> {
        let h = doc_hoi_thoai(&don.hoi_thoai_meta)
            .into_iter()
            .next()
            .ok_or_else(|| loi(format!("Đơn `{}` chưa có chuỗi tin nhắn", don.title)))?;
        let goc = format!(
            "/teams/{}/channels/{}/messages/{}",
            n.nhom_id,
            urlencoding::encode(&h.channel_id),
            urlencoding::encode(&h.conv_id)
        );
        let mut tin = doc_tin(
            &self
                .get_json(YeuCau::get(&goc).scope(SCOPE_CHAT_DOC))
                .await?,
        );
        // 50 replies a page; 20 pages cover a thread of 1000 replies.
        for trang in self
            .get_trang(
                YeuCau::get(&format!("{goc}/replies?$top=50")).scope(SCOPE_CHAT_DOC),
                20,
            )
            .await?
        {
            tin.extend(doc_tin(&trang));
        }
        tin.sort_by_key(|t| t.luc);
        Ok(tin)
    }

    pub async fn nhom_cua_toi(&self) -> Result<Vec<(String, String)>, LoiTeams> {
        let js = self
            .get_json(YeuCau::get("/me/joinedTeams?$select=id,displayName"))
            .await?;
        Ok(doc_danh_sach(&js))
    }

    pub async fn kenh_cua_nhom(&self, nhom_id: &str) -> Result<Vec<(String, String)>, LoiTeams> {
        let js = self
            .get_json(YeuCau::get(&format!(
                "/teams/{}/channels?$select=id,displayName",
                urlencoding::encode(nhom_id)
            )))
            .await?;
        Ok(doc_danh_sach(&js))
    }

    /// The lists of a team: those of its root site, then the lists pinned as tabs in its
    /// channels, which may live in another site.
    pub async fn danh_sach_cua_nhom(&self, nhom_id: &str) -> Result<Vec<DanhSachSite>, LoiTeams> {
        let site_js = self
            .get_json(YeuCau::get(&format!(
                "/groups/{}/sites/root?$select=id",
                urlencoding::encode(nhom_id)
            )))
            .await?;
        let site_v: Value = serde_json::from_str(&site_js).map_err(|e| loi(e.to_string()))?;
        let site_id = site_v["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| loi("Không lấy được site gốc của nhóm."))?
            .to_string();
        let mut ds = self.danh_sach_cua_site(&site_id).await?;
        // Best effort: a channel or tab that cannot be read leaves the root lists as they are.
        if let Ok(tabs) = self.list_ghim_trong_kenh(nhom_id).await {
            for (host, site_path, seg) in tabs {
                let Ok(js) = self
                    .get_json(YeuCau::get(&format!(
                        "/sites/{host}:{site_path}?$select=id"
                    )))
                    .await
                else {
                    continue;
                };
                let Some(id) = serde_json::from_str::<Value>(&js)
                    .ok()
                    .and_then(|v| v["id"].as_str().map(str::to_owned))
                else {
                    continue;
                };
                let Ok(lists) = self.danh_sach_cua_site(&id).await else {
                    continue;
                };
                let duoi = format!("/lists/{}", seg.to_lowercase());
                for l in lists {
                    let url = urlencoding::decode(&l.web_url)
                        .map(|u| u.to_lowercase())
                        .unwrap_or_default();
                    if url.trim_end_matches('/').ends_with(&duoi)
                        && !ds.iter().any(|d| d.list_id == l.list_id)
                    {
                        ds.push(l);
                    }
                }
            }
        }
        Ok(ds)
    }

    /// (host, site path, list segment) of every Lists tab pinned in the team's channels.
    async fn list_ghim_trong_kenh(
        &self,
        nhom_id: &str,
    ) -> Result<Vec<(String, String, String)>, LoiTeams> {
        let mut out: Vec<(String, String, String)> = Vec::new();
        for (kenh_id, _) in self.kenh_cua_nhom(nhom_id).await? {
            let Ok(js) = self
                .get_json(YeuCau::get(&format!(
                    "/teams/{}/channels/{}/tabs?$select=id,displayName,configuration",
                    urlencoding::encode(nhom_id),
                    urlencoding::encode(&kenh_id)
                )))
                .await
            else {
                continue;
            };
            let v: Value = serde_json::from_str(&js).unwrap_or(Value::Null);
            for tab in v["value"].as_array().into_iter().flatten() {
                let cfg = &tab["configuration"];
                for key in ["websiteUrl", "contentUrl"] {
                    if let Some(t) = cfg[key].as_str().and_then(list_tu_url)
                        && !out.contains(&t)
                    {
                        out.push(t);
                        break;
                    }
                }
            }
        }
        Ok(out)
    }

    async fn danh_sach_cua_site(&self, site_id: &str) -> Result<Vec<DanhSachSite>, LoiTeams> {
        let lists_js = self
            .get_json(YeuCau::get(&format!(
                "/sites/{}/lists?$select=id,displayName,webUrl,system&$top=999",
                ma_hoa_site_id(site_id)
            )))
            .await?;
        let lists_v: Value = serde_json::from_str(&lists_js).map_err(|e| loi(e.to_string()))?;
        let ds = lists_v["value"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| l.get("system").is_none_or(Value::is_null))
            .filter_map(|l| {
                let list_id = l["id"].as_str()?.to_string();
                let web_url = l["webUrl"].as_str().unwrap_or("").to_string();
                if web_url.to_ascii_lowercase().ends_with("/_catalogs/users") {
                    return None;
                }
                let ten = l["displayName"].as_str().unwrap_or(&list_id).to_string();
                Some(DanhSachSite {
                    site_id: site_id.to_owned(),
                    list_id,
                    ten,
                    web_url,
                })
            })
            .collect();
        Ok(ds)
    }

    pub async fn cot_cua_list(
        &self,
        site_id: &str,
        list_id: &str,
    ) -> Result<Vec<CotList>, LoiTeams> {
        let js = self
            .get_json(YeuCau::get(&format!(
                "/sites/{}/lists/{}/columns",
                ma_hoa_site_id(site_id),
                urlencoding::encode(list_id)
            )))
            .await?;
        Ok(doc_cot(&js))
    }
}

#[cfg(test)]
mod tests {
    use super::web_cua_list;

    #[test]
    fn web_of_a_list_url() {
        let (host, web) =
            web_cua_list("https://contoso.sharepoint.com/sites/A/Lists/B/AllItems.aspx").unwrap();
        assert_eq!(
            (host.as_str(), web.as_str()),
            (
                "offline_access https://contoso.sharepoint.com/AllSites.Read",
                "https://contoso.sharepoint.com/sites/A"
            )
        );
        let (host, web) = web_cua_list("http://127.0.0.1:8080/sites/A/Lists/B").unwrap();
        assert_eq!(
            (host.as_str(), web.as_str()),
            (
                "offline_access https://127.0.0.1/AllSites.Read",
                "http://127.0.0.1:8080/sites/A"
            )
        );
        assert_eq!(
            web_cua_list("https://contoso.sharepoint.com/Lists/B")
                .unwrap()
                .1,
            "https://contoso.sharepoint.com"
        );
    }
}
