# Hợp đồng tab Đơn (plugin ↔ AHW)

Áp dụng từ G14 v2 (việc B1). Mọi tên trường dưới đây đã có trong code; chỗ nào **mới** thì ghi rõ. Mọi ví dụ là dữ liệu bịa.

Lệnh: `teams-plugin tab don [nguon [tai_khoan]]`. Đối số CLI giữ nguyên. **Tab trong app không có input `tai_khoan`**: tab luôn dùng tài khoản mặc định `mac_dinh_workflow`; đối số `tai_khoan` thứ hai của lệnh CLI và công cụ vẫn có (G14 điều 2).

Hai kiểu trả lời, chọn theo stdin:

- Stdin **không có** khóa `truy_van`: bảng cũ (`view: "sections"`, chế độ xem của SharePoint), như trước.
- Stdin **có** khóa `truy_van` (kể cả `{}`): bảng dạng dữ liệu, mô tả dưới đây (`view: "bang_don"`).

## Vào

```json
{
  "inputs": { "nguon": "Đơn hàng" },
  "truy_van": {
    "che_do_xem": "ALL",
    "nhom": [{ "cot": "TT" }, { "cot": "HAN" }],
    "sap_xep": { "cot": "SL", "giam": true },
    "loc": {
      "TT": ["Đang check", "Chưa triển khai", ""],
      "NL": ["@Me"],
      "HAN": { "tuong_doi": "qua_han" }
    },
    "lo": 100,
    "con_tro": "…"
  }
}
```

| Khóa | Ý nghĩa |
|---|---|
| `inputs.nguon` | Tên nguồn (như cũ). Bỏ trống thì nguồn đầu. |
| `che_do_xem` | `ALL` (mặc định), `Tiến độ`, hoặc tên chế độ xem đã lưu. Tên không còn thì dùng `ALL` và ghi vào `ghi_chu`. |
| `nhom` | Tối đa **2 cấp**, mỗi phần tử `{cot}` (tên trong của cột). Cột trùng hoặc quá 2 cấp: lỗi. |
| `sap_xep` | `{cot, giam}` hoặc `null`. Một cột. Cột cũng là cột nhóm thì chỉnh chiều của nhóm đó. |
| `loc` | Đối tượng `{<cột>: giá trị}`. Giá trị là **danh sách** (HOẶC trong một cột; giữa các cột là VÀ; tối đa 50 giá trị mỗi cột) hoặc `{"tuong_doi": …}`. |
| `lo` | Số đơn mỗi trang, 1 đến 500, mặc định 100. |
| `con_tro` | Chuỗi nhận ở trang trước (`con_tro` của trả lời). Chuỗi mờ: AHW chép lại, không sửa; nó mang dấu vân tay của truy vấn (không kể `lo`), nên cùng `con_tro` mà đổi `nhom`, `sap_xep`, `loc`, `che_do_xem` thì lỗi "`con_tro` không hợp lệ". Gửi kèm đúng `nhom`, `sap_xep`, `loc`, `che_do_xem` của trang đầu. |
| `tag` | **Mới (B6).** Danh sách tên tag (xem mục Tag): đơn thuộc **một trong** các tag (HOẶC), giao (VÀ) với chế độ xem và `loc`. `null`, `[]` và `["Tất cả"]` không lọc. Các tag phải **cùng một cột** (khác cột: lỗi "cùng một cột"; AHW thay tag cũ trước khi gửi). Tên lạ hoặc tag đã ẩn: lỗi "Không có tag". `con_tro` mang dấu vân tay của tag như của `loc`. |
| `ids` | **Mới (B5).** Danh sách `id` đơn (số hoặc chuỗi số), tối đa **500**, bỏ trùng. Plugin thêm `ID In (…)` (AND) vào truy vấn, ghép với `nhom`, `sap_xep`, `loc`, `che_do_xem`. Nhiều hơn 500 hoặc không phải số: lỗi, không gửi gì. `null`, `[]`, vắng: chạy như cũ. **Thứ tự:** nếu không có `sap_xep` và không nhóm, dòng trả về theo **đúng thứ tự `ids`** (thứ hạng của tìm kiếm), phân trang bằng `con_tro` kiểu vị trí (`lo` dòng một trang, `tong` ở trang đầu); có `sap_xep` hoặc `nhom` thì theo SharePoint như thường. |
| `tim` | **Mới (B5).** `{chuoi, nguoi?: [tên]}`. Plugin tự chạy `kho tim` rồi truy vấn `ids` như trên; xem "Tìm kiếm". Chuỗi rỗng và không có `nguoi`: coi như không tìm. Không đi cùng `ids` (lỗi). |
| `mo_tab` | **Mới (B5).** `true` ở lần mở tab: plugin chạy một vòng đồng bộ tăng dần ở nền (mặc định chỉ chạy khi kho cũ hơn 5 phút). |

