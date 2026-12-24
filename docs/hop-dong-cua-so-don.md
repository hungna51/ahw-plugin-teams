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
| `dang-dung` | Tài khoản đang dùng, các tài khoản còn đăng nhập, tên các nguồn (không gọi mạng) | không |
| `doi` | Đơn và chuỗi đã đổi từ lần hỏi trước | không |
| `tai` | Tải ảnh, tệp vào đúng đường dẫn AHW đưa | không (ghi máy) |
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
  "tab": [ { "ten": "ai", "nhan": "AI", "khung": "job", "sau": "chat", "ma_don": "AB-7" } ],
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
| `tab` | Tab thêm của cửa sổ (G17 điều 24), luôn đúng một mục: `ten` `"ai"`, `nhan` `"AI"`, `khung` `"job"` (kiểu khung do **AHW** vẽ và tự điền từ lần chạy workflow; plugin không chạy AI, không trả dữ liệu job), `sau` `"chat"` (đặt sau các tab "Re: <mã>"), `ma_don` = cột mã đơn (cột `Title`, đúng `don.ma`): tham số `ma_don` AHW truyền cho workflow và khóa tìm job. Không thêm lệnh con hay `[[tool]]`. |
| `cot` | Định nghĩa cột **đúng khung `cot[]` của `hop-dong-tab-don.md`** (`ten`, `ten_hien`, `kieu`, `nhieu`, `lua_chon`, `mau_nguoi`). Dùng khi cần `nhieu` (người một hay nhiều người) hay danh sách nhãn có màu theo thứ tự SharePoint. |
| `quyen.sua` | Quyền sửa đơn theo `effectiveBasePermissions` (bit `EditListItems`). `false` thì cửa sổ ở chế độ **chỉ xem** (G16 điều 18.7): khóa ô, ẩn Save, khóa thêm/xóa tệp. |
| `quyen.loi` | Chữ lỗi khi không đọc được quyền; lúc đó `sua` là `false` (an toàn: chỉ xem). |
| `thanh_vien_loi` | Chữ lỗi khi không đọc được thành viên kênh (cần quyền `ChannelMember.Read.All`); ô người khi đó không sửa được. |
| `don.etag` | Mốc của lần đọc. `luu` không cần gửi lại: plugin tự đọc lại và thử lần hai khi có người sửa xen vào. |

Không đọc được định dạng form của SharePoint thì plugin dùng mọi cột Graph liệt kê (một mục không tên). Không có ô tìm kiếm thêm, không giữ trạng thái.

## `luu`

Vào: `{"don": "7", "cot": { "TT": "Y", "NL": ["Trần Thị B"], "HAN": "2026-12-25", "DK": null }}`.

Chỉ các cột có trong `cot` được ghi (AHW chỉ gửi **ô đã đổi**; G16 điều 18.5). Khóa là `name` của ô. Giá trị theo `kind`: chữ; số (số JSON hoặc chuỗi số); `multichoice` danh sách chữ; `person` tên hiển thị **hoặc email** (lấy từ `chat-thanh-vien`), một hay danh sách; **chỉ `null` xóa ô** (chuỗi rỗng ở ô chữ ghi chuỗi rỗng, không phải xóa).

