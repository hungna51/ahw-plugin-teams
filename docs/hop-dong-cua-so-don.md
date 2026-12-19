# Hợp đồng cửa sổ đơn (plugin ↔ AHW)

Áp dụng từ G16 (việc B7), cho A7 (form, tệp đính kèm, Save) và A8 (trò chuyện). Mọi tên trường dưới đây đã có trong code (`crates/teams-plugin/src/cua_so_don.rs`). Mọi ví dụ là dữ liệu bịa.

## Cách gọi

Một lệnh con của tab, cùng kiểu với `tab che-do-xem-luu`: **không** thêm `[[tool]]` hay `[[tab]]` nào vào `plugin.toml` (test `i_hd_10` đếm đúng 8 công cụ).

```
teams-plugin tab cua-so-don <lenh> [nguon [tai_khoan]]
```

- Stdin: **một đối tượng JSON phẳng** (khác `inputs` của tab cũ). `nguon` đặt ở stdin thắng đối số; bỏ trống cả hai thì dùng nguồn đầu.
- Tài khoản: đối số thứ hai, bỏ trống thì tài khoản mặc định `mac_dinh_workflow` (như mọi tab). Mọi lệnh ghi đứng tên tài khoản đó.
- Stdout: một đối tượng JSON, luôn có `lenh` (tên lệnh). Lỗi: mã thoát 1, thông báo tiếng Việt ở stderr, **không** có gì ở stdout.
- Mọi lệnh cần `don` (id dòng, chuỗi hoặc số) trừ `chat-thanh-vien`. Thiếu `don`, lệnh sai tên, tệp không đọc được, vượt giới hạn: lỗi **trước khi** gửi bất cứ yêu cầu nào.
- Mỗi lệnh là một tiến trình, mở một lần đọc (không giữ trạng thái). AHW gọi lại `chat-doc` để làm mới.
- Hết phiên đăng nhập: stderr `Tài khoản `<nhãn>` cần đăng nhập lại`.

| Lệnh | Việc | Ghi? |
|---|---|---|
| `doc` | Đọc đơn cho form: giá trị, kiểu cột, quyền | không |
| `luu` | Ghi các ô đã đổi | **có** |
| `tep-ds` | Liệt kê tệp đính kèm | không |
| `tep-them` | Thêm tệp đính kèm | **có** |
| `tep-xoa` | Xóa một tệp đính kèm | **có** |
| `tep-mo` | Tải một tệp đính kèm về máy để mở | không (ghi máy) |
| `chat-doc` | Đọc 1 đến 2 chuỗi trò chuyện | không |
| `chat-gui` | Gửi tin (có @, có tệp) | **có** |
| `chat-cam-xuc` | Thả hoặc bỏ biểu cảm | **có** |
| `chat-thanh-vien` | Người trong nhóm, cho danh sách @ | không |

## `doc`

Vào: `{"don": "7"}`.

```json
{
  "lenh": "doc",
  "nguon": "Đơn hàng",
  "tai_khoan": "Main",
  "don": { "id": "7", "ma": "AB-7", "etag": "e7", "url": "https://…" },
  "form": { "groups": [ { "title": "", "fields": [
    { "name": "TT", "label": "Trạng thái", "kind": "choice", "editable": true, "required": false,
      "value": "X", "choices": [ { "value": "X", "label": "X", "color": "#F2C94C" } ] },
    { "name": "NL", "label": "Người làm", "kind": "person", "editable": true, "required": false,
      "value": ["Trần Thị B"], "choices": [ { "value": "Trần Thị B", "label": "Trần Thị B" } ] }
  ] } ] },
  "cot": [ { "ten": "TT", "ten_hien": "Trạng thái", "kieu": "choice", "nhieu": false,
             "lua_chon": [ { "gia_tri": "X", "mau": "#F2C94C" } ] } ],
  "quyen": { "sua": true, "loi": null },
  "thanh_vien_loi": null
}
```