Quy tắc ghi đè: `nhom`, `sap_xep`, `loc` nếu **có mặt** (kể cả `[]`, `null`, `{}`) thì thay phần tương ứng của chế độ xem; vắng thì lấy của chế độ xem. Nhờ đó AHW gửi trạng thái đang làm việc mà không phải lưu chế độ xem.

Giá trị trong `loc`:

- `"…"` thường: bằng giá trị đó. Cột ngày: `YYYY-MM-DD`. Cột số: chữ số. Cột Có/Không: `"Có"` hoặc `"Không"`.
- `""` (chuỗi rỗng): ô trống.
- `"@Me"`: người đang đăng nhập (chỉ cột người; email của tài khoản mặc định).
- `{"tuong_doi": "qua_han" | "hom_nay" | "7_ngay"}` (chỉ cột ngày): quá hạn (nhỏ hơn hôm nay **và** trạng thái không phải "Đã hoàn thành", "Đã nhập giá"; cột trạng thái lấy theo vai `trang_thai` của nguồn), đúng hôm nay, từ hôm nay đến 7 ngày tới. Danh sách trạng thái xong là cài đặt `trang_thai_xong` của plugin (ngăn cách `,` hoặc `;`; mặc định "Đã hoàn thành", "Đã nhập giá"). Nguồn chưa gán vai `trang_thai` thì chọn "Quá hạn" báo lỗi nêu vai thiếu.

Cột sai tên, giá trị sai dạng, quá giới hạn (50 giá trị mỗi cột, 100 giá trị tất cả các cột; không lọc và không sắp xếp được cột nhiều dòng; không sắp xếp được cột nhiều giá trị): lệnh thoát mã 1, thông báo tiếng Việt ở stderr nêu cột; không gửi truy vấn dữ liệu.

Lọc, nhóm, sắp xếp chạy **trên SharePoint** (CAML `ViewXml` trong `RenderListDataAsStream`), nên số đếm đúng cả khi chưa tải hết.

- Không sắp xếp thì đơn **mới nhất trước theo ngày tạo** (`Created` giảm dần).
- Cột nhiều giá trị (`nhieu: true`, kiểu `choice`/`multichoice`) làm nhóm **cấp 1**: SharePoint cắt nhóm của cột này thành nhiều đoạn và chỉ trả mỗi đơn một lần, nên plugin **không dùng `GroupBy`** mà chạy **một truy vấn cho mỗi giá trị** trong `lua_chon` (cộng một truy vấn ô trống, nhóm "(Trống)" xếp cuối). Một đơn nằm ở nhóm của **từng** giá trị của nó; số đếm mỗi nhóm là `ID.COUNT` của truy vấn đó; nhóm không có đơn không hiện. Nhóm cấp 2 (cột thường) chạy bằng `GroupBy` bình thường bên trong mỗi truy vấn. `con_tro` ghi thêm số thứ tự nhóm và vị trí trong nhóm. Cột nhiều giá trị làm nhóm cấp 2, hoặc cột người/chữ nhiều giá trị (không có danh sách giá trị) làm nhóm: lỗi tiếng Việt, không gửi truy vấn.
- `<Today/>` của CAML tính theo múi giờ của site (UTC+7 trên tenant thật); đã kiểm thật chỉ đọc, đúng.

