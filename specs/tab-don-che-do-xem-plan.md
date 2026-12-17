# Plan: Tab Đơn xem theo chế độ xem

Trạng thái: **đã duyệt (bước 3) 2026-12-17**; ba câu ở mục 11 đã chốt (lỗ hổng GD1 thành CX18). Spec: [tab-don-che-do-xem.md](tab-don-che-do-xem.md). Issue `hungna51/ahw-plugin-teams#35`.

Nguồn: mã repo này tại `d1b6f7c` (đọc 2026-12-17): `don.rs`, `tab_don.rs`, `graph_client.rs`, `nguon.rs`, `dang_nhap.rs`. **Chưa chạy thử gì, chưa tra tài liệu Microsoft lần này.** Mọi điều về hành vi REST của SharePoint dưới đây là *giả định*, gom ở mục 9 và kiểm bằng việc T0 (thử một lần trên tenant thật) trước khi viết mã chính.

## 1. Tổng thể

Mọi chế độ xem, của SharePoint hay của ứng dụng, cùng chạy một đường: **để SharePoint tự lọc, sắp xếp và đọc dòng** qua `RenderListDataAsStream`, plugin chỉ vẽ.

```
nguồn ─► web + list_id ─┬─ GET  _api/web/lists(guid'…')/views      → danh sách chế độ xem (CX1, CX2)
                        ├─ GET  _api/web/lists(guid'…')/fields     → tên hiển thị + kiểu cột (CX3, CX7, CX9)
                        └─ POST _api/web/lists(guid'…')/RenderListDataAsStream
                                 • chế độ xem SharePoint: tham số View = id chế độ xem
                                 • chế độ xem của ứng dụng: ViewXml sinh từ định nghĩa (mục 4)
                              → các dòng đã lọc, đã sắp xếp, có phân trang
dòng ─► plugin gom nhóm (mục 5) ─► bảng AHW (một khung `table`) ─► bấm dòng → tab chi-tiet (như cũ)
```

Token: `https://{host}/AllSites.Read` như `tep_cua_don` (`web_cua_list`, `.scope(&scope)`), không đổi đăng nhập, không scope mới.

## 2. Quyết định và lý do

| # | Quyết định | Lý do | Cái giá |
|---|---|---|---|
| 1 | SharePoint lọc/sắp xếp, plugin không tự lọc | CX5 "của tôi" thành `[Me]` của chính tài khoản đã gọi, khớp Teams; số đếm nhóm khớp (rủi ro cuối spec); không viết lại bộ lọc CAML. | Mỗi lần mở tab tốn 3 request. |
| 2 | Chế độ xem của ứng dụng cũng đi qua `ViewXml` | Một đường hiển thị cho cả hai loại; không có hai bộ lọc lệch nhau. | Phải sinh CAML đúng (có test đơn vị). |
| 3 | Plugin tự gom nhóm trên các dòng đã sắp xếp | Không phụ thuộc cách SharePoint mã hóa nhóm trong phản hồi. Cột nhóm lấy từ `GroupBy` của chế độ xem. | Số đếm nhóm chỉ đếm các dòng đã đọc (mục 5). |
| 4 | Nhóm = **dòng tiêu đề trong một bảng**, không tách nhiều khung | AHW chỉ cho 12 khung mỗi màn hình; nhóm theo "Hạn" dễ vượt. | Cần dòng không bấm được (giả định G3). |
| 5 | Lưu chế độ xem của ứng dụng ở `views.json` cạnh `sources.json`, khóa theo `list_id` | CX13 (chỉ trên máy). Khóa theo id danh sách nên đổi tên nguồn không mất. Không chứa token. | Hai nguồn trỏ cùng danh sách dùng chung chế độ xem. Chấp nhận. |
| 6 | Không thêm thư viện XML | Chỉ cần sinh CAML (nối chuỗi, thoát ký tự) và đọc `GroupBy`, `OrderBy`, `ViewFields` bằng `regex` đã có. | Không đọc được `Where` lồng; xem mục 6. |
| 7 | Tô màu theo JSON của SharePoint: **chưa hỗ trợ** | Khung `table` hiện chỉ có `columns`/`rows`/`row_action`; không đổi AHW. Ghi vào ngoài phạm vi, không làm. | Khác Teams ở chỗ màu. |

## 3. Đọc từ SharePoint

**Danh sách chế độ xem (CX1, CX2).** `views?$select=Id,Title,DefaultView,Hidden,ViewType,ViewQuery,RowLimit&$expand=ViewFields`. Bỏ chế độ xem ẩn và chế độ xem không phải dạng bảng. Mặc định = `DefaultView`. Lỗi (kể cả 401/403) → thông báo kèm nguyên văn lý do (CX14) và vẽ bảng cũ của GD1; không nuốt lỗi.