| Khóa | Ý nghĩa |
|---|---|
| `form.groups` | **Đúng mô tả form G13** (`groups[].fields[]` như `docs`/code G13 đã có: `name`, `label`, `kind`, `editable`, `required`, `value`, `choices`). Hai mục theo định dạng form của SharePoint; không có mục nhóm thì một mục không tên. Plugin **không** trả `header` (banner, thanh đỏ), `save`, hay ô `files` (tệp đính kèm có lệnh riêng bên dưới). Tiêu đề cửa sổ do AHW dựng từ `don.ma`. |
| `form.groups[].fields[].kind` | `text`, `multiline`, `number`, `date`, `datetime`, `choice`, `multichoice`, `person`, `link`. Giá trị `value`: chữ; số là số JSON; `date` là `yyyy-mm-dd`; `datetime` là `yyyy-mm-ddThh:mm`; `multichoice` và `person` là danh sách chữ (người: tên hiển thị). Ô trống: **không có** khóa `value`. |
| `…fields[].editable` | `true` chỉ khi **cả** ba đúng: tài khoản có quyền sửa đơn, cột sửa được, và (với `person`) đọc được danh sách thành viên. Không có quyền thì mọi ô `false`. |
| `…fields[].choices` | Có ở `choice`, `multichoice`, `person`. `color` (`#RRGGBB`) chỉ có khi cột định dạng màu; thiếu thì AHW lấy màu cố định theo tên (G16 điều 18.4). Giá trị đang có mà danh sách không còn thì được thêm vào cuối. Người: các thành viên kênh của nguồn. |
| `cot` | Định nghĩa cột **đúng khung `cot[]` của `hop-dong-tab-don.md`** (`ten`, `ten_hien`, `kieu`, `nhieu`, `lua_chon`, `mau_nguoi`). Dùng khi cần `nhieu` (người một hay nhiều người) hay danh sách nhãn có màu theo thứ tự SharePoint. |
| `quyen.sua` | Quyền sửa đơn theo `effectiveBasePermissions` (bit `EditListItems`). `false` thì cửa sổ ở chế độ **chỉ xem** (G16 điều 18.7): khóa ô, ẩn Save, khóa thêm/xóa tệp. |
| `quyen.loi` | Chữ lỗi khi không đọc được quyền; lúc đó `sua` là `false` (an toàn: chỉ xem). |
| `thanh_vien_loi` | Chữ lỗi khi không đọc được thành viên kênh (cần quyền `ChannelMember.Read.All`); ô người khi đó không sửa được. |
| `don.etag` | Mốc của lần đọc. `luu` không cần gửi lại: plugin tự đọc lại và thử lần hai khi có người sửa xen vào. |

Không đọc được định dạng form của SharePoint thì plugin dùng mọi cột Graph liệt kê (một mục không tên). Không có ô tìm kiếm thêm, không giữ trạng thái.

## `luu`

Vào: `{"don": "7", "cot": { "TT": "Y", "NL": ["Trần Thị B"], "HAN": "2026-12-25", "DK": null }}`.

Chỉ các cột có trong `cot` được ghi (AHW chỉ gửi **ô đã đổi**; G16 điều 18.5). Khóa là `name` của ô. Giá trị theo `kind`: chữ; số (số JSON hoặc chuỗi số); `date` `yyyy-mm-dd`; `multichoice` danh sách chữ; `person` tên hiển thị hoặc email thành viên, một hay danh sách; `null` xóa ô. Giá trị sai (nhãn không có, người lạ, ngày sai) thì **không ghi gì** và lỗi nêu cột. Không có quyền sửa: lỗi "Bạn không có quyền sửa đơn này." và không ghi.

Ra: `{"lenh": "luu", "don": "7", "da_sua": ["TT", "NL"], "tai_khoan": "Main"}`. `da_sua` là tên các cột đã ghi. Sau khi lưu, AHW coi giá trị vừa gửi là điểm xuất phát mới (không cần gọi lại `doc`).