## Ra

```json
{
  "view": "bang_don",
  "tai_khoan_id": "id tài khoản đã đọc (AHW lưu bản xem theo tài khoản)",
  "nguon": "Đơn hàng",
  "che_do_xem": "ALL",
  "ap_dung": { "nhom": [], "sap_xep": null, "loc": {} },
  "ds_che_do_xem": [ { "ten": "ALL", "co_san": true, "ba": { "nhom": [], "sap_xep": null, "loc": {} } } ],
  "cot": [ { "ten": "TT", "ten_hien": "Trạng thái", "kieu": "choice", "nhieu": false,
             "lua_chon": [ { "gia_tri": "Đang check", "mau": "#F2C94C" } ] } ],
  "cot_hien": ["LinkTitle", "TT", "HAN"],
  "columns": ["Mã đơn", "Trạng thái", "Hạn"],
  "dong": [
    { "group": { "label": "Đang check", "count": 7, "level": 1 } },
    { "id": "12", "cells": ["AB-12", { "pills": [{ "label": "Đang check", "color": "#F2C94C" }] }, "2099-01-05"],
      "color": "#F5A9D0", "nhom": ["Đang check"] }
  ],
  "nhom": [ { "cot": "TT", "cap": 1 } ],
  "has_more": true,
  "con_tro": "…",
  "tong": 183,
  "ghi_chu": []
}
```

| Khóa | Ý nghĩa |
|---|---|
| `che_do_xem` | Chế độ xem đã áp dụng (sau khi rơi về `ALL` nếu tên không còn). |
| `ap_dung` | Bộ ba `{nhom, sap_xep, loc}` đã chạy thật (chế độ xem cộng phần ghi đè). Nút Nhóm, Sắp xếp, Filters theo đây. |
| `ds_che_do_xem` | Các chế độ xem: `ALL`, `Tiến độ` (`co_san: true`), rồi các chế độ xem đã lưu (`co_san: false`). `ba` là bộ ba của nó. |
| `cot` | **Mới.** Định nghĩa **mọi cột** (không ẩn) của danh sách, đọc từ SharePoint, **chỉ có ở trang đầu** (không có `con_tro` trong stdin). Xem dưới. |
| `cot_hien` | **Mới.** Tên trong của các cột hiện trong bảng, theo thứ tự: cột của chế độ xem mặc định của SharePoint; không đọc được thì cột có vai và `Title`. `columns` là tên hiển thị của chúng, cùng thứ tự. |
| `dong` | Các dòng của **một trang**, theo thứ tự hiện. Dòng đơn: `id`, `cells` (như cũ: chữ, `{pills}`, `{people}`), `color` (như cũ, nếu có). Dòng nhóm `{group: {label, count, level}}` (như cũ) **chỉ có khi đang nhóm**. `count` là cỡ nhóm do SharePoint đếm (cả phần chưa tải), đọc từ `<cột>.COUNT.group` (cấp 1), `<cột>.COUNT.group2` (cấp 2) có trên mọi dòng. Một dòng mở nhóm mới khi nhãn ô khác dòng trước ở cấp đó hoặc cấp cao hơn (hoặc có `.groupdisp`). |
| `dong[].nhom` | **Mới**, chỉ khi đang nhóm: nhãn các nhóm của dòng, cấp 1 rồi cấp 2. **Khóa dòng = (`nhom`, `id`)**: cùng một `id` có thể xuất hiện ở hai nhóm. |
| `nhom` | **Mới**, **chỉ khi đang nhóm**: `[{cot, cap}]`. |
| `has_more` | Còn trang sau. |
| `con_tro` | Gửi lại ở lần sau để lấy trang kế; `null` khi hết. Nhóm đang dở ở cuối trang sẽ được nối tiếp ở trang sau mà **không** có dòng nhóm lặp: AHW nối dòng vào nhóm cuối. |
| `tong` | Tổng số đơn khớp theo SharePoint (số tập hợp `ID`, đọc từ `Row[0]["ID.COUNT"]` vì `nometadata` không trả `LastRow` dạng mảng), hoặc `null` khi chưa biết (còn trang sau mà SharePoint không báo). Cột nhiều giá trị thì tổng không bằng tổng số đếm các nhóm. |
| `ghi_chu` | Danh sách chữ tiếng Việt để hiện cho người dùng (chế độ xem không còn, tệp lưu hỏng…). |