**Cột (CX3, CX7, CX9).** `fields?$select=InternalName,Title,TypeAsString,Hidden,ReadOnlyField`. Dùng để: đổi tên trong để tên hiển thị, biết kiểu để vẽ ô, và cho biểu mẫu tạo chế độ xem chọn cột.

**Dòng.** Một `POST RenderListDataAsStream` mỗi trang; theo `NextHref` tới khi đủ 501 dòng (500 hiện + 1 để biết còn nữa, CX8) hoặc hết. Mỗi dòng cần `ID` (mở chi tiết) và các cột của chế độ xem.

**Vẽ ô (CX7).** Người (mảng đối tượng) → ghép `title`; lựa chọn → chữ; ngày → `YYYY-MM-DD`; kiểu khác → chuỗi SharePoint trả về. Kiểu không nhận ra: hiện chuỗi thô, không lỗi (CX17).

## 4. Mô hình và CAML (mới: `crates/teams-graph/src/che_do_xem.rs`)

```
CheDoXem { ten, cot: Vec<String /*InternalName*/>, sap_xep: Vec<(String, giam: bool)>,
           loc: Vec<DieuKien>, nhom: Vec<String> /*0..=2*/ }
DieuKien { cot, phep: Phep, gia_tri }
Phep = Bang | Khac | Chua | Trong | KhacTrong | TrongKhoang(tu, den) | CuaToi
```

`CheDoXem::viewxml()` sinh `<View><ViewFields>…</ViewFields><Query><Where>…</Where><GroupBy>…</GroupBy><OrderBy>…</OrderBy></Query><RowLimit Paged="TRUE">…</RowLimit></View>`. Điều kiện nối bằng `And` (CX10). Thoát `& < > " '` trong giá trị. Ánh xạ phép: `Eq`, `Neq`, `Contains`, `IsNull`, `IsNotNull`, `Geq`+`Leq` (ngày, `IncludeTimeValue=FALSE`), `Eq` với `<UserID/>` (của tôi, chỉ cột người).

`GroupBy` dùng để nhóm thì thứ tự sắp xếp phải bắt đầu bằng cột nhóm; hàm sinh tự đặt cột nhóm lên đầu `OrderBy`.

## 5. Nhóm và bảng AHW

Một khung `table`. Cột đầu của dòng tiêu đề nhóm chứa `▼ <giá trị> (<n>)`, nhóm cấp hai thụt bằng `— `; các ô còn lại để trống. Dòng tiêu đề **không có `id`** (không bấm được, CX8). Dòng đơn có `id` = `ID` và giữ `row_action` hiện có.

Số đếm = số dòng của nhóm trong các dòng đã đọc. Quá 500 đơn: bảng cắt ở 500, báo "còn nữa" như GD1, và số đếm nhóm cuối có thể thấp hơn Teams. **Đã chấp nhận**, ghi trong thông báo; bước 9 so khớp với chế độ xem dưới 500 đơn trước.

## 6. Chế độ xem của ứng dụng

**Lưu:** `views.json` = `{ "<list_id>": [CheDoXem…] }`. Ghi ra tệp tạm rồi đổi tên; lỗi ghi thì báo rõ, tệp cũ còn nguyên (CX14). Đọc hỏng thì báo, không xóa.

**Biểu mẫu (CX9)** dùng các ô nhập có sẵn của AHW (văn bản, nhiều dòng, chọn) vì không có ô chọn nhiều:

| Ô | Kiểu | Cách nhập |
|---|---|---|
| Tên | văn bản | bắt buộc, không trùng trong cùng danh sách (kể cả tên chế độ xem SharePoint) |
| Cột hiện | nhiều dòng | mỗi dòng một tên hiển thị của cột, theo thứ tự hiện |
| Sắp xếp | nhiều dòng | `<cột>` hoặc `<cột> giảm`; dòng đầu ưu tiên cao nhất |
| Bộ lọc | nhiều dòng | `<cột> \| <phép> \| <giá trị>`; phép: `=`, `≠`, `chứa`, `trống`, `khác trống`, `từ..đến`, `của tôi` |
| Nhóm | chọn ×2 | cột nhóm cấp 1, cấp 2 (có thể trống) |

Tên cột so không phân biệt hoa thường và dấu (`bo_dau`). Dòng sai (cột lạ, phép lạ, ngày sai) → lỗi nêu số dòng và nguyên nhân, không lưu. Ô "Bộ lọc" cột người: chỉ nhận `của tôi` hoặc `=` tên.