- `date` / `datetime`: `yyyy-mm-dd`, `yyyy-mm-ddThh:mm` hoặc `yyyy-mm-ddThh:mm:ss` được hiểu theo **múi giờ của máy chạy plugin**; chuỗi có `Z` hoặc độ lệch (RFC 3339) được đổi sang giờ máy. Plugin gửi SharePoint giờ UTC. Cột chỉ-ngày: lấy **ngày** (theo giờ máy), ghi nửa đêm giờ máy đổi sang UTC, nên AHW chỉ cần gửi `yyyy-mm-dd`.
- Cột không sửa trực tiếp được (tính toán, tra cứu, văn bản định dạng, kiểu khác `editable: false` ở `doc`) bị từ chối: "Cột `X` không sửa trực tiếp được"; không ghi gì.
- **Đóng khi lỗi quyền**: không đọc được quyền (lỗi mạng, 5xx) cũng từ chối, "Không đọc được quyền sửa đơn nên không ghi: …". Cùng cách này cho `tep-them` và `tep-xoa`. Giá trị sai (nhãn không có, người lạ, ngày sai) thì **không ghi gì** và lỗi nêu cột. Không có quyền sửa: lỗi "Bạn không có quyền sửa đơn này." và không ghi.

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
- `tep-them` cũng bị từ chối khi không có quyền sửa đơn hoặc không đọc được quyền (như `luu`). Một tệp lỗi giữa chừng thì lỗi nêu các tệp **đã đính trước đó** ("… (đã đính trước đó: a.txt, b.txt)"); AHW gọi `tep-ds` để làm mới.
- Tên trùng với tệp có sẵn thì plugin đổi (`bv (2).dxf`); `da_dinh[].ten` là tên **thật** trên đơn, theo thứ tự đầu vào.
- **Một yêu cầu cho mọi cỡ tới 25 MB.** SharePoint không có phiên tải lên cho đính kèm của dòng danh sách (phiên tải lên chỉ có cho thư viện tài liệu), nên tệp trên 4 MB vẫn đi một lệnh `AttachmentFiles/add`; xem quyết định 58 trong `docs/decisions.md`. Mỗi yêu cầu có giới hạn thời gian 300 giây (các lệnh khác 120 giây). Lệnh trả về khi tải xong (một tiến trình, không báo tiến độ): AHW chạy vạch tiến độ không xác định rồi thay bằng kết quả.

**`tep-xoa`**: vào `{"don": "7", "ten": "a.pdf"}`; ra `{"lenh": "tep-xoa", "da_xoa": "a.pdf"}`. Xóa thật ngay khi gọi, nên AHW chỉ gọi sau khi hết 5 giây hoàn tác (G16 điều 18.6). Tệp không có: lỗi "Đơn không có tệp `<tên>`." Cũng bị từ chối khi không có quyền sửa đơn hoặc không đọc được quyền (như `luu`).

**`tep-mo`**: vào `{"don": "7", "duong_dan": "/sites/…/a.pdf"}` (khóa lấy từ `tep-ds`); ra `{"lenh": "tep-mo", "ten": "a.pdf", "duong_dan_may": "C:/…/Downloads/a.pdf", "thong_bao": "…"}`. Tải vào thư mục tải (cài đặt `thu_muc_tai`, mặc định Downloads) nếu chưa có tệp cùng tên và cỡ, rồi AHW mở `duong_dan_may` bằng chương trình mặc định (tệp đính kèm cần đăng nhập nên không mở bằng địa chỉ web). Tệp lớn hơn **25 MB** bị từ chối ("… lớn hơn 25 MB nên không mở được"). Tên tệp chỉ lấy phần cuối (`../x.pdf` thành `x.pdf`): tệp luôn nằm trong thư mục tải; trùng tên mà khác cỡ thì thêm ` (2)`. **AHW không được mở bằng chương trình mặc định** các tệp chạy được (`.exe .bat .cmd .lnk .js .ps1 .vbs`, và tương tự như `.msi .com .scr .jar`): chỉ cho "Hiện trong thư mục".


## Trò chuyện

Chuỗi của đơn nằm ở **cột cấu hình**: cài đặt plugin `cot_chuoi` (tên trong của cột, nhiều cột ngăn cách `,` hoặc `;`; mặc định `teamsConversationMetadata`). Mỗi cột chứa danh sách chuỗi (`v1`); gộp mọi cột, bỏ trùng, lấy **tối đa 2** chuỗi theo thứ tự cột rồi thứ tự trong cột. Không ghi cứng trong AHW.

**`chat-doc`**: vào `{"don": "7"}`; ra:

```json
{
  "lenh": "chat-doc",
  "toi": { "id": "…", "ten": "Tài khoản AI" },
  "bo_cam_xuc": ["heart"],
  "chuoi": [ { "id": "c1", "kenh": "k1", "cot": "teamsConversationMetadata_x", "tin": [
    { "id": "m2", "nguoi": "Tài khoản AI", "nguoi_id": "…", "la_toi": true,
      "luc": "2026-12-15T02:00:00", "noi_dung": "đã nhận Trần Thị B", "nhac": ["Trần Thị B"],
      "anh": ["C:/…/cache/anh/7/m2_0.png"], "tep": [ { "ten": "bv.dxf", "url": "https://…" } ],
      "the": [], "goc_id": "c1",
      "cam_xuc": [ { "loai": "heart", "so": 2, "cua_toi": true, "nguoi": ["Tài khoản AI", "Trần Thị B"] } ] } ] } ]
}
```

- `chuoi` có 0, 1 hoặc 2 phần tử; đơn chưa có chuỗi thì `[]` (A8 ẩn cột trò chuyện hoặc cho gửi tin đầu: `chat-gui` sẽ tạo chuỗi). Hai phần tử thì AHW hiện hai nút chuyển, tiêu đề "Re: <mã đơn>". `id` là **mã chuỗi** (mã tin gốc) và là giá trị của `chuoi` ở `chat-gui`, `chat-cam-xuc`.
- `tin` theo thứ tự thời gian, tin gốc rồi các trả lời. `goc_id` là mã tin gốc của chuỗi (cho tin gốc là chính nó). Tin hệ thống có `la_tin_nguoi: false`.
- `luc`: giờ máy, `yyyy-mm-ddThh:mm:ss`. `noi_dung`: chữ thuần của tin; chỗ @ chỉ có tên, không có `@` (Teams lưu thẻ `<at>`), nên `nhac` liệt kê tên được @ (đã giải mã HTML, như `noi_dung`) để AHW tô màu nhấn.
- `anh`: **đường dẫn tệp trên máy** của ảnh trong tin (plugin đã tải về thư mục `cache/anh` trong thư mục dữ liệu); ảnh không tải được thì bị bỏ. `tep`: tệp đính kèm tin, `url` là địa chỉ SharePoint (chép liên kết).
- `la_toi`: tin của chính tài khoản đang dùng (so `nguoi_id` với `toi.id`): căn phải. Tin của ứng dụng không có `nguoi_id`.
- `cam_xuc`: mọi biểu cảm của tin gộp thành **một** phần tử `heart` (tin chưa có biểu cảm thì `[]`); `so` là số người, mỗi người tính một lần dù thả nhiều loại, `cua_toi` là tài khoản này đã thả, `nguoi` là tên.
- Mỗi chuỗi đọc tới 1000 trả lời. Không có avatar: AHW vẽ chữ cái đầu (chưa có lệnh ảnh đại diện).

**`chat-gui`**: vào

```json
{ "don": "7", "chuoi": "c2", "noi_dung": "Xin chào @Trần Thị B", "tag": ["Trần Thị B"], "tep": ["C:/…/bv.dxf"] }
```