### `cot[]`

| Khóa | Ý nghĩa |
|---|---|
| `ten` | Tên trong (dùng trong `nhom`, `sap_xep`, `loc`). |
| `ten_hien` | Tên hiển thị. |
| `kieu` | Một trong `FieldKind` của AHW: `text`, `multiline`, `number`, `date`, `datetime`, `choice`, `multichoice`, `person`, `link`, `files`. Kiểu SharePoint không có ở đây (tra cứu, tính toán…) thì `text`. Cột Có/Không là `choice` với hai giá trị `Có`, `Không`. |
| `nhieu` | `true` khi cột cho phép nhiều giá trị (`AllowMultipleValues`, hoặc loại `*Multi`). Cột `person` nhiều giá trị: `kieu: "person"`, `nhieu: true`. |
| `lua_chon` | Chỉ `choice` và `multichoice`: `[{gia_tri, mau}]` theo thứ tự của danh sách; `mau` là màu `#RRGGBB` theo định dạng cột của SharePoint, không có thì màu trung tính. |
| `mau_nguoi` | Chỉ `person`, nếu cột định dạng màu. |

Kiểu ô và mẫu danh sách chọn do `kieu` quyết định, **không ghi cứng theo tên cột** (G14 nguyên tắc 2, 3).

## Tìm kiếm (B5, G15)

Trả lời có thêm `tim` khi yêu cầu có `tim`:

```json
"tim": { "tong": 640, "bi_cat": true, "tam": false, "dang_lap": false, "cu": false, "ids": [812, 77] }
```

| Khóa | Ý nghĩa |
|---|---|
| `tong`, `bi_cat` | Số đơn khớp trong kho; `bi_cat` đúng khi hơn 500 (chỉ 500 đơn xếp hạng đầu được hiện): AHW báo "Có N đơn khớp, chỉ hiện 500…". Khi `tam`, `tong` lấy từ SharePoint. |
| `ids` | Các `id` đã dùng, theo thứ hạng. Trang sau gửi lại **`ids`** này (không gửi `tim`) cùng `con_tro`, để kho đổi giữa chừng không làm lệch trang. Không có khi `tam`: trang sau gửi lại `tim`. |
| `tam` | Kho chưa có hoặc đang lập: tìm tạm bằng `Contains` của SharePoint trên mã đơn (`Title`) và cột có vai `chu_y`; mọi từ phải khớp (ở mã đơn hoặc chú ý), khớp cả dấu. Nếu SharePoint từ chối `Contains` trên cột chú ý nhiều dòng thì chỉ tìm theo mã đơn (hỏi một lần, ghi vào `kho-tim-tam.json`). Tìm tạm **không tìm theo tên người**; chỉ có `nguoi` thì không trả đơn nào. |
| `dang_lap` | Kho đang lập: AHW ghi "Đang lập chỉ mục: chưa tìm được theo tên người". |
| `cu` | Kho cũ hơn 5 phút; plugin đã bắt đầu một vòng đồng bộ ở nền. |