**Sửa, xóa (CX12):** chỉ chế độ xem có trong `views.json`; xóa hỏi xác nhận. Chế độ xem SharePoint chỉ có nút **Nhân bản**: tạo bản của ứng dụng với cột, sắp xếp, nhóm đọc từ `ViewFields`, `OrderBy`, `GroupBy` (regex). `Where` của chế độ xem SharePoint **không** đọc ngược; bản nhân bản bắt đầu với bộ lọc rỗng và báo "bộ lọc của chế độ xem gốc chưa được sao chép" (CX17).

## 7. Đổi trong mã

| Chỗ | Việc |
|---|---|
| `teams-graph/src/che_do_xem.rs` (mới) | Mô hình, `viewxml()`, đọc `views`/`fields`, gọi `RenderListDataAsStream`, vẽ ô, gom nhóm; `views.json` đọc/ghi |
| `teams-graph/src/don.rs` | Thêm `web_cua_list` đã dùng lại; không đổi hàm cũ |
| `teams-plugin/src/tab_don.rs` | Thêm ô "Chế độ xem" vào hành động "Lọc"; nhánh vẽ chế độ xem; ô lọc theo vai cột và đường cũ giữ làm **đường lùi** khi chế độ xem lỗi (CX2). Ô "Tìm mã đơn" giữ trong cả hai. |
| `teams-plugin/src/tab_che_do_xem.rs` (mới) + `main.rs` + `plugin/plugin.toml` | Tab con: biểu mẫu tạo/sửa, xóa, nhân bản |
| `tools/`, `specs/` | Test, tài liệu |

Không đổi AHW, không đổi đăng nhập, không đổi `plugin.toml` ngoài khai báo lệnh mới.

## 8. Lỗi

Mọi lỗi REST đi qua `LoiTeams::msg()` như cũ; 401/403 giữ nguyên văn lý do (TK12). Chế độ xem đã chọn bị xóa trên SharePoint giữa hai lần mở → báo, quay về mặc định. Chế độ xem của ứng dụng dùng cột đã bị xóa khỏi danh sách → báo tên cột, bỏ cột đó khỏi bảng (CX17), không lỗi cả tab.

## 9. Điều chưa biết (giả định, kiểm bằng T0)

| # | Giả định | Nếu sai |
|---|---|---|
| G1 | Token `AllSites.Read` đủ cho `GET views`, `GET fields` và `POST RenderListDataAsStream` (POST nhưng chỉ đọc) | Đọc bằng `GET items` + tự lọc ở phía plugin (đổi quyết định 1; lớn hơn nhiều) hoặc xin thêm scope |
| G2 | `RenderListDataAsStream` nhận `View` hoặc `ViewXml` kèm `RenderOptions` đủ để trả giá trị người/ngày/lựa chọn dạng đọc được và `NextHref` | Đổi cách vẽ ô (mục 3) |
| G3 | AHW không cho bấm dòng bảng thiếu `id` | Dòng tiêu đề trả về "không phải đơn" ở lệnh `chi-tiet`, xấu hơn CX8; hỏi lại |
| G4 | `ViewType` phân biệt được dạng bảng với lịch/Kanban/thư viện ảnh | Lọc thêm theo `ViewType2` hoặc hiện mọi chế độ xem và báo CX17 |
| G5 | Nhóm theo cột người/lựa chọn: giá trị nhóm lấy được từ ô đã vẽ | Nhóm bằng giá trị thô |

**T0 (spike, không vào repo):** với một danh sách thật của người dùng, gọi tay ba request trên, ghi kiểu phản hồi vào test giả (đã xóa tên, GUID, host thật). Kết quả T0 quyết định G1–G5 trước khi viết mã chính.

### Kết quả T0

**Đã chạy ngày 2026-12-17 trên một danh sách đơn thật**, bằng tài khoản đã đăng nhập vào plugin, chỉ đọc SharePoint (tạo thử bốn chế độ xem trong ứng dụng ở máy rồi xóa). Số liệu dưới đây không có tên, id, host. Chưa so với Teams (M-CX-02, người dùng làm).