- `chuoi`: mã chuỗi; bỏ trống thì chuỗi đầu (đúng chuỗi đầu của `chat-doc`); đơn chưa có chuỗi thì plugin **tạo chuỗi mới** (kèm thẻ "Về đơn…") và ghi vào **cột đầu của `cot_chuoi`** (cột chưa có trên đơn thì dùng cột hội thoại của danh sách). `chuoi` không nằm trong 2 chuỗi của đơn: lỗi "Đơn không có chuỗi `x`."
- `noi_dung`: chữ thường; xuống dòng giữ. Được bỏ trống **khi có `tep`** và đơn đã có chuỗi (gửi chỉ tệp).
- `tag`: tên hoặc email thành viên (xem `chat-thanh-vien`); tên phải khớp một thành viên duy nhất. Plugin đổi `@Tên` trong `noi_dung` thành @ thật (người được @ nhận thông báo Teams); nếu `noi_dung` chưa có `@Tên` thì thêm vào đầu.
- `tep`: tối đa **10** tệp, mỗi tệp tối đa **25 MB**, vượt thì lỗi **trước khi gửi** (`<tên> lớn hơn 25 MB nên không đính kèm được` hoặc `Mỗi tin gửi tối đa 10 tệp.`), cả tin không đi. Tệp ≤ 4 MB tải lên thư mục tệp của kênh bằng một yêu cầu, **lớn hơn 4 MB bằng phiên tải lên** (từng mảnh 3,125 MB). Tên tệp chứa ký tự SharePoint cấm được đổi thành `_`.
- Ra: `{"lenh": "chat-gui", "chuoi": "c2", "tao_chuoi_moi": false, "tai_khoan": "Main", "canh_bao": null}`. `canh_bao` có chữ khi tin đã gửi nhưng không ghi được chuỗi mới vào đơn. Plugin **không** trả lại tin vừa gửi: AHW hiện tin ngay (lạc quan) rồi gọi `chat-doc` để chốt.
- Gửi chậm khi có tệp lớn (tải trước rồi mới gửi): AHW dùng `timeout` dài (đề nghị 300 giây).

**`chat-cam-xuc`**: vào `{"don": "7", "chuoi": "c1", "tin": "m3", "loai": "heart", "bat": true}`; `chuoi` **bắt buộc**; `bat: false` bỏ biểu cảm (mặc định `true`; kiểu khác bool thì lỗi "`bat` phải là true hoặc false"). `tin` là `id` của tin (tin gốc hay trả lời, plugin tự chọn đường dẫn). Ra `{"lenh": "chat-cam-xuc", "tin": "m3", "loai": "heart", "bat": true}`. Gọi `setReaction`/`unsetReaction` của Graph. Chỉ **thả** được `heart` (đúng `bo_cam_xuc`); loại khác thì lỗi nêu danh sách. **Bỏ** thì plugin đọc lại tin rồi gỡ **mọi** biểu cảm của tài khoản này trên tin đó, kể cả loại đã thả bằng Teams; không đọc được tin thì chỉ gỡ `loai` được gửi. Xem quyết định 60 trong `docs/decisions.md`.

**`chat-thanh-vien`**: vào `{"loc": "tran", "toi_da": 5}` (cả hai không bắt buộc; `loc` bỏ dấu, không phân biệt hoa thường, khớp phần tên; `toi_da` mặc định 50, số nguyên 1 đến 200, kiểu khác thì lỗi). Ra `{"lenh": "chat-thanh-vien", "thanh_vien": [{"ten": "Trần Thị B", "email": "b@example.com", "id": "…"}]}`: **thành viên của kênh của nguồn** (G16 M4: những người trong nhóm của đơn). A8 gọi một lần khi mở khung chat rồi lọc tại chỗ khi gõ `@`; thứ tự là thứ tự của Graph. Cần quyền `ChannelMember.Read.All`; thiếu thì lỗi `Graph 403`.

## Bản lưu trên máy của AHW (`docs/specs/mo-don-nhanh.md`)

Mọi câu trả lời của `cua-so-don` có `tai_khoan_id`: AHW lưu bản đọc được theo tài khoản và chỉ cho tài khoản đó xem.

**`chat-doc`** nhận thêm `anh` (`false`: trả chữ ngay, không tải ảnh) và `thu_muc_anh` (nơi AHW để ảnh). Mỗi tin có `anh` (đường dẫn ảnh đã có trên máy) và `anh_thieu` (`[{"url", "dich"}]`, đưa nguyên vào `tai`).

**`dang-dung`**: vào `{}`; ra `{"tai_khoan": "Main", "tai_khoan_id": "…", "cac_id": ["…"], "nguon": ["Đơn hàng"]}`.

**`doi`**: vào `{"trang_thai": ["Đang check"], "can": ["7"], "delta": "<mốc lần trước>", "kenh": {"<kênh>": 1797292800000}}`; ra:

