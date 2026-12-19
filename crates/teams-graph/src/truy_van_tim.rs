//! Extra `Where` conditions of the Orders query for search (G15 điều 8, 4.3): `ID In (…)` from
//! the store, and the temporary `Contains` search while the store is being built.

use crate::che_do_xem::esc;

/// SharePoint takes at most 500 values in `ID In`.
pub const IDS_TOI_DA: usize = 500;

/// `ID In (…)`; `ids` must not be empty.
pub fn dk_ids(ids: &[i64]) -> String {
    let gt: String = ids
        .iter()
        .map(|i| format!("<Value Type=\"Counter\">{i}</Value>"))
        .collect();
    format!("<In><FieldRef Name=\"ID\"/><Values>{gt}</Values></In>")
}

/// Every word of `chuoi` must be in the code (`Title`) or, when `cot_chu_y` is given, in the note.
/// `None` for a blank string. SharePoint matches accents and not case (G15 N7).
pub fn dk_tam(chuoi: &str, cot_chu_y: Option<&str>) -> Option<String> {
    let tu: Vec<String> = chuoi
        .split_whitespace()
        .map(|t| {
            let theo = |cot: &str, kieu: &str| {
                format!(
                    "<Contains><FieldRef Name=\"{}\"/><Value Type=\"{kieu}\">{}</Value></Contains>",
                    esc(cot),
                    esc(t)
                )
            };
            match cot_chu_y {
                Some(c) => format!("<Or>{}{}</Or>", theo("Title", "Text"), theo(c, "Note")),
                None => theo("Title", "Text"),
            }
        })
        .collect();
    let mut it = tu.into_iter();
    let dau = it.next()?;
    Some(it.fold(dau, |a, c| format!("<And>{a}{c}</And>")))
}

/// Adds `them` (ANDed) to the `Where` of a `ViewXml` this crate built.
pub fn them_vao_xml(xml: &str, them: &[String]) -> String {
    if them.is_empty() {
        return xml.to_string();
    }
    let them = them.concat();
    match (xml.find("<Where>"), xml.find("</Where>")) {
        (Some(a), Some(b)) if a < b => {
            let trong = &xml[a + 7..b];
            format!(
                "{}<Where><And>{trong}{them}</And></Where>{}",
                &xml[..a],
                &xml[b + 8..]
            )
        }
        _ => xml.replacen("<Query>", &format!("<Query><Where>{them}</Where>"), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_conditions_join_the_where_or_make_one() {
        let co = "<View><Query><Where><Eq/></Where><OrderBy/></Query></View>";
        assert_eq!(
            them_vao_xml(co, &["<X/>".into()]),
            "<View><Query><Where><And><Eq/><X/></And></Where><OrderBy/></Query></View>"
        );
        let khong = "<View><Query><OrderBy/></Query></View>";
        assert_eq!(
            them_vao_xml(khong, &["<X/>".into()]),
            "<View><Query><Where><X/></Where><OrderBy/></Query></View>"
        );
    }

    #[test]
    fn temporary_search_needs_every_word_and_escapes() {
        let x = dk_tam("a&b c", Some("CY")).unwrap();
        assert!(x.starts_with("<And><Or>") && x.contains("a&amp;b"), "{x}");
        assert_eq!(dk_tam("  ", None), None);
        assert!(!dk_tam("a", None).unwrap().contains("Note"));
    }
}
