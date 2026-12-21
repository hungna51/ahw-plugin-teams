//! The query of the Orders tab (G14 v2, `docs/hop-dong-tab-don.md`): grouping, sorting and
//! filtering run in SharePoint as CAML, so counts are right and paging works.

use crate::bieu_mau::Cot;
use crate::che_do_xem::esc;
use crate::graph_client::{GraphClient, YeuCau};
use crate::models::LoiTeams;
use crate::nguon::Nguon;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const NOMETADATA: &str = "application/json;odata=nometadata";
pub const LO_MAC_DINH: usize = 100;
pub const LO_TOI_DA: usize = 500;
pub const TOI_DA_NHOM: usize = 2;
/// Values ticked in one column, which become one chain of `Or`.
pub const TOI_DA_GIA_TRI: usize = 50;
/// Values ticked in all the columns together.
pub const TOI_DA_GIA_TRI_TONG: usize = 100;
pub const TOI_DA_TEN_XEM: usize = 80;
/// The tick of "me" in a person column.
pub const TOI_CHINH_MINH: &str = "@Me";
/// Statuses that mean an order is done, so it is never overdue (G14 item 11); the plugin
/// setting `trang_thai_xong` replaces them.
pub const TRANG_THAI_XONG: [&str; 2] = ["Đã hoàn thành", "Đã nhập giá"];

fn loi(s: impl Into<String>) -> LoiTeams {
    LoiTeams::ThongThuong(s.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuongDoi {
    QuaHan,
    HomNay,
    BayNgay,
}

impl TuongDoi {
    fn tu(s: &str) -> Option<Self> {
        match s {
            "qua_han" => Some(Self::QuaHan),
            "hom_nay" => Some(Self::HomNay),
            "7_ngay" => Some(Self::BayNgay),
            _ => None,
        }
    }

    pub fn ten(self) -> &'static str {
        match self {
            Self::QuaHan => "qua_han",
            Self::HomNay => "hom_nay",
            Self::BayNgay => "7_ngay",
        }
    }
}

/// What one column of `loc` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocCot {
    /// Any of these values; `""` is an empty cell, `"@Me"` the signed-in person.
    GiaTri(Vec<String>),
    TuongDoi(TuongDoi),
}

/// The triple a view saves: group, sort and filter. Columns are internal names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoBa {
    pub nhom: Vec<String>,
    /// Column and `true` for Z to A.
    pub sap_xep: Option<(String, bool)>,
    pub loc: BTreeMap<String, LocCot>,
    /// A quick-filter tag (G14 điều 10): the column and the filters of the chosen tags, OR-ed,
    /// and AND-ed with the view. Not part of a saved view.
    pub tag: Option<(String, Vec<LocCot>)>,
}

/// A column that holds several values per order.
pub fn nhieu_gt(c: &Cot) -> bool {
    c.nhieu || c.kieu == "multichoice"
}

/// The values a choice column offers, in the order of the list.
pub fn gia_tri_lua_chon(c: &Cot) -> Vec<String> {
    let mut g = c.gia_tri.clone();
    g.extend(
        c.lua_chon
            .iter()
            .map(|l| l.gia_tri.clone())
            .filter(|x| !c.gia_tri.contains(x)),
    );
    g
}

fn tim<'a>(cots: &'a [Cot], ten: &str, ngu: &str) -> Result<&'a Cot, String> {
    cots.iter()
        .find(|c| c.ten == ten)
        .ok_or_else(|| format!("{ngu}: không có cột `{ten}` trong danh sách"))
}