| # | Kết quả | Hệ quả |
|---|---|---|
| G1 | **Đúng.** Token `AllSites.Read` đủ cho `GET views`, `GET fields` và `POST RenderListDataAsStream` (cả `?View=<id>` lẫn `ViewXml`). Không lỗi quyền. | Giữ nguyên quyết định 1. |
| G2 | **Gần đúng.** Phản hồi có `Row`, `NextHref`, `FirstRow`, `LastRow`; `NextHref` có dạng `?Paged=TRUE&...&View=<id>`, mỗi trang 30 dòng. Ô người là mảng đối tượng (`title`, `email`, `id`...); lựa chọn (cả nhiều lựa chọn) là mảng chuỗi; **ngày là chuỗi `DD/MM/YYYY` theo vùng, không phải ISO**; cột nhóm kèm các khóa `<cột>.COUNT.group` (cỡ nhóm), `<cột>.groupdisp` (chữ hiện), `<cột>.newgroup`. Tên cột nội bộ có dạng mã hóa (`H_x1ea1_nho...`). | Ngày hiện đúng như Teams (giữ chuỗi của máy chủ). Số đếm nhóm lấy từ `COUNT.group` nên không lệ thuộc việc cắt 500 dòng. |
| — | **Lỗi mã tìm thấy:** cột tiêu đề `LinkTitle` nằm ở khóa `Title` trong dòng, nên cột đầu (mã đơn) hiện trống ở mọi chế độ xem có `LinkTitle`. | Đã sửa (`gia_tri`) và thêm test đơn vị. |
| G4 | **Sai ở bản trước.** Cả 7 chế độ xem bảng thật đều có `ViewType` = `HTML` và `ViewType2` = `LISTFIXED` hoặc `COMPACTLIST` (chế độ xem ẩn dạng form: `FORMS`). Bản vá "chỉ giữ `ViewType2` rỗng" sẽ loại **mọi** chế độ xem. | Đã sửa: giữ `ViewType2` rỗng hoặc chứa `LIST`. Chưa gặp chế độ xem lịch, Kanban hay ảnh để kiểm. |
| G2' | Chế độ xem nhóm thật dùng `Collapse="FALSE"` và `GroupLimit="30"` (nhóm cũng phân trang theo 30 nhóm). Dòng vẫn phẳng, đủ dòng của nhóm. Chưa gặp `Collapse="TRUE"`. | Giữ gom nhóm ở plugin; chưa kiểm `Collapse="TRUE"`. |
| G5 | Nhóm theo cột ngày, cột người đều chạy; nhóm rỗng hiện `(Trống)` với số đếm đúng (31 đơn khớp 31). | |
| — | "Của tôi" trên cột người (`Eq` + `LookupId`) **chạy và trả 16 đơn**; chưa xác nhận đúng người và chưa biết cột này nhiều người hay một người. | M-CX-03 cần người dùng xem. Chưa cần `Includes`. |
| — | 7 chế độ xem SharePoint đều mở được; số cột khớp `ViewFields`; 4 chế độ xem tự tạo (khoảng ngày + sắp xếp giảm + nhóm; "của tôi"; "chứa"; "trống" + nhóm) đều chạy. | |

Còn chưa biết: số đếm và thứ tự nhóm có khớp Teams không; chế độ xem lịch/Kanban/ảnh; `Collapse="TRUE"`. Hai điều đầu thuộc M-CX-02.

## 10. Chia PR (mỗi PR dưới 1500 dòng, vào `main`)

| PR | Nội dung | Gồm test |
|---|---|---|
| A | Spec, plan, checklist, tasks, bộ test khóa (bước 1–7) | |
| B | `che_do_xem.rs`: mô hình, CAML, đọc, gom nhóm | đơn vị CAML; server giả cho `views`/`fields`/`Render…` |
| C | `tab_don.rs`: chọn chế độ xem, bảng nhóm, đường lùi | tích hợp với server giả |
| D | Tab con tạo/sửa/xóa/nhân bản, `views.json` | tích hợp, tệp tạm |

Test chạy với server giả theo kiểu `tests/i_gd.rs` (`route(...)`); không gọi tenant thật. Bộ test chép vào `specs/tab-don-che-do-xem-tests.md` ở bước 7.

## 11. Cần Tech lead chốt

1. **Lỗ hổng trong spec, đề xuất bổ sung:** GD1 có bộ lọc theo vai cột. Đề xuất: khi đã chọn chế độ xem, ẩn các ô lọc theo vai cột (chế độ xem thay chúng), giữ "Tìm mã đơn"; bộ lọc vai cột chỉ còn ở đường lùi. Cần PO duyệt thêm một dòng vào spec (quay lại bước 2 theo quy trình).
2. Đồng ý quyết định 1 (SharePoint lọc) và 4 (nhóm là dòng tiêu đề)?
3. Chấp nhận số đếm nhóm có thể thấp hơn Teams khi quá 500 đơn?