## Tệp đính kèm của đơn

Áp dụng ngay, không qua Save (G16 điều 18.6). Là đính kèm của dòng SharePoint (`AttachmentFiles`), khác tệp trong trò chuyện.

**`tep-ds`**: vào `{"don": "7"}`; ra:

```json
{ "lenh": "tep-ds", "tep": [
  { "ten": "a.pdf", "kich_thuoc": 214016, "thoi_gian": "2026-12-01T08:00:00Z",
    "duong_dan": "/sites/…/Attachments/7/a.pdf" } ] }
```

`kich_thuoc` là byte; `thoi_gian` là giờ UTC của lần sửa tệp (AHW tự đổi thành "Hôm qua"…); `duong_dan` là khóa của tệp, dùng cho `tep-mo`. Đơn không có tệp: `tep: []`.

**`tep-them`**: vào `{"don": "7", "tep": ["C:/…/bv.dxf", "C:/…/b.pdf"]}` (đường dẫn tuyệt đối trên máy). Ra:

```json
{ "lenh": "tep-them",
  "da_dinh": [ { "ten": "bv (2).dxf", "kich_thuoc": 100 } ],
  "bo_qua": [ { "ten": "lon.bin", "ly_do": "lon.bin lớn hơn 25 MB nên không đính kèm được" } ] }
```

- Tệp quá **25 MB** hoặc rỗng (0 byte) bị bỏ qua, nằm ở `bo_qua` cùng `ly_do` đã viết sẵn đúng câu của G16; tệp còn lại vẫn đính. Đường dẫn không đọc được thì cả lệnh lỗi, chưa gửi gì.
- Tên trùng với tệp có sẵn thì plugin đổi (`bv (2).dxf`); `da_dinh[].ten` là tên **thật** trên đơn, theo thứ tự đầu vào.
- **Một yêu cầu cho mọi cỡ tới 25 MB.** SharePoint không có phiên tải lên cho đính kèm của dòng danh sách (phiên tải lên chỉ có cho thư viện tài liệu), nên tệp trên 4 MB vẫn đi một lệnh `AttachmentFiles/add`; xem quyết định 58 trong `docs/decisions.md`. Lệnh trả về khi tải xong (một tiến trình, không báo tiến độ): AHW chạy vạch tiến độ không xác định rồi thay bằng kết quả.

**`tep-xoa`**: vào `{"don": "7", "ten": "a.pdf"}`; ra `{"lenh": "tep-xoa", "da_xoa": "a.pdf"}`. Xóa thật ngay khi gọi, nên AHW chỉ gọi sau khi hết 5 giây hoàn tác (G16 điều 18.6). Tệp không có: lỗi `Graph 404`/SharePoint.

**`tep-mo`**: vào `{"don": "7", "duong_dan": "/sites/…/a.pdf"}` (khóa lấy từ `tep-ds`); ra `{"lenh": "tep-mo", "ten": "a.pdf", "duong_dan_may": "C:/…/Downloads/a.pdf", "thong_bao": "…"}`. Tải vào thư mục tải (cài đặt `thu_muc_tai`, mặc định Downloads) nếu chưa có tệp cùng tên và cỡ, rồi AHW mở `duong_dan_may` bằng chương trình mặc định (tệp đính kèm cần đăng nhập nên không mở bằng địa chỉ web).

## Trò chuyện

Chuỗi của đơn nằm ở **cột cấu hình**: cài đặt plugin `cot_chuoi` (tên trong của cột, nhiều cột ngăn cách `,` hoặc `;`; mặc định `teamsConversationMetadata`). Mỗi cột chứa danh sách chuỗi (`v1`); gộp mọi cột, bỏ trùng, lấy **tối đa 2** chuỗi theo thứ tự cột rồi thứ tự trong cột. Không ghi cứng trong AHW.

