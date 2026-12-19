# Tests: B1 (G14 v2 phần plugin)

Mã test: `crates/teams-plugin/tests/i_td.rs` (tích hợp, máy chủ giả), `crates/teams-graph/src/truy_van.rs` và `che_do_luu.rs` (đơn vị). Chưa khóa: chờ soát.

| ID | Khi | Thì |
|---|---|---|
| I-TD-01 | Mở tab (trang đầu) | `cot` có `ten`, `ten_hien`, `kieu` (FieldKind), `nhieu`, `lua_chon` theo cột SharePoint |
| I-TD-02 | `ALL` | Không `Where`, không `GroupBy`; sắp `Created` giảm dần; 100 đơn; không dòng nhóm, không khóa `nhom`; `tong` từ SharePoint |
| I-TD-03 | Có trang sau | `has_more`, `con_tro`; gửi lại thì đọc đúng `NextHref`; trang sau không lặp `cot` |
| I-TD-04 | `con_tro` lạ | Lỗi; không gửi gì tới SharePoint |
| I-TD-05 | Nhóm một cột | `GroupBy`; dòng nhóm có số đếm của SharePoint; mỗi dòng có `nhom` |
| I-TD-06 | Nhóm cột nhiều giá trị | Một `ID` ở cả hai nhóm, khóa (nhóm, `ID`) |
| I-TD-07 | Nhóm hai cấp, ba cấp | Hai cấp đúng; ba cấp lỗi |
| I-TD-08 | Sắp xếp và lọc | CAML đúng: Or trong cột, `UserID` cho `@Me`, `Today` cho quá hạn; mảng rỗng không lọc |
| I-TD-09 | Cột lạ, giá trị sai, `lo` quá lớn, `tag`, `ids` | Lỗi nêu lý do; không gửi gì |
| I-TD-10 | `ALL` và `Tiến độ` | Hai chế độ xem có sẵn; Tiến độ nhóm theo cột vai `han` |
| I-TD-11 | Đổi cột vai `han` | Tiến độ theo vai, không theo tên; thiếu vai thì lỗi nêu vai |
| I-TD-12 | Lưu, áp dụng, đổi tên, xóa | Bộ ba giữ nguyên; khóa gửi kèm thắng; không ghi gì lên SharePoint |
| I-TD-13 | Tên rỗng, trùng, dài; cột lạ; đổi tên, xóa `ALL` | Lỗi; tệp không đổi |
| I-TD-14 | `che-do-xem.json` hỏng | `ghi_chu` nêu tệp; tệp giữ nguyên |
| I-TD-15 | Input `tai_khoan` | Bị bỏ; tab dùng `mac_dinh_workflow`; màn cũ không còn ô tài khoản |

## Test khóa đã đổi

Xem mô tả PR (từng dòng: tên test, cũ → mới, điều spec).