fn ngay_ok(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

impl BoBa {
    /// Takes the keys `nhom`, `sap_xep` and `loc` of `v` that are present; absent keys stay.
    pub fn ghi_de(&mut self, v: &Value, cots: &[Cot]) -> Result<(), String> {
        if let Some(n) = v.get("nhom") {
            let ds = n.as_array().ok_or("`nhom` phải là danh sách")?;
            if ds.len() > TOI_DA_NHOM {
                return Err(format!("Nhóm tối đa {TOI_DA_NHOM} cấp"));
            }
            let mut nhom: Vec<String> = Vec::new();
            for g in ds {
                let c = g["cot"].as_str().ok_or("`nhom` cần dạng [{\"cot\": …}]")?;
                tim(cots, c, "Nhóm")?;
                if nhom.iter().any(|x| x == c) {
                    return Err(format!("Nhóm: cột `{c}` bị chọn hai lần"));
                }
                tim(cots, c, "Nhóm")?;
                nhom.push(c.to_string());
            }
            self.nhom = nhom;
            self.kiem_nhom(cots)?;
        }
        if let Some(s) = v.get("sap_xep") {
            self.sap_xep = match s {
                Value::Null => None,
                o => {
                    let c = o["cot"]
                        .as_str()
                        .ok_or("`sap_xep` cần dạng {\"cot\": …, \"giam\": …}")?;
                    let cot = tim(cots, c, "Sắp xếp")?;
                    if cot.kieu == "multiline" || cot.nhieu {
                        return Err(format!(
                            "Sắp xếp: không sắp xếp được theo cột `{c}` (cột nhiều dòng hoặc nhiều giá trị)"
                        ));
                    }
                    Some((c.to_string(), o["giam"].as_bool().unwrap_or(false)))
                }
            };
        }
        if let Some(l) = v.get("loc") {
            let o = l
                .as_object()
                .ok_or("`loc` phải là đối tượng {cột: giá trị}")?;
            let mut loc = BTreeMap::new();
            for (c, g) in o {
                let cot = tim(cots, c, "Lọc")?;
                let ngu = format!("Lọc cột `{c}`");
                if cot.kieu == "multiline" {
                    return Err(format!("{ngu}: không lọc được cột nhiều dòng"));
                }
                let ngay = matches!(cot.kieu.as_str(), "date" | "datetime");
                let moi = if let Some(ds) = g.as_array() {
                    if ds.len() > TOI_DA_GIA_TRI {
                        return Err(format!("{ngu}: tối đa {TOI_DA_GIA_TRI} giá trị"));
                    }
                    let vs = ds
                        .iter()
                        .map(|x| {
                            x.as_str()
                                .map(str::to_string)
                                .ok_or(format!("{ngu}: giá trị phải là chữ"))
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if let Some(x) = vs.iter().find(|x| ngay && !x.is_empty() && !ngay_ok(x)) {
                        return Err(format!("{ngu}: `{x}` không phải ngày dạng 2026-12-31"));
                    }
                    if vs.iter().any(|x| x == TOI_CHINH_MINH) && cot.kieu != "person" {
                        return Err(format!("{ngu}: `{TOI_CHINH_MINH}` chỉ dùng cho cột người"));
                    }
                    if vs.is_empty() {
                        continue;
                    }
                    LocCot::GiaTri(vs)
                } else if let Some(t) = g["tuong_doi"].as_str() {
                    let t = TuongDoi::tu(t)
                        .ok_or(format!("{ngu}: `tuong_doi` không có giá trị `{t}`"))?;
                    if !ngay {
                        return Err(format!("{ngu}: `tuong_doi` chỉ dùng cho cột ngày"));
                    }
                    LocCot::TuongDoi(t)
                } else {
                    return Err(format!(
                        "{ngu}: cần danh sách giá trị hoặc {{\"tuong_doi\": …}}"
                    ));
                };
                loc.insert(c.clone(), moi);
            }
            let tong: usize = loc
                .values()
                .map(|l| {
                    if let LocCot::GiaTri(v) = l {
                        v.len()
                    } else {
                        0
                    }
                })
                .sum();
            if tong > TOI_DA_GIA_TRI_TONG {
                return Err(format!(
                    "Lọc: tối đa {TOI_DA_GIA_TRI_TONG} giá trị tất cả các cột cộng lại"
                ));
            }
            self.loc = loc;
        }
        Ok(())
    }

    /// Checks the grouping: a multi-value column only leads, and only when it lists its values
    /// (one query per value needs them). Also run on views that did not come through `ghi_de`.
    pub fn kiem_nhom(&self, cots: &[Cot]) -> Result<(), String> {
        for (i, c) in self.nhom.iter().enumerate() {
            let cot = tim(cots, c, "Nhóm")?;
            if !nhieu_gt(cot) {
                continue;
            }
            if i > 0 {
                return Err(format!(
                    "Nhóm: cột nhiều giá trị `{c}` chỉ nhóm được ở cấp 1"
                ));
            }
            if !matches!(cot.kieu.as_str(), "choice" | "multichoice") {
                return Err(format!(
                    "Nhóm: chưa nhóm được theo cột nhiều giá trị `{c}` (cột người hoặc chữ không có danh sách giá trị)"
                ));
            }
            if gia_tri_lua_chon(cot).is_empty() {
                return Err(format!("Nhóm: cột `{c}` chưa có danh sách giá trị"));
            }
        }
        Ok(())
    }

    /// The triple in the JSON shape of the contract.
    pub fn json(&self) -> Value {
        let mut loc = Map::new();
        for (c, l) in &self.loc {
            loc.insert(
                c.clone(),
                match l {
                    LocCot::GiaTri(v) => json!(v),
                    LocCot::TuongDoi(t) => json!({"tuong_doi": t.ten()}),
                },
            );
        }
        json!({
            "nhom": self.nhom.iter().map(|c| json!({"cot": c})).collect::<Vec<_>>(),
            "sap_xep": self.sap_xep.as_ref().map(|(c, g)| json!({"cot": c, "giam": g})),
            "loc": loc,
        })
    }
}

fn kieu_caml(c: &Cot) -> &'static str {
    match c.kieu.as_str() {
        "number" | "integer" | "counter" => "Number",
        "date" | "datetime" => "DateTime",
        "boolean" => "Boolean",
        "person" => "User",
        "multichoice" => "MultiChoice",
        "choice" => "Choice",
        _ => "Text",
    }
}

fn gom(ds: Vec<String>, op: &str) -> String {
    let mut it = ds.into_iter();
    let dau = it.next().unwrap_or_default();
    it.fold(dau, |a, c| format!("<{op}>{a}{c}</{op}>"))
}

fn hom_nay(them: &str) -> String {
    format!("<Value Type=\"DateTime\" IncludeTimeValue=\"FALSE\"><Today{them}/></Value>")
}

/// One value of one column as a CAML condition.
fn dieu_kien(c: &Cot, v: &str) -> String {
    let fr = format!("<FieldRef Name=\"{}\"/>", esc(&c.ten));
    if v.is_empty() {
        return format!("<IsNull>{fr}</IsNull>");
    }
    if c.kieu == "person" && v == TOI_CHINH_MINH {
        let op = if c.nhieu { "Includes" } else { "Eq" };
        return format!(
            "<{op}><FieldRef Name=\"{}\" LookupId=\"TRUE\"/><Value Type=\"Integer\"><UserID/></Value></{op}>",
            esc(&c.ten)
        );
    }
    let kieu = kieu_caml(c);
    let gia_tri = if kieu == "Boolean" {
        if matches!(v, "Có" | "1" | "true") {
            "1"
        } else {
            "0"
        }
        .to_string()
    } else {
        esc(v)
    };
    let (op, kieu) = if c.nhieu && matches!(c.kieu.as_str(), "person" | "text") {
        ("Includes", kieu)
    } else {
        ("Eq", kieu)
    };
    let them = if kieu == "DateTime" {
        " IncludeTimeValue=\"FALSE\""
    } else {
        ""
    };
    format!("<{op}>{fr}<Value Type=\"{kieu}\"{them}>{gia_tri}</Value></{op}>")
}

/// What the query needs from the source besides the view: the status column (an error naming
/// the missing role when the source has none) and the statuses that mean done.
pub struct CtxXml<'a> {
    pub trang_thai: Result<&'a str, String>,
    pub xong: &'a [String],
}

/// A relative date item; "overdue" leaves out the done statuses.
fn tuong_doi(c: &Cot, t: TuongDoi, cots: &[Cot], ctx: &CtxXml) -> Result<String, String> {
    let fr = format!("<FieldRef Name=\"{}\"/>", esc(&c.ten));
    Ok(match t {
        TuongDoi::HomNay => format!("<Eq>{fr}{}</Eq>", hom_nay("")),
        TuongDoi::BayNgay => format!(
            "<And><Geq>{fr}{}</Geq><Leq>{fr}{}</Leq></And>",
            hom_nay(""),
            hom_nay(" OffsetDays=\"7\"")
        ),
        TuongDoi::QuaHan => {
            let truoc = format!("<Lt>{fr}{}</Lt>", hom_nay(""));
            let tt = ctx
                .trang_thai
                .clone()
                .map_err(|e| format!("Quá hạn: {e}"))?;
            if ctx.xong.is_empty() {
                return Ok(truoc);
            }
            let kieu = kieu_caml(tim(cots, tt, "Quá hạn")?);
            let f = format!("<FieldRef Name=\"{}\"/>", esc(tt));
            // `Neq` alone drops the empty cells, so an empty status stays in explicitly.
            let khong_xong = ctx.xong.iter().map(|x| {
                format!(
                    "<Or><IsNull>{f}</IsNull><Neq>{f}<Value Type=\"{kieu}\">{}</Value></Neq></Or>",
                    esc(x)
                )
            });
            format!("<And>{truoc}{}</And>", gom(khong_xong.collect(), "And"))
        }
    })
}

/// One column's filter as a CAML condition: its values OR-ed, or a relative date item.
fn loc_caml(c: &Cot, l: &LocCot, cots: &[Cot], ctx: &CtxXml) -> Result<String, String> {
    Ok(match l {
        LocCot::TuongDoi(t) => tuong_doi(c, *t, cots, ctx)?,
        LocCot::GiaTri(vs) => gom(vs.iter().map(|v| dieu_kien(c, v)).collect(), "Or"),
    })
}

/// The `ViewXml` SharePoint runs. `cot_hien` are the columns of the table. Rows come newest first (by creation) unless a sort is asked.
pub fn viewxml(
    ba: &BoBa,
    cot_hien: &[String],
    cots: &[Cot],
    ctx: &CtxXml,
    lo: usize,
) -> Result<String, String> {
    viewxml_them(ba, cot_hien, cots, ctx, lo, vec![])
}

/// The query of one group of a multi-value level-1 column: the view without that level, and the
/// group's value as one more `And` condition (`""` is the empty group).
pub fn viewxml_nhom(
    ba: &BoBa,
    cot_hien: &[String],
    cots: &[Cot],
    ctx: &CtxXml,
    lo: usize,
    gia_tri: &str,
) -> Result<String, String> {
    let cot = tim(cots, &ba.nhom[0], "Nhóm")?;
    let mut con = ba.clone();
    con.nhom.remove(0);
    viewxml_them(&con, cot_hien, cots, ctx, lo, vec![dieu_kien(cot, gia_tri)])
}

fn viewxml_them(
    ba: &BoBa,
    cot_hien: &[String],
    cots: &[Cot],
    ctx: &CtxXml,
    lo: usize,
    them: Vec<String>,
) -> Result<String, String> {
    let mut x = String::from("<View><ViewFields>");
    for c in cot_hien {
        x += &format!("<FieldRef Name=\"{}\"/>", esc(c));
    }
    x += "</ViewFields><Query>";
    let mut theo_cot: Vec<String> = ba
        .loc
        .iter()
        .map(|(ten, l)| loc_caml(tim(cots, ten, "Lọc")?, l, cots, ctx))
        .collect::<Result<_, String>>()?;
    if let Some((ten, ds)) = &ba.tag {
        let c = tim(cots, ten, "Tag")?;
        let dk: Vec<String> = ds
            .iter()
            .map(|l| loc_caml(c, l, cots, ctx))
            .collect::<Result<_, String>>()?;
        if !dk.is_empty() {
            theo_cot.push(gom(dk, "Or"));
        }
    }
    theo_cot.extend(them);
    if !theo_cot.is_empty() {
        x += &format!("<Where>{}</Where>", gom(theo_cot, "And"));
    }
    if !ba.nhom.is_empty() {
        x += "<GroupBy Collapse=\"FALSE\">";
        for g in &ba.nhom {
            x += &format!("<FieldRef Name=\"{}\"/>", esc(g));
        }
        x += "</GroupBy>";
    }
    // Group columns lead the order; a sort on a group column sets that group's direction.
    let giam_cua = |c: &str| ba.sap_xep.as_ref().is_some_and(|(s, g)| s == c && *g);
    let mut sap: Vec<(&str, bool)> = ba.nhom.iter().map(|g| (g.as_str(), giam_cua(g))).collect();
    if let Some((c, g)) = &ba.sap_xep
        && !ba.nhom.contains(c)
    {
        sap.push((c, *g));
    }
    if !sap.iter().any(|(c, _)| *c == "Created") {
        sap.push(("Created", true));
    }
    x += "<OrderBy>";
    for (c, giam) in sap {
        let asc = if giam { "FALSE" } else { "TRUE" };
        x += &format!("<FieldRef Name=\"{}\" Ascending=\"{asc}\"/>", esc(c));
    }
    x += "</OrderBy></Query>";
    x += "<Aggregations Value=\"On\"><FieldRef Name=\"ID\" Type=\"COUNT\"/></Aggregations>";
    Ok(x + &format!("<RowLimit Paged=\"TRUE\">{lo}</RowLimit></View>"))
}

/// A short hash of the query without its page size: the cursor carries it, so a cursor of one
/// query is not taken for another's.
pub fn dau_van_tay(xml: &str) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let bo = xml.find("<RowLimit").map_or(xml, |i| &xml[..i]);
    let mut h = DefaultHasher::new();
    bo.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// A page of rows: what came, where the next page is, and how many orders match in all.
#[derive(Debug, Clone, PartialEq)]
pub struct Trang {
    pub dong: Vec<Value>,
    /// The `NextHref` SharePoint gave.
    pub tiep: Option<String>,
    pub tong: Option<usize>,
}

fn so(s: &str) -> Option<usize> {
    let d: String = s.chars().filter(char::is_ascii_digit).collect();
    d.parse().ok()
}

/// The total SharePoint counts (the `ID` aggregate), if it sent one. With `nometadata` every row
/// carries it as `ID.COUNT`; `LastRow` is only a fallback.
fn doc_tong(v: &Value) -> Option<usize> {
    if let Some(n) = v["Row"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|r| r["ID.COUNT"].as_str())
        .and_then(so)
    {
        return Some(n);
    }
    let hang = v["LastRow"].as_array()?.first()?.as_object()?;
    hang.iter()
        .find(|(k, _)| k.ends_with(".COUNT") && !k.contains(".group"))
        .and_then(|(_, x)| x.as_str().and_then(so))
        .or_else(|| hang.get("ID").and_then(Value::as_str).and_then(so))
}

/// `NextHref` from a client is a query string and nothing else.
pub fn kiem_con_tro(href: &str) -> Result<(), String> {
    let ok = href.starts_with('?')
        && href.len() < 4096
        && !href
            .chars()
            .any(|c| c.is_whitespace() || c == '#' || c.is_control());
    if ok {
        Ok(())
    } else {
        Err("`con_tro` không hợp lệ".into())
    }
}

impl GraphClient {
    /// One page of the `ViewXml`; `href` is the `NextHref` of the page before (or `""`).
    pub async fn doc_trang_xem(&self, n: &Nguon, xml: &str, href: &str) -> Result<Trang, LoiTeams> {
        let (scope, web) = crate::don::web_cua_list(&n.list_url)?;
        let url = format!(
            "{web}/_api/web/lists(guid'{}')/RenderListDataAsStream{href}",
            n.list_id
        );
        let than = json!({"parameters": {"RenderOptions": 2, "ViewXml": xml}}).to_string();
        let yc = YeuCau {
            accept: Some(NOMETADATA),
            ..YeuCau::post(&url, &than).scope(&scope)
        };
        let v: Value =
            serde_json::from_str(&self.get_json(yc).await?).map_err(|e| loi(e.to_string()))?;
        Ok(Trang {
            dong: v["Row"].as_array().cloned().unwrap_or_default(),
            tiep: v["NextHref"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            tong: doc_tong(&v),
        })
    }
}

/// One item of the table, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Muc {
    Nhom {
        label: String,
        count: usize,
        level: u8,
    },
    /// The row at this index of the page, under these group labels (one per level).
    Don { chi_so: usize, nhom: Vec<String> },
}

fn o_chu(v: &Value) -> String {
    crate::che_do_xem::o_chu(v)
}

/// The size SharePoint puts on every row for its group at level `i` (0 is the first level):
/// `<col>.COUNT.group`, then `<col>.COUNT.group2`, …
fn dem_nhom(r: &Value, c: &str, i: usize) -> Option<usize> {
    let ky = if i == 0 {
        "COUNT.group".to_string()
    } else {
        format!("COUNT.group{}", i + 1)
    };
    r.get(format!("{c}.{ky}"))
        .or_else(|| {
            let hau = format!(".{ky}");
            r.as_object()?
                .iter()
                .find(|(k, _)| k.ends_with(&hau))
                .map(|(_, v)| v)
        })
        .and_then(Value::as_str)
        .and_then(so)
}

/// Lays the rows of a page out with group headers. SharePoint puts the group size on every row,
/// so a header starts where the group text differs from the
/// row before, at that level or a higher one. `truoc` are the labels the page before ended in: a
/// first row that only repeats them is the same group going on, not a new one.
pub fn xep_muc(rows: &[Value], nhom: &[String], truoc: &[String]) -> (Vec<Muc>, Vec<String>) {
    let mut cur: Vec<String> = truoc.to_vec();
    cur.resize(nhom.len(), String::new());
    let mut ra: Vec<Muc> = Vec::new();
    // Headers SharePoint did not size are counted by their rows.
    let mut dem_tay: Vec<Option<usize>> = vec![None; nhom.len()];
    for (chi_so, r) in rows.iter().enumerate() {
        let mut moi = false;
        for (i, c) in nhom.iter().enumerate() {
            let hien = r[format!("{c}.groupdisp")].as_str().unwrap_or("");
            let label = if hien.is_empty() {
                let t = o_chu(crate::che_do_xem::gia_tri(r, c));
                if t.is_empty() {
                    "(Trống)".to_string()
                } else {
                    t
                }
            } else {
                hien.to_string()
            };
            // The same text again is the same group, even when SharePoint sends `.groupdisp` on it.
            let co_header = label != cur[i];
            if moi || cur[i].is_empty() || co_header {
                moi = true;
                cur[i] = label.clone();
                let dem = dem_nhom(r, c, i);
                dem_tay[i] = dem.is_none().then_some(ra.len());
                ra.push(Muc::Nhom {
                    label,
                    count: dem.unwrap_or(0),
                    level: (i + 1) as u8,
                });
            }
        }
        for vt in dem_tay.iter().flatten() {
            if let Muc::Nhom { count, .. } = &mut ra[*vt] {
                *count += 1;
            }
        }
        ra.push(Muc::Don {
            chi_so,
            nhom: cur.clone(),
        });
    }
    (ra, cur)
}

/// Most values `gia_tri_cot` returns.
pub const TOI_DA_GIA_TRI_COT: usize = 200;

/// The query behind the value suggestions of the Filters panel: orders counted per value of one
/// column, collapsed so SharePoint sends one row per group.
pub fn viewxml_gia_tri_cot(cot: &str, cots: &[Cot]) -> Result<String, String> {
    let c = tim(cots, cot, "Gợi ý giá trị")?;
    if c.kieu == "multiline" {
        return Err(format!("Gợi ý giá trị: cột `{cot}` là cột nhiều dòng"));
    }
    let t = esc(cot);
    Ok(format!(
        "<View><ViewFields><FieldRef Name=\"{t}\"/></ViewFields><Query><GroupBy Collapse=\"TRUE\" GroupLimit=\"{TOI_DA_GIA_TRI_COT}\"><FieldRef Name=\"{t}\"/></GroupBy></Query><Aggregations Value=\"On\"><FieldRef Name=\"ID\" Type=\"COUNT\"/></Aggregations><RowLimit Paged=\"TRUE\">{TOI_DA_GIA_TRI_COT}</RowLimit></View>"
    ))
}

/// `(value, orders)` per group row of that query; `""` is the empty cell. Equal labels (SharePoint
/// splits groups and repeats a group's count on its rows) keep the largest count; at most `TOI_DA_GIA_TRI_COT` values.
pub fn doc_gia_tri_cot(rows: &[Value], cot: &str) -> Vec<(String, usize)> {
    let mut ra: Vec<(String, usize)> = Vec::new();
    for r in rows {
        let hien = r[format!("{cot}.groupdisp")].as_str().unwrap_or("");
        let nhan = if hien.is_empty() {
            o_chu(crate::che_do_xem::gia_tri(r, cot))
        } else {
            hien.to_string()
        };
        // A row with no group size is not a group (a footer, say).
        let Some(dem) = dem_nhom(r, cot, 0) else {
            continue;
        };
        match ra.iter_mut().find(|(n, _)| *n == nhan) {
            Some(x) => x.1 = x.1.max(dem),
            None => ra.push((nhan, dem)),
        }
    }
    ra.truncate(TOI_DA_GIA_TRI_COT);
    ra
}

/// Where a multi-value grouping goes on: the group, the `NextHref` of the page being read inside
/// it (`""` for its first), the labels of the deeper level the page ended in, and how many rows of
/// that page are already shown.
pub type ViTri = (usize, String, Vec<String>, usize);

/// Rows, items and where the next page goes on.
pub type PhanNhieu = (Vec<Value>, Vec<Muc>, Option<ViTri>);

/// One page of a level-1 grouping by a multi-value column. SharePoint cuts the groups of such a
/// column into fragments and lists each order once, so every value gets its own query: an order sits
/// in the group of each of its values. `gia_tri` are the group values (`""` last, the empty
/// group); `lay(group, href, limit)` runs that group's query. Every query asks for `lo` rows (a
/// `NextHref` is never replayed with another `RowLimit`); rows past the page stay out through the
/// position in `ViTri`. `nhom2` are the deeper levels.
pub fn xep_trang_nhieu(
    gia_tri: &[String],
    nhom2: &[String],
    lo: usize,
    bat_dau: ViTri,
    mut lay: impl FnMut(usize, &str, usize) -> Result<Trang, String>,
) -> Result<PhanNhieu, String> {
    let (mut gi, mut href, mut truoc, mut bo) = bat_dau;
    let (mut dong, mut muc, mut tiep): (Vec<Value>, Vec<Muc>, Option<ViTri>) =
        (vec![], vec![], None);
    while gi < gia_tri.len() && dong.len() < lo {
        let t = lay(gi, &href, lo)?;
        let lay_n = (lo - dong.len()).min(t.dong.len().saturating_sub(bo));
        if lay_n > 0 {
            let nhan = if gia_tri[gi].is_empty() {
                "(Trống)".to_string()
            } else {
                gia_tri[gi].clone()
            };
            if href.is_empty() && bo == 0 {
                muc.push(Muc::Nhom {
                    label: nhan.clone(),
                    count: t.tong.unwrap_or(t.dong.len()),
                    level: 1,
                });
            }
            let rows = t.dong[bo..bo + lay_n].to_vec();
            let (m, cuoi) = xep_muc(&rows, nhom2, &truoc);
            let goc = dong.len();
            muc.extend(m.into_iter().map(|x| match x {
                Muc::Nhom {
                    label,
                    count,
                    level,
                } => Muc::Nhom {
                    label,
                    count,
                    level: level + 1,
                },
                Muc::Don { chi_so, mut nhom } => {
                    nhom.insert(0, nhan.clone());
                    Muc::Don {
                        chi_so: chi_so + goc,
                        nhom,
                    }
                }
            }));
            dong.extend(rows);
            if bo + lay_n < t.dong.len() {
                tiep = Some((gi, href.clone(), cuoi, bo + lay_n));
                break;
            }
            if let Some(h) = t.tiep {
                tiep = Some((gi, h, cuoi, 0));
                break;
            }
        }
        (gi, href, truoc, bo) = (gi + 1, String::new(), vec![], 0);
    }
    // The page is full: another page exists only if a group left has an order.
    while tiep.is_none() && gi < gia_tri.len() {
        if lay(gi, "", 1)?.dong.is_empty() {
            gi += 1;
        } else {
            tiep = Some((gi, String::new(), vec![], 0));
        }
    }
    Ok((dong, muc, tiep))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cot(ten: &str, kieu: &str, nhieu: bool) -> Cot {
        Cot {
            ten: ten.into(),
            nhan: ten.into(),
            kieu: kieu.into(),
            bat_buoc: false,
            chi_doc: false,
            rich_text: false,
            lua_chon: vec![],
            mau_nguoi: None,
            nhieu,
            gia_tri: vec![],
        }
    }

    fn cots() -> Vec<Cot> {
        vec![
            cot("TT", "choice", false),
            Cot {
                gia_tri: vec!["k".into()],
                ..cot("LOAI", "multichoice", true)
            },
            cot("HAN", "date", false),
            cot("NL", "person", true),
            cot("Title", "text", false),
            cot("CY", "multiline", false),
        ]
    }

    fn ba(v: Value) -> BoBa {
        let mut b = BoBa::default();
        b.ghi_de(&v, &cots()).unwrap();
        b
    }

    fn ctx<'a>(xong: &'a [String]) -> CtxXml<'a> {
        CtxXml {
            trang_thai: Ok("TT"),
            xong,
        }
    }

    fn xml(b: &BoBa) -> String {
        let xong: Vec<String> = TRANG_THAI_XONG.iter().map(|x| x.to_string()).collect();
        viewxml(b, &["Title".into()], &cots(), &ctx(&xong), 100).unwrap()
    }

    #[test]
    fn all_has_no_where_group_and_sorts_newest_created_first() {
        let x = xml(&BoBa::default());
        assert!(!x.contains("<Where>") && !x.contains("GroupBy"));
        assert!(x.contains("<OrderBy><FieldRef Name=\"Created\" Ascending=\"FALSE\"/></OrderBy>"));
        assert!(x.contains("<RowLimit Paged=\"TRUE\">100</RowLimit>"));
    }

    #[test]
    fn groups_lead_the_order_and_a_sort_on_a_group_sets_its_direction() {
        let x = xml(&ba(
            json!({"nhom": [{"cot": "TT"}, {"cot": "HAN"}], "sap_xep": {"cot": "HAN", "giam": true}}),
        ));
        assert!(x.contains(
            "<GroupBy Collapse=\"FALSE\"><FieldRef Name=\"TT\"/><FieldRef Name=\"HAN\"/></GroupBy>"
        ));
        assert!(x.contains(
            "<OrderBy><FieldRef Name=\"TT\" Ascending=\"TRUE\"/><FieldRef Name=\"HAN\" Ascending=\"FALSE\"/><FieldRef Name=\"Created\" Ascending=\"FALSE\"/></OrderBy>"
        ));
    }

    #[test]
    fn values_of_one_column_are_or_and_columns_are_and() {
        let x = xml(&ba(json!({"loc": {"TT": ["A", "B", ""], "NL": ["@Me"]}})));
        assert!(x.contains("<Or><Or><Eq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">A</Value></Eq><Eq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">B</Value></Eq></Or><IsNull><FieldRef Name=\"TT\"/></IsNull></Or>"), "{x}");
        assert!(x.contains("<Includes><FieldRef Name=\"NL\" LookupId=\"TRUE\"/><Value Type=\"Integer\"><UserID/></Value></Includes>"));
    }

    #[test]
    fn relative_dates_use_today_and_overdue_leaves_out_done_statuses() {
        let x = xml(&ba(json!({"loc": {"HAN": {"tuong_doi": "qua_han"}}})));
        assert!(x.contains("<Lt><FieldRef Name=\"HAN\"/><Value Type=\"DateTime\" IncludeTimeValue=\"FALSE\"><Today/></Value></Lt>"));
        assert!(x.contains("<IsNull><FieldRef Name=\"TT\"/></IsNull><Neq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">Đã hoàn thành</Value></Neq>"));
        assert!(x.contains("Đã nhập giá"));
        let y = xml(&ba(json!({"loc": {"HAN": {"tuong_doi": "7_ngay"}}})));
        assert!(y.contains("<Geq>") && y.contains("<Today OffsetDays=\"7\"/>"));
        assert!(
            xml(&ba(json!({"loc": {"HAN": {"tuong_doi": "hom_nay"}}})))
                .contains("<Eq><FieldRef Name=\"HAN\"/>")
        );
    }

    #[test]
    fn a_tag_is_an_or_of_its_filters_and_is_anded_with_the_view() {
        let mut b = ba(json!({"loc": {"NL": ["@Me"]}}));
        b.tag = Some((
            "TT".into(),
            vec![
                LocCot::GiaTri(vec!["A".into(), "".into()]),
                LocCot::GiaTri(vec!["B".into()]),
            ],
        ));
        let x = xml(&b);
        assert!(
            x.contains("<Includes><FieldRef Name=\"NL\" LookupId=\"TRUE\"/>"),
            "{x}"
        );
        assert!(x.contains("<Or><Or><Eq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">A</Value></Eq><IsNull><FieldRef Name=\"TT\"/></IsNull></Or><Eq><FieldRef Name=\"TT\"/><Value Type=\"Choice\">B</Value></Eq></Or>"), "{x}");
        assert!(x.contains("<Where><And>"), "{x}");
        // The overdue tag is the overdue date item, done statuses left out.
        let mut o = BoBa {
            tag: Some(("HAN".into(), vec![LocCot::TuongDoi(TuongDoi::QuaHan)])),
            ..BoBa::default()
        };
        let y = xml(&o);
        assert!(
            y.contains("<Lt><FieldRef Name=\"HAN\"/>") && y.contains("<Neq>"),
            "{y}"
        );
        // A tag on a column the list lacks is refused.
        o.tag = Some(("ZZ".into(), vec![LocCot::GiaTri(vec!["x".into()])]));
        let xong: Vec<String> = vec![];
        assert!(viewxml(&o, &["Title".into()], &cots(), &ctx(&xong), 100).is_err());
    }

    #[test]
    fn overdue_needs_the_status_role_follows_its_kind_and_takes_the_done_list_from_the_caller() {
        let b = ba(json!({"loc": {"HAN": {"tuong_doi": "qua_han"}}}));
        let khong = CtxXml {
            trang_thai: Err("Nguồn `N` chưa gán cột cho vai trạng thái.".into()),
            xong: &[],
        };
        let e = viewxml(&b, &["Title".into()], &cots(), &khong, 100).unwrap_err();
        assert!(e.contains("Quá hạn") && e.contains("vai trạng thái"), "{e}");
        // A status of another kind, and a list of the caller's own.
        let xong = ["Xong".to_string()];
        let loai = CtxXml {
            trang_thai: Ok("LOAI"),
            xong: &xong,
        };
        let x = viewxml(&b, &["Title".into()], &cots(), &loai, 100).unwrap();
        assert!(
            x.contains("<Value Type=\"MultiChoice\">Xong</Value>") && !x.contains("Đã nhập giá")
        );
        // No done status at all: only the date counts.
        let het = CtxXml {
            trang_thai: Ok("TT"),
            xong: &[],
        };
        assert!(
            !viewxml(&b, &["Title".into()], &cots(), &het, 100)
                .unwrap()
                .contains("Neq")
        );
    }

    #[test]
    fn the_fingerprint_ignores_the_page_size_only() {
        let xml = |b: &BoBa, lo| viewxml(b, &["Title".into()], &cots(), &ctx(&[]), lo).unwrap();
        let b = BoBa::default();
        assert_eq!(dau_van_tay(&xml(&b, 100)), dau_van_tay(&xml(&b, 7)));
        let khac = ba(json!({"loc": {"TT": ["A"]}}));
        assert_ne!(dau_van_tay(&xml(&b, 100)), dau_van_tay(&xml(&khac, 100)));
    }

    #[test]
    fn bad_queries_name_the_problem() {
        let mut b = BoBa::default();
        let c = cots();
        let loi = |v: Value, b: &mut BoBa| b.ghi_de(&v, &c).unwrap_err();
        assert!(
            loi(
                json!({"nhom": [{"cot":"TT"},{"cot":"HAN"},{"cot":"NL"}]}),
                &mut b
            )
            .contains("tối đa 2")
        );
        assert!(loi(json!({"nhom": [{"cot":"XX"}]}), &mut b).contains("không có cột `XX`"));
        assert!(
            loi(json!({"loc": {"TT": {"tuong_doi": "qua_han"}}}), &mut b)
                .contains("chỉ dùng cho cột ngày")
        );
        assert!(loi(json!({"loc": {"HAN": ["31/12/2026"]}}), &mut b).contains("không phải ngày"));
        assert!(loi(json!({"loc": {"TT": ["@Me"]}}), &mut b).contains("chỉ dùng cho cột người"));
        assert!(loi(json!({"loc": {"CY": ["a"]}}), &mut b).contains("cột nhiều dòng"));
        assert!(loi(json!({"sap_xep": {"cot": "CY"}}), &mut b).contains("cột `CY`"));
        assert!(loi(json!({"sap_xep": {"cot": "NL"}}), &mut b).contains("cột `NL`"));
        let nhieu: Vec<String> = (0..50).map(|i| i.to_string()).collect();
        let e = loi(
            json!({"loc": {"TT": nhieu, "Title": nhieu, "LOAI": ["x"]}}),
            &mut b,
        );
        assert!(e.contains("tối đa 100"), "{e}");
        assert!(kiem_con_tro("?Paged=TRUE&p_ID=5").is_ok());
        assert!(kiem_con_tro("/_api/x").is_err() && kiem_con_tro("?a b").is_err());
    }

    #[test]
    fn json_round_trips_and_absent_keys_stay() {
        let v = json!({"nhom": [{"cot": "TT"}], "sap_xep": {"cot": "HAN", "giam": false}, "loc": {"TT": ["A"], "HAN": {"tuong_doi": "hom_nay"}}});
        let mut b = ba(v.clone());
        assert_eq!(b.json(), v);
        b.ghi_de(&json!({"sap_xep": null}), &cots()).unwrap();
        assert_eq!(b.sap_xep, None);
        assert_eq!(b.nhom, ["TT"]);
    }

    fn r(id: &str, tt: &str, dau: Option<(&str, &str)>) -> Value {
        let mut v = json!({"ID": id, "TT": tt});
        if let Some((n, c)) = dau {
            v["TT.groupdisp"] = json!(n);
            v["TT.COUNT.group"] = json!(c);
        }
        v
    }

    #[test]
    fn a_header_comes_where_sharepoint_sends_one_and_a_multi_value_order_sits_in_both_groups() {
        // Order 1 has two values, so SharePoint lists it under both.
        let rows = [
            r("1", "A, B", Some(("A", "2"))),
            r("2", "A", None),
            r("1", "A, B", Some(("B", "1"))),
        ];
        let (m, fin) = xep_muc(&rows, &["TT".into()], &[]);
        assert_eq!(fin, ["B"]);
        assert_eq!(
            m[0],
            Muc::Nhom {
                label: "A".into(),
                count: 2,
                level: 1
            }
        );
        assert_eq!(
            m[3],
            Muc::Nhom {
                label: "B".into(),
                count: 1,
                level: 1
            }
        );
        assert_eq!(
            m[4],
            Muc::Don {
                chi_so: 2,
                nhom: vec!["B".into()]
            }
        );
        assert_eq!(m.len(), 5);
    }

    /// SharePoint cuts a group into fragments and sends `.groupdisp` on each: same text, one header.
    #[test]
    fn fragments_of_a_group_with_the_same_text_are_one_header() {
        let rows = [
            r("1", "A", Some(("A", "9"))),
            r("2", "A", Some(("A", "9"))),
            r("3", "A", Some(("A", "9"))),
        ];
        let (m, _) = xep_muc(&rows, &["TT".into()], &[]);
        assert_eq!(m.len(), 4);
        assert_eq!(
            m[0],
            Muc::Nhom {
                label: "A".into(),
                count: 9,
                level: 1
            }
        );
    }

    #[test]
    fn a_page_without_headers_groups_by_text_and_counts_its_rows() {
        let rows = [r("1", "X", None), r("2", "X", None), r("3", "", None)];
        let (m, _) = xep_muc(&rows, &["TT".into()], &[]);
        assert_eq!(
            m[0],
            Muc::Nhom {
                label: "X".into(),
                count: 2,
                level: 1
            }
        );
        assert_eq!(
            m[3],
            Muc::Nhom {
                label: "(Trống)".into(),
                count: 1,
                level: 1
            }
        );
    }

    #[test]
    fn the_next_page_goes_on_in_the_group_the_page_before_ended_in() {
        let rows = [r("5", "A", None), r("6", "A", Some(("A", "9"))).clone()];
        let (m, _) = xep_muc(&rows[..1], &["TT".into()], &["A".into()]);
        assert_eq!(
            m,
            [Muc::Don {
                chi_so: 0,
                nhom: vec!["A".into()]
            }]
        );
        // The same group sent again on the first row is not a second header.
        let (m, _) = xep_muc(
            &[r("5", "A", Some(("A", "9")))],
            &["TT".into()],
            &["A".into()],
        );
        assert_eq!(m.len(), 1);
    }

    #[test]
    fn the_total_comes_from_the_id_aggregate() {
        let v = json!({"LastRow": [{"ID": "<b>Count&nbsp;=&nbsp;123</b>", "ID.COUNT": "123"}]});
        assert_eq!(doc_tong(&v), Some(123));
        assert_eq!(
            doc_tong(&json!({"LastRow": [{"ID": "Count = 7"}]})),
            Some(7)
        );
        assert_eq!(doc_tong(&json!({})), None);
    }

    #[test]
    fn the_total_of_a_nometadata_page_is_on_every_row() {
        let v = json!({"Row": [{"ID": "9", "ID.COUNT": "3675"}, {"ID": "8", "ID.COUNT": "3675"}], "LastRow": 100});
        assert_eq!(doc_tong(&v), Some(3675));
        assert_eq!(doc_tong(&json!({"Row": [], "LastRow": 100})), None);
    }

    fn rg(id: &str, a: &str, b: &str, na: &str, nb: &str) -> Value {
        json!({"ID": id, "TT": a, "HAN": b, "TT.COUNT.group": na, "HAN.COUNT.group2": nb})
    }

    #[test]
    fn every_row_carries_the_group_size_and_a_header_starts_where_the_label_changes() {
        let nhom = ["TT".to_string(), "HAN".to_string()];
        let rows = [
            rg("1", "A", "x", "3", "2"),
            rg("2", "A", "x", "3", "2"),
            rg("3", "A", "y", "3", "1"),
            rg("4", "B", "y", "1", "1"),
        ];
        let (m, fin) = xep_muc(&rows, &nhom, &[]);
        let nh = |l: &str, c, v| Muc::Nhom {
            label: l.into(),
            count: c,
            level: v,
        };
        assert_eq!(m.len(), 4 + 5, "{m:?}");
        assert_eq!(m[0], nh("A", 3, 1));
        assert_eq!(m[1], nh("x", 2, 2));
        assert_eq!(m[4], nh("y", 1, 2));
        // The second level restarts under a new first level even when its label repeats.
        assert_eq!(m[6], nh("B", 1, 1));
        assert_eq!(m[7], nh("y", 1, 2));
        assert_eq!(fin, ["B", "y"]);
        // The next page goes on in B/y without headers, and a new B/z starts a level-2 header.
        let (m, _) = xep_muc(&[rg("5", "B", "y", "2", "1")], &nhom, &fin);
        assert_eq!(m.len(), 1);
    }

    fn ds(ids: &[&str], tiep: Option<&str>, tong: usize) -> Trang {
        Trang {
            dong: ids.iter().map(|i| json!({"ID": i})).collect(),
            tiep: tiep.map(String::from),
            tong: Some(tong),
        }
    }

    #[test]
    fn a_multi_value_column_is_one_query_per_value_and_an_order_sits_in_each_group() {
        let gt: Vec<String> = ["A", "B", ""].map(String::from).to_vec();
        let mut goi = vec![];
        let (dong, muc, tiep) =
            xep_trang_nhieu(&gt, &[], 3, (0, String::new(), vec![], 0), |g, h, lo| {
                goi.push((g, h.to_string(), lo));
                Ok(match g {
                    0 => ds(&["1", "2"], None, 2),
                    1 => ds(&["1", "3"], None, 2),
                    _ => unreachable!(),
                })
            })
            .unwrap();
        // Order 1 is in A and in B; every query asks for the full page and the page stops after
        // the first row of B, whose second row stays out through the position.
        assert_eq!(goi, [(0, String::new(), 3), (1, String::new(), 3)]);
        assert_eq!(dong.len(), 3);
        assert_eq!(
            muc[0],
            Muc::Nhom {
                label: "A".into(),
                count: 2,
                level: 1
            }
        );
        assert_eq!(
            muc[4],
            Muc::Don {
                chi_so: 2,
                nhom: vec!["B".into()]
            }
        );
        assert_eq!(tiep, Some((1, String::new(), vec![], 1)));
        // The next page resumes inside B with no second header, then the empty group.
        let (dong, muc, tiep) =
            xep_trang_nhieu(&gt, &[], 5, (1, String::new(), vec![], 1), |g, h, _| {
                Ok(match (g, h) {
                    (1, "") => ds(&["1", "3"], None, 2),
                    (2, "") => ds(&["9"], None, 1),
                    _ => unreachable!(),
                })
            })
            .unwrap();
        assert_eq!(dong.len(), 2);
        assert_eq!(
            muc[1],
            Muc::Nhom {
                label: "(Trống)".into(),
                count: 1,
                level: 1
            }
        );
        assert_eq!(muc.len(), 3);
        assert_eq!(tiep, None);
    }

    #[test]
    fn a_full_page_has_a_next_one_only_when_a_group_left_has_an_order() {
        let gt: Vec<String> = ["A", "B", ""].map(String::from).to_vec();
        let tay = |co_b: bool| {
            xep_trang_nhieu(&gt, &[], 1, (0, String::new(), vec![], 0), |g, _, _| {
                Ok(match g {
                    0 => ds(&["1"], None, 1),
                    1 if co_b => ds(&["2"], None, 1),
                    _ => ds(&[], None, 0),
                })
            })
            .unwrap()
            .2
        };
        assert_eq!(tay(false), None);
        assert_eq!(tay(true), Some((1, String::new(), vec![], 0)));
    }

    #[test]
    fn grouping_by_a_multi_value_column_runs_a_filtered_query_and_refuses_the_other_cases() {
        let c = cots();
        let b = ba(json!({"nhom": [{"cot": "LOAI"}, {"cot": "TT"}], "loc": {"TT": ["A"]}}));
        let x = viewxml_nhom(&b, &["Title".into()], &c, &ctx(&[]), 7, "k").unwrap();
        assert!(!x.contains("<FieldRef Name=\"LOAI\" Ascending"), "{x}");
        assert!(x.contains("<GroupBy Collapse=\"FALSE\"><FieldRef Name=\"TT\"/></GroupBy>"));
        assert!(
            x.contains("<Eq><FieldRef Name=\"LOAI\"/><Value Type=\"MultiChoice\">k</Value></Eq>")
        );
        assert!(x.contains("<And>") && x.contains(">A</Value>"));
        let y = viewxml_nhom(&b, &["Title".into()], &c, &ctx(&[]), 7, "").unwrap();
        assert!(y.contains("<IsNull><FieldRef Name=\"LOAI\"/></IsNull>"));
        let mut b = BoBa::default();
        let e = b
            .ghi_de(&json!({"nhom": [{"cot": "TT"}, {"cot": "LOAI"}]}), &cots())
            .unwrap_err();
        assert!(e.contains("cấp 1"), "{e}");
        let e = b
            .ghi_de(&json!({"nhom": [{"cot": "NL"}]}), &cots())
            .unwrap_err();
        assert!(e.contains("nhiều giá trị `NL`"), "{e}");
    }

    #[test]
    fn kiem_nhom_refuses_what_a_saved_view_or_a_built_in_one_may_carry() {
        // A triple that did not go through `ghi_de` (a saved view, Tiến độ) is checked too.
        let b = |c: &str| BoBa {
            nhom: vec![c.into()],
            ..BoBa::default()
        };
        assert!(b("LOAI").kiem_nhom(&cots()).is_ok());
        assert!(
            b("NL")
                .kiem_nhom(&cots())
                .unwrap_err()
                .contains("nhiều giá trị `NL`")
        );
        let mut trong = cots();
        trong[1].gia_tri.clear();
        let e = b("LOAI").kiem_nhom(&trong).unwrap_err();
        assert!(e.contains("cột `LOAI` chưa có danh sách giá trị"), "{e}");
    }

    #[test]
    fn value_suggestions_come_from_one_collapsed_group_by_and_keep_the_largest_count_of_a_label() {
        let x = viewxml_gia_tri_cot("NL", &cots()).unwrap();
        assert!(x.contains(
            "<GroupBy Collapse=\"TRUE\" GroupLimit=\"200\"><FieldRef Name=\"NL\"/></GroupBy>"
        ));
        assert!(viewxml_gia_tri_cot("CY", &cots()).is_err());
        let rows = [
            json!({"NL": "An", "NL.COUNT.group": "3"}),
            json!({"NL": "", "NL.COUNT.group": "2"}),
            json!({"NL.groupdisp": "An", "NL.COUNT.group": "1"}),
        ];
        assert_eq!(
            doc_gia_tri_cot(&rows, "NL"),
            [("An".to_string(), 3), (String::new(), 2)]
        );
    }
}