- `day_du`: không có `delta` hoặc mốc đã hết hạn, nên đã đọc cả danh sách. Khi đó `don` chỉ gồm đơn có trạng thái trong `trang_thai` hoặc mã trong `can`; các lần sau `don` gồm mọi đơn đã đổi.
- `don`: `[{"id", "ma", "trang_thai": [], "etag", "chuoi": [{"id", "kenh"}]}]`; `xoa`: mã đơn không còn trên danh sách.
- `chuoi_moi`: `[{"id", "kenh"}]` có tin mới, tin trả lời mới hoặc tin vừa sửa sau mốc của kênh. Kênh có mốc `null` chỉ được trả mốc.
- `delta`, `kenh`: mốc cho lần sau. Kênh lỗi giữ mốc cũ và có tên trong `loi_kenh`. `cho`: số giây Microsoft bảo chờ.
- Thả tim hoặc sửa một tin cũ không đẩy chuỗi lên đầu kênh, nên `doi` có thể không thấy; `chat-doc` thì luôn đúng.

**`tai`**: vào `{"toi_da": 104857600, "viec": [{"loai": "anh|don|chat", "url" hoặc "duong_dan": "…", "dich": "C:\\…\\a.pdf", "dau": "…"}]}`; ra `ket_qua` theo thứ tự của `viec`: `{"dich", "duong_dan_may", "kich_thuoc", "dau"}`, thêm `khong_doi` khi bản trên máy đã là bản này, hoặc `qua_lon`, hoặc `loi`. Tệp được ghi trọn hoặc không ghi; bản cũ còn nguyên khi lỗi. `dich` phải là đường dẫn đầy đủ, không có `..`.

**Nhớ sẵn**: `doc`, `chat-doc`, `chat-thanh-vien` và `doi` dùng lại nhóm và tên kênh (7 ngày), tên người (1 ngày), cột và thành viên kênh (10 phút), để ở `nho/<id tài khoản>` trong thư mục dữ liệu của plugin và xóa khi đăng xuất. Quyền sửa không bao giờ dùng lại; lệnh ghi không dùng phần nhớ này.

## Giới hạn và lỗi

- **Mã thoát:** mọi lỗi của lệnh đều mã **1**, thông báo ở stderr, không có gì ở stdout (mã 2 chỉ khi thiếu tên lệnh / dùng sai cú pháp). Mọi lỗi kiểm tra đối số (thiếu `don`, tệp không đọc được, vượt giới hạn, `toi_da`…) xảy ra trước khi gửi yêu cầu.
- **`nguon` sai:** "Không có nguồn `x`. Nguồn hiện có: a, b" (hoặc "…chưa khai nguồn nào…"). Tài khoản sai nhãn (đối số thứ hai): "Không có tài khoản nhãn `x`. Nhãn hiện có: …".
- **Thời gian:** mỗi yêu cầu mạng tối đa 120 giây (300 giây cho tải tệp lên); quá thì lỗi "Lỗi kết nối Graph: …" (không bao giờ kèm địa chỉ có quyền truy cập). AHW nên đặt `timeout` của lệnh cao hơn (đề nghị 330 giây cho `tep-them` và `chat-gui`).
- Phiên tải lên của tệp trò chuyện: mỗi mảnh thử tối đa 3 lần khi lỗi tạm hoặc quá tải (theo `Retry-After`, tối đa 30 giây); hỏng hẳn thì phiên bị hủy và tin không gửi.

- Mọi lệnh ghi đứng tên tài khoản mặc định của workflow; không có cách chọn tài khoản khác trong cửa sổ.
- Đơn bị người khác sửa xen vào lúc `luu`: plugin đọc lại và thử một lần nữa; vẫn hỏng thì lỗi "Đơn vừa được người khác sửa trên Teams."
- Quá tải (429/503): lỗi tiếng Việt nêu số giây chờ; AHW tự quyết thử lại.
- Không lệnh nào ghi token hay đường dẫn tải của SharePoint ra stdout/stderr.