Đồng bộ ở nền (G15 điều 4.1, 5.2): plugin chạy `kho dong-bo` thành **tiến trình con tách rời** (Windows: `CREATE_NO_WINDOW | DETACHED_PROCESS`) nên lệnh trả lời ngay. Lần mở đầu của (nguồn, tài khoản) hoặc kho còn `dang_lap`: lập kho (tối đa 600 giây một lượt; bị ngắt thì lần mở kế chạy tiếp từ lô cuối). Kho sẵn sàng: một vòng tăng dần khi `mo_tab` hoặc kho cũ hơn 5 phút, và sau khi plugin ghi lên danh sách (sửa đơn, lưu form, thêm tệp). Biến môi trường `AHW_TEAMS_KHONG_NEN` (có đặt là tắt) dành cho test.

Lệnh anh em của `tab don`, chạy như `tab che-do-xem-luu` (đổi phần cuối của lệnh tab; tài khoản mặc định của workflow; vào `{"chuoi": "…", "toi_da"|"gioi_han": n}`):

- `teams-plugin tab tim-goi-y [nguon]` → `{view: "tim_goi_y", goi_y: [{loai, gia_tri, so_don}], dang_lap}` (tối đa 6).
- `teams-plugin tab tim-nguoi [nguon]` → `{view: "tim_nguoi", nguoi: [{ten, so_don}]}` (danh sách "@").

Cả hai chỉ đọc kho trên máy (như `kho goi-y`, `kho nguoi`), không hỏi SharePoint.

## Chế độ xem

- Có sẵn **`ALL`** (không nhóm, không sắp xếp, không lọc; trang đầu là 100 đơn mới nhất) và **`Tiến độ`** = nhóm một cấp theo cột có **vai `han`** của nguồn (cột hạn hoàn thành của nguồn; không có tên cột nào ghi cứng). Nguồn chưa gán vai `han` thì chọn Tiến độ báo lỗi nêu vai thiếu.
- Chế độ xem đã lưu = tên + `{nhom, sap_xep, loc}`, lưu **trên máy** theo danh sách (`che-do-xem.json` trong thư mục dữ liệu của plugin). Tệp này **tách** khỏi `views.json` của chế độ xem cũ. Tên không trùng (bỏ dấu, không phân biệt hoa thường) với `ALL`, `Tiến độ` và chế độ xem khác; 1 đến 80 ký tự.
- Tệp lưu hỏng: tab báo trong `ghi_chu`, tệp giữ nguyên, không bị ghi đè.

### Lệnh `teams-plugin tab che-do-xem-luu [nguon]`

```json
{ "inputs": { "nguon": "Đơn hàng" }, "thao_tac": "luu", "ten": "Việc gấp",
  "truy_van": { "nhom": [], "sap_xep": null, "loc": { "TT": ["A"] } } }
```

`thao_tac`: `ds` (chỉ liệt kê), `luu` (`ten`, `truy_van`), `doi_ten` (`ten`, `ten_moi`), `xoa` (`ten`). Trả `{view: "che_do_xem_ds", nguon, ds_che_do_xem, thong_bao}`. Lỗi: thoát mã 1, stderr tiếng Việt. `ALL` và `Tiến độ` không đổi tên, không xóa. Bộ ba của `luu` được kiểm bằng đúng bộ đọc của truy vấn (cột có thật, giá trị đúng dạng) nên chế độ xem sai không được lưu. Lệnh này không ghi gì lên SharePoint.

## Tag lọc nhanh (G14 điều 10, 11)

Một bộ tag cho mỗi nguồn, dùng chung mọi chế độ xem. Mỗi tag lọc **một cột**: `{ten, cot, mau, mac_dinh, gia_tri: [..] | tuong_doi: "qua_han"}` (`gia_tri` gồm `""` cho ô trống). `Tất cả` luôn đứng đầu (`cot: ""`, không lọc, không ẩn, không sửa). `mau` là một trong 16 màu của `bang_mau`.

**Bộ mặc định** (lập từ cột, không ghi cứng trong logic):