**`chat-doc`**: vào `{"don": "7"}`; ra:

```json
{
  "lenh": "chat-doc",
  "toi": { "id": "…", "ten": "Tài khoản AI" },
  "bo_cam_xuc": ["like", "heart", "laugh", "surprised", "sad", "angry"],
  "chuoi": [ { "id": "c1", "kenh": "k1", "cot": "teamsConversationMetadata_x", "tin": [
    { "id": "m2", "nguoi": "Tài khoản AI", "nguoi_id": "…", "la_toi": true,
      "luc": "2026-12-15T02:00:00", "noi_dung": "đã nhận Trần Thị B", "nhac": ["Trần Thị B"],
      "anh": ["C:/…/cache/anh/7/m2_0.png"], "tep": [ { "ten": "bv.dxf", "url": "https://…" } ],
      "the": [], "goc_id": "c1",
      "cam_xuc": [ { "loai": "like", "so": 2, "cua_toi": true, "nguoi": ["Tài khoản AI", "Trần Thị B"] } ] } ] } ]
}
```

- `chuoi` có 0, 1 hoặc 2 phần tử; đơn chưa có chuỗi thì `[]` (A8 ẩn cột trò chuyện hoặc cho gửi tin đầu: `chat-gui` sẽ tạo chuỗi). Hai phần tử thì AHW hiện hai nút chuyển, tiêu đề "Re: <mã đơn>". `id` là **mã chuỗi** (mã tin gốc) và là giá trị của `chuoi` ở `chat-gui`, `chat-cam-xuc`.
- `tin` theo thứ tự thời gian, tin gốc rồi các trả lời. `goc_id` là mã tin gốc của chuỗi (cho tin gốc là chính nó). Tin hệ thống có `la_tin_nguoi: false`.
- `luc`: giờ máy, `yyyy-mm-ddThh:mm:ss`. `noi_dung`: chữ thuần của tin; chỗ @ chỉ có tên, không có `@` (Teams lưu thẻ `<at>`), nên `nhac` liệt kê tên được @ để AHW tô màu nhấn.
- `anh`: **đường dẫn tệp trên máy** của ảnh trong tin (plugin đã tải về thư mục `cache/anh` trong thư mục dữ liệu); ảnh không tải được thì bị bỏ. `tep`: tệp đính kèm tin, `url` là địa chỉ SharePoint (chép liên kết).
- `la_toi`: tin của chính tài khoản đang dùng (so `nguoi_id` với `toi.id`): căn phải. Tin của ứng dụng không có `nguoi_id`.
- `cam_xuc`: nhóm theo loại biểu cảm; `so` là số người, `cua_toi` là tài khoản này đã thả, `nguoi` là tên. `loai` là đúng chữ Graph trả (một trong `bo_cam_xuc` hoặc emoji unicode do người khác thả trên Teams; AHW hiển thị được cả hai, nhưng **chỉ cho thả** các loại trong `bo_cam_xuc`, xem M19 dưới).
- Mỗi chuỗi đọc tới 1000 trả lời. Không có avatar: AHW vẽ chữ cái đầu (chưa có lệnh ảnh đại diện).

**`chat-gui`**: vào

```json
{ "don": "7", "chuoi": "c2", "noi_dung": "Xin chào @Trần Thị B", "tag": ["Trần Thị B"], "tep": ["C:/…/bv.dxf"] }
```