- `Quá hạn`: có khi nguồn có cả vai `han` và vai `trang_thai`; là mục tương đối `qua_han` của cột hạn (cùng CAML với Filters; trạng thái xong lấy từ cài đặt `trang_thai_xong`).
- Nguồn đơn (mặc định): các tag của cài đặt `tag_mac_dinh` (mỗi tag `Tên` hoặc `Tên = giá trị, giá trị`, ngăn cách `;`; tên giá trị khớp lựa chọn của cột trạng thái không phân biệt hoa thường và dấu; dấu `*` là ô trống cộng mọi trạng thái chưa tag nào nhận). Bỏ trống thì dùng: Câu hỏi - Xác nhận, Đang check, Đang triển khai, Chưa triển khai / Khác (Khác = Chưa triển khai, trống và mọi trạng thái còn lại).
- Nguồn có tên trong cài đặt `nguon_tag_theo_trang_thai` (mặc định `Báo giá`): mỗi lựa chọn của cột trạng thái một tag (tối đa 8 tag đầu theo thứ tự của danh sách), phần còn lại cộng ô trống gộp vào `Khác`.

Tag tự tạo lưu trên máy, theo danh sách và theo **tài khoản** (`tag.json`, ghi nguyên tử), không chia sẻ. Tag của cột danh sách không còn thì không hiện. Tên không trùng (bỏ dấu, không phân biệt hoa thường) với tag nào, kể cả tag mặc định đang ẩn; 1 đến 40 ký tự.

### Lệnh `teams-plugin tab tag [nguon]`

Vào: `{ "inputs": {"nguon": "…"}, "thao_tac": "ds" | "dem" | "tao" | "sua" | "an" | "khoi-phuc" | "thu-tu", … }` (gạch dưới cũng được: `khoi_phuc`, `thu_tu`). Tab dùng tài khoản mặc định của workflow.

| `thao_tac` | Tham số | Việc |
|---|---|---|
| `ds` | | Liệt kê. Không gửi truy vấn dữ liệu. |
| `dem` | `che_do_xem` (mặc định `ALL`) | Thêm khóa `dem: {<tên tag>: số}`. Mỗi tag một truy vấn tổng hợp `ID.COUNT` (một dòng) trên SharePoint, **chỉ theo chế độ xem** (giữ `loc` của chế độ xem, bỏ nhóm và sắp xếp; không có ô tìm, không có Filters). `Tất cả` đếm chính chế độ xem. Tối đa 8 truy vấn chạy cùng lúc. Tag không đếm được, hoặc SharePoint trả dòng mà không báo số đếm: `null` và một dòng `ghi_chu` (không có dòng nào thì đếm là 0). |
| `tao` | `ten`, `mau`, `loc` | Tạo từ `loc` như của truy vấn (đúng một cột; giá trị Filters đang tick, hoặc mục tương đối). Filters trống hoặc nhiều cột: lỗi. |
| `sua` | `ten`, `ten_moi?`, `mau?` | Đổi tên và/hoặc màu (tag mặc định cũng được; không sửa `Tất cả`). |
| `an` | `ten` | Tag mặc định thì ẩn, tag tự tạo thì xóa. Không ẩn `Tất cả`. |
| `khoi-phuc` | | Hiện lại tag mặc định đã ẩn, trả tên và màu gốc. Tag tự tạo giữ nguyên. |
| `thu-tu` | `ten: [tên theo thứ tự mới]` | `Tất cả` luôn đứng đầu; tên lạ: lỗi. |

Ra: `{view: "tag_ds", nguon, tag: [..], an: [tên gốc các tag mặc định đang ẩn], bang_mau: [16 màu], thong_bao, ghi_chu, dem?}`. Lỗi: thoát mã 1, stderr tiếng Việt, tệp không đổi. `tag.json` hỏng: `ds` và `dem` chạy với bộ mặc định và nêu tệp trong `ghi_chu`; các lệnh đổi từ chối và không ghi đè.

## Sửa nhiều đơn (G14 điều 14, G16 điều 18 mục 8)

Lệnh `teams-plugin tab sua-nhieu [nguon]`:

```json
{ "inputs": {"nguon": "Đơn hàng"}, "ids": ["12", "15"], "o": { "TT": ["Đang check"], "HAN": null } }
```

Ra: `{view: "sua_nhieu", nguon, tai_khoan, da_sua: ["12"], loi: [{id: "15", ly_do: "…"}]}`.

- `ids`: 1 đến 500 mã đơn (số, không lặp). `o`: `{cột: giá trị | null}`, ít nhất một cột; giá trị theo kiểu cột như `luu` của cửa sổ đơn. **Chỉ cột trong `o` được ghi.** Cột nhiều lựa chọn thay **cả tập**; `null` (hoặc `[]`) xóa giá trị. Chưa có hoàn tác (SharePoint giữ lịch sử phiên bản).
- Kiểm hết trước khi ghi: cột lạ, cột không sửa được, giá trị sai ⇒ lỗi cả lệnh, chưa đọc quyền đơn nào, không ghi gì.
- Mỗi đơn kiểm quyền `effectiveBasePermissions`; thiếu quyền hoặc không đọc được quyền thì bỏ qua và nằm trong `loi` (tối đa 8 đơn kiểm cùng lúc). Cột bắt buộc không được để trống (lỗi cả lệnh). `ids` quá 500 phần tử (kể cả lặp) bị từ chối.
- Ghi bằng Graph `$batch`, mỗi lô tối đa 20 đơn, cùng một bộ trường. Không `If-Match`: chỉ trường đã chạm bị ghi đè. Lô hỏng cả lô thì mọi đơn của lô nằm trong `loi`. Đơn bị Graph giới hạn tần suất (429, 503) được thử lại một lần sau thời gian `Retry-After` (tối đa 30 giây); vẫn bị thì nằm trong `loi` kèm lý do "đơn chưa được ghi".
- Sau khi ghi, định dạng danh sách được đọc lại ở màn kế (như `luu`) và kho cục bộ G15 được đồng bộ ở nền (`kho_nen::sau_ghi`).

## Giới hạn đã biết

- Ô trống xếp **đầu** khi sắp xếp tăng dần (SharePoint làm vậy); spec G14 điều 6.3 muốn xuống cuối. Chưa xử lý, ghi ở `quyet-dinh.md`.
- Màu dòng lấy từ định dạng của chế độ xem mặc định của SharePoint; cột nào định dạng cần mà không nằm trong `cot_hien` thì không có giá trị khi tính màu.
- Sắp xếp theo cột chưa lập chỉ mục trên danh sách quá 5000 đơn có thể bị SharePoint từ chối; thông báo của Microsoft được chuyển nguyên văn.

## Nguồn và gợi ý giá trị cho Filters

- `bang_don` có thêm **`nguon_ds`**: `[{ten, ten_hien}]` các nguồn đã cấu hình (ví dụ Đơn hàng, Báo giá) để app vẽ thẻ nguồn. `ten_hien` hiện bằng `ten` (nguồn chưa có tên hiển thị riêng).
- `truy_van.gia_tri_cot: "<cột>"` (khóa mới) trả **không phải bảng** mà `{"view": "gia_tri_cot", "nguon", "cot", "gia_tri": [{"gia_tri", "so_don"}], "du": bool}`: các giá trị khác nhau của cột trên **toàn danh sách** (không áp bộ lọc), đếm bằng một truy vấn `GroupBy` thu gọn (`Collapse="TRUE"`), tối đa **200** giá trị. `gia_tri: ""` là ô trống (dùng thẳng trong `loc`). `du: false` khi còn giá trị chưa liệt kê (quá 200). Cột nhiều giá trị: SharePoint cắt nhóm, nhãn lặp lại (SharePoint cắt nhóm, lặp số đếm trên từng dòng) thì plugin giữ số đếm lớn nhất nên `so_don` chỉ là gần đúng (không vượt số thật). Cột nhiều dòng: lỗi. Các khóa khác của `truy_van` bị bỏ qua.