- `chuoi`: mã chuỗi; bỏ trống thì chuỗi đầu; đơn chưa có chuỗi thì plugin **tạo chuỗi mới** (kèm thẻ "Về đơn…") và ghi vào cột hội thoại.
- `noi_dung`: chữ thường; xuống dòng giữ. Được bỏ trống **khi có `tep`** và đơn đã có chuỗi (gửi chỉ tệp).
- `tag`: tên hoặc email thành viên (xem `chat-thanh-vien`); tên phải khớp một thành viên duy nhất. Plugin đổi `@Tên` trong `noi_dung` thành @ thật (người được @ nhận thông báo Teams); nếu `noi_dung` chưa có `@Tên` thì thêm vào đầu.
- `tep`: tối đa **10** tệp, mỗi tệp tối đa **25 MB**, vượt thì lỗi **trước khi gửi** (`<tên> lớn hơn 25 MB nên không đính kèm được` hoặc `Mỗi tin gửi tối đa 10 tệp.`), cả tin không đi. Tệp ≤ 4 MB tải lên thư mục tệp của kênh bằng một yêu cầu, **lớn hơn 4 MB bằng phiên tải lên** (từng mảnh 3,125 MB). Tên tệp chứa ký tự SharePoint cấm được đổi thành `_`.
- Ra: `{"lenh": "chat-gui", "chuoi": "c2", "tao_chuoi_moi": false, "tai_khoan": "Main", "canh_bao": null}`. `canh_bao` có chữ khi tin đã gửi nhưng không ghi được chuỗi mới vào đơn. Plugin **không** trả lại tin vừa gửi: AHW hiện tin ngay (lạc quan) rồi gọi `chat-doc` để chốt.
- Gửi chậm khi có tệp lớn (tải trước rồi mới gửi): AHW dùng `timeout` dài (đề nghị 300 giây).

**`chat-cam-xuc`**: vào `{"don": "7", "chuoi": "c1", "tin": "m3", "loai": "heart", "bat": true}`; `bat: false` bỏ biểu cảm (mặc định `true`). `tin` là `id` của tin (tin gốc hay trả lời, plugin tự chọn đường dẫn). Ra `{"lenh": "chat-cam-xuc", "tin": "m3", "loai": "heart", "bat": true}`. Gọi `setReaction`/`unsetReaction` của Graph. **M19 (chưa kiểm thật, xem quyết định 59 trong `docs/decisions.md`)**: chưa biết Graph nhận emoji unicode nào, nên plugin chỉ cho **thả** 6 loại của Teams (`like`, `heart`, `laugh`, `surprised`, `sad`, `angry`, đúng `bo_cam_xuc`); loại khác thì lỗi nêu danh sách. **Bỏ** biểu cảm nhận mọi `loai` (để bỏ được cái người dùng đã thả bằng Teams). Bộ chọn A8 vì vậy chỉ hiện 6 loại; khi M19 được kiểm thật và nhận nhiều hơn, đổi hằng `BO_CAM_XUC` và chỉ `bo_cam_xuc` này thay đổi, A8 không phải sửa.

**`chat-thanh-vien`**: vào `{"loc": "tran", "toi_da": 5}` (cả hai không bắt buộc; `loc` bỏ dấu, không phân biệt hoa thường, khớp phần tên; `toi_da` mặc định 50). Ra `{"lenh": "chat-thanh-vien", "thanh_vien": [{"ten": "Trần Thị B", "email": "b@example.com", "id": "…"}]}`: **thành viên của kênh của nguồn** (G16 M4: những người trong nhóm của đơn). A8 gọi một lần khi mở khung chat rồi lọc tại chỗ khi gõ `@`; thứ tự là thứ tự của Graph. Cần quyền `ChannelMember.Read.All`; thiếu thì lỗi `Graph 403`.

## Giới hạn và lỗi

- Mọi lệnh ghi đứng tên tài khoản mặc định của workflow; không có cách chọn tài khoản khác trong cửa sổ.
- Đơn bị người khác sửa xen vào lúc `luu`: plugin đọc lại và thử một lần nữa; vẫn hỏng thì lỗi "Đơn vừa được người khác sửa trên Teams."
- Quá tải (429/503): lỗi tiếng Việt nêu số giây chờ; AHW tự quyết thử lại.
- Không lệnh nào ghi token hay đường dẫn tải của SharePoint ra stdout/stderr.
