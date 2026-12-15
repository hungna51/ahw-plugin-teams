# Plan: Plugin Teams cho AHW

Trạng thái: **đã duyệt (bước 3, bổ sung ở bước 4). Bản này gộp lại ở bước 6, không đổi quyết định nào.** Spec: [plugin-teams.md](plugin-teams.md).

Nguồn: mã `ohta-teams-core` (đọc 2026-12-15), mã ahworkflow nhánh `staging` tại `9d2dba8`, tài liệu Microsoft Graph trên learn.microsoft.com (đọc 2026-12-15). Chưa chạy thử gì.

## 1. Tổng thể

```
ahw-plugin-teams (repo này)                 ahworkflow (repo khác)
┌────────────────────────────────┐          ┌────────────────────────────┐
│ crates/teams-graph   (lib)     │          │ ahw-core                   │
│   Graph, Lists, chuỗi tin, tệp │          │   tiến trình nghe của      │
│   đăng nhập PKCE, kho token    │          │   plugin, job đỗ, giới hạn │
│ crates/teams-plugin  (exe)     │◄─JSON────│   khối run_workflow        │
│   block | tool | tab | listen  │  stdin/  │   tab: ô nhập, bấm dòng,   │
│   | login                      │  stdout  │   thread, sections         │
│ plugin/plugin.toml             │          │ ahw-app: vẽ các kiểu mới   │
└────────────────────────────────┘          └────────────────────────────┘
```

Một exe `teams-plugin.exe`, chế độ chọn bằng tham số đầu. `plugin.toml` khai mọi khối, công cụ, tab, cài đặt, tiến trình nghe, đều trỏ về exe đó. `id` plugin: `teams`.

## 2. Công nghệ

| Việc | Chọn | Lý do |
|---|---|---|
| Ngôn ngữ | Rust 2024, stable | Như ahworkflow. |
| HTTP | `reqwest` 0.12 + `tokio` | Mã chép sang đã viết bằng hai thư viện này (44 hàm async). |
| Đăng nhập | Tự viết PKCE S256; nhận mã qua `TcpListener` ở `http://localhost:<cổng bất kỳ>` | Microsoft bỏ qua cổng khi so redirect `http://localhost`. |
| Kho token | `keyring` 4.2 (Windows Credential Manager) | Quyết định 7. |
| Thư viện Graph | Không dùng `graph-rs-sdk` | Không có bản mới từ 2025-04; mã chép sang gọi REST trực tiếp. |
| `unsafe` | Cấm ở cả workspace | Bỏ `dpapi.rs` (FFI thô). |

## 3. Chép mã từ `ohta-teams-core`

**Chép và sửa:** `graph_client.rs`, `parse_graph.rs`, `chat.rs`, `edit_order.rs`, `models.rs`, phần đọc delta của `thong_bao.rs`, hai hàm `loai_anh` và `guid_tu_etag` của `forward.rs`.

**Không chép:** `gui_don.rs`, `lich.rs`, `mau_lua_chon.rs`, `biet_danh.rs`, `dang_lam.rs`, `table_rules.rs`, `bo_loc.rs`, `moc_don.rs`, `dpapi.rs`, `config.rs`, crate AI và CAD, thư mục `bin\`.

**Viết mới** (mã cũ không có): lấy thành viên kênh (`/teams/{id}/channels/{id}/members`); đọc `replies` sau một mốc thời gian, có phân trang.

**Sửa cho nhiều tài khoản.** `GraphClient` đã là struct truyền theo tham chiếu. Chỗ gắn cứng một tài khoản:

| Chỗ | Hiện tại | Sửa thành |
|---|---|---|
| Refresh token | Hàm tĩnh, một tệp `token.bin` | Trait `TokenStore` truyền vào `GraphClient`, khóa theo id tài khoản |
| `tenantId`, `clientId` | Đọc `teams.json` | Tham số khi tạo client, lấy từ cài đặt plugin (TK11) |
| Bộ nhớ đệm danh sách | Thư mục chung theo `list_id` | Thư mục theo tài khoản + `list_id` |
| Thư mục tải tạm | Cố định trong `%TEMP%` | Tham số; khối dùng workspace của job |
| Đăng nhập | Mã thiết bị | PKCE, `prompt=select_account` |
| Danh sách đang chọn | Registry | `sources.json` (mục 6) |
| Tìm cột theo tên hiển thị | Quy tắc cố định trong mã | Vai cột do người dùng gán (mục 6) |

**Soát trước khi công khai (làm trước commit đầu có mã):**

- Thay tên người thật trong test bằng tên giả.
- Không chép tên công ty, tên khách, tên kênh, đường dẫn và khóa registry nội bộ.
- GUID trong URL deep-link Teams (`parse_graph.rs:482`): có vẻ là id công khai của app Lists, chưa xác minh. Xác minh hoặc chuyển thành cài đặt.
- CI quét GUID, `*.sharepoint.com`, `*.onmicrosoft.com`, email; có thì đỏ.

## 4. Đăng nhập và tài khoản

- `teams-plugin login --label <nhãn>`: mở trình duyệt, nhận mã ở cổng loopback, đổi lấy token, đọc `/me`, lưu.
- Từ tab: nút "Thêm tài khoản" có ô nhập nhãn (KH1). Lệnh của nút khởi chạy `login` thành tiến trình tách rời rồi trả về ngay với dòng "đang chờ đăng nhập trên trình duyệt"; người dùng bấm làm mới để thấy tài khoản. Không phụ thuộc thời hạn của lệnh tab.
- Scope: đúng bộ OhtaTeams đang dùng, thêm `ChannelMember.Read.All` và `offline_access`.
- Refresh token trong `keyring`, service `ahw-plugin-teams`, khóa là id người dùng Entra. Bảng nhãn → id, tên, email ở `accounts.json`.
- Mỗi lần chạy, exe đổi refresh token lấy access token và ghi refresh token mới. Microsoft không thu hồi refresh token cũ khi đã dùng, nên các tiến trình chạy cùng lúc không làm hỏng nhau.
  `shortcut:` không lưu đệm access token, mỗi lần gọi tốn thêm một yêu cầu; nâng cấp khi tab chậm thấy rõ.
- Dữ liệu của plugin (`accounts.json`, `sources.json`, trạng thái nghe) ở `%LOCALAPPDATA%\ahw-plugin-teams\`, ngoài thư mục plugin. Thư mục này đổi được bằng biến môi trường `AHW_TEAMS_DATA` để test.

## 5. Hành động: khối và công cụ

Tám hành động, mỗi hành động một `[[block]]` và một `[[tool]]` cùng mã xử lý.

- Tham số chung: `nguon`, `tai_khoan`. Khối và công cụ nhận tên vai cột, không nhận tên cột.
- Công cụ ghi bắt buộc truyền `tai_khoan`: hộp hỏi của AHW hiện tên công cụ và tham số dạng JSON, nên luôn có nhãn (WF6) mà không phải sửa AHW.
- Sửa đơn: `PATCH .../items/{id}/fields` với `If-Match`. Xung đột (412): đọc lại, thử một lần, rồi lỗi (WF8).
- Người làm và người check ghi bằng id người dùng của site SharePoint. Thành viên kênh chưa có trên site thì gọi `ensureuser` trước, như mã cũ.
- Tệp đính kèm của đơn đi qua SharePoint REST (`AttachmentFiles`), như mã cũ.
- Tài khoản cần đăng nhập lại: khối thoát bằng yêu cầu đỗ (mục 8); công cụ trả lỗi.

## 6. Nguồn và vai cột

- Tab "Thiết lập": chọn nhóm → kênh → tab Lists, đặt tên nguồn; gán vai cột (trạng thái, hạn, người làm, người check, độ khó) từ danh sách cột của danh sách đó.
- Lưu `sources.json`: tên, id nhóm, kênh, site, list, URL, bảng vai → tên cột nội bộ.
- Không giới hạn số nguồn.

## 7. Tiến trình nghe

`teams-plugin listen`: **một tiến trình cho mỗi workflow đang chạy có dùng khối của plugin**, khai ở mức plugin trong `plugin.toml`. Phục vụ ba việc.

**7a. Đơn mới (DV).**

- Với mỗi khối đầu vào bật "tự nhận đơn": mỗi 30 giây gọi `GET /sites/{site}/lists/{list}/items/delta` kèm token lần trước. Các khối cùng nguồn và cùng tài khoản dùng chung một lần gọi.
- Delta không hỗ trợ `$filter`: tải đơn đã đổi rồi tự so bộ lọc.
- Lưu trên đĩa theo từng khối: token delta, dấu vân tay của cấu hình (nguồn + bộ lọc), tập đơn đang khớp, tập đơn có job chưa kết thúc.
- Tạo job khi đơn chuyển từ không khớp sang khớp và không có job chưa kết thúc (DV3).
- Dấu vân tay cấu hình khác lần trước, hoặc chưa có trạng thái: ghi nhận các đơn đang khớp, không tạo job (DV7).
- `410 Gone`: quét lại toàn bộ, so với tập đang khớp đã lưu.
- `429` hoặc `503`: dừng mọi yêu cầu đúng theo `Retry-After`. Lỗi mạng: thử lại, giãn dần tới 5 phút (DV11).
- `User-Agent`: `NONISV|<tên công ty trong cài đặt>|ahw-plugin-teams/<phiên bản>`.

**7b. Chờ phản hồi (CP).**

- Giữ trên đĩa danh sách job đang đỗ: khóa, nguồn, đơn, chuỗi, tài khoản, mốc.
- Mỗi 60 giây, với từng job đỗ: `GET /teams/{nhóm}/channels/{kênh}/messages/{chuỗi}/replies`, lấy tin sau mốc, có phân trang. Đọc tuần tự, cách nhau ít nhất 1 giây (giới hạn 1 yêu cầu mỗi giây cho mỗi kênh).
- Có tin mà `mentions` chứa id tài khoản của khối và người gửi không phải tài khoản đó: báo chạy tiếp, đầu ra là mọi tin sau mốc và mốc mới.

**7c. Đăng nhập lại (WF3, DV12).**

- Theo dõi `accounts.json`. Tài khoản chuyển từ "cần đăng nhập lại" sang "đang đăng nhập": báo chạy tiếp mọi job đỗ theo khóa `auth:<id tài khoản>`.

## 8. Thay đổi trong ahworkflow

Mỗi mục là một PR riêng vào `staging`, theo quy trình 9 bước của repo đó, có spec và test riêng ở đó.

| Mục | Thay đổi | Chỗ chạm |
|---|---|---|
| **KH2** | Lệnh tab và nút tab nhận `AHW_SETTING_*`; che bí mật trong đầu ra tab | `plugin_tab.rs` (core) |
| **KH7** | `ahw plugin install` cài đè, giữ `settings.json` | `plugins.rs` |
| **KH1a** | `Action` có `inputs` (văn bản, nhiều dòng, chọn, ngày, tệp); giá trị gửi qua stdin | `plugin_tab.rs` (core, app) |
| **KH1b** | Dòng bảng có `id` và `row_action`; bấm dòng chạy lệnh kèm `id` | như trên |
| **KH1c** | Kiểu `thread`: người gửi, giờ, văn bản, ảnh từ tệp cục bộ, tệp kèm | như trên |
| **KH1d** | Kiểu `sections`: xếp nhiều thân trong một màn hình | như trên |
| **KH9** | `Action` có `timeout_s`, trần 600 giây | như trên |
| **KH4** | Plugin khai `[listen]`; `[[block]]` có cờ `source`. Engine giữ một tiến trình nghe cho mỗi plugin có khối trong workflow | `plugin.rs`, `engine.rs`, `registry.rs`; app: `palette.rs`, `canvas/draw.rs`, `inspector.rs` |
| **KH8** | Khối đỗ job chờ tiến trình nghe báo khóa khớp; khối thường cũng xin đỗ được bằng mã thoát riêng | `engine.rs`, `plugin.rs` |
| **KH5** | Khối nguồn có `max_in_flight`; trần theo plugin dùng chung giữa các workflow (theo mẫu `ai/limits.rs`); job đỗ không tính; ô nhập trong inspector | `engine.rs`, `config_form.rs` |
| **KH6** | Khối dựng sẵn `run_workflow`: tạo job ở một khối của workflow khác, truyền JSON và nhiều tệp, không chờ job đó xong | `registry.rs`, `engine.rs` |

**Giao thức giữa AHW và tiến trình nghe** (mỗi dòng một JSON):

| Chiều | Dòng | Nghĩa |
|---|---|---|
| AHW → plugin | `{"blocks":[{id, kind, config}]}` | Lúc khởi động và mỗi khi cấu hình khối đổi |
| plugin → AHW | `{"job":{block, key, text, files}}` | Tạo một job ở khối nguồn |
| AHW → plugin | `{"ack": key}` | Job đã tạo; plugin mới ghi nhận |
| AHW → plugin | `{"wait":{key, block, inputs}}` | Một job vừa đỗ |
| plugin → AHW | `{"resume":{key, outputs}}` | Cho job đỗ chạy tiếp |
| AHW → plugin | `{"cancel": key}` | Job đỗ bị hủy |
| AHW → plugin | `{"done": key}` | Job tạo từ khối nguồn đã kết thúc |

Ghi chú:

- **Lỗi tiến trình nghe.** Thoát với mã khác 0: các khối của plugin trong workflow đó chuyển `PausedError`, engine vẫn chạy. Không lặp lại cách của `folder_watch` (lỗi là dừng cả engine).
- **Không mất, không trùng.** Plugin chỉ ghi nhận sau `ack`. AHW bỏ qua `job` có `key` trùng với job chưa kết thúc.
- **Job đỗ** theo cách khối `approval` đang đỗ: không chiếm chỗ chạy, trạng thái lưu trên đĩa.
- **Khối thường xin đỗ:** exe thoát với mã riêng và in `{"wait": "<khóa>"}`; khi có `resume`, AHW chạy lại khối từ đầu.
- **`run_workflow` không chờ:** job gọi kết thúc ngay sau khi gọi, nên vòng sửa (CP8) không tự khóa mình ở giới hạn 1.
- **KH4 đảo quyết định cũ của AHW** ("không làm hook chạy ngầm", G5); ghi vào `docs/decisions.md` của ahworkflow.

## 9. Giao diện (tab)

| Tab | Dựng bằng |
|---|---|
| Tài khoản | Bảng + nút "Thêm" (ô nhập nhãn), "Đăng xuất", "Đổi nhãn", "Đăng xuất tất cả" |
| Thiết lập | Ô chọn nhóm, kênh, danh sách; bảng nguồn; gán vai cột |
| Đơn | Ô chọn nguồn và tài khoản, ô lọc theo vai cột, ô tìm; bảng đơn; bấm dòng mở chi tiết |
| Chi tiết đơn | `sections`: các cột, nút sửa (ô nhập), `thread` chuỗi đơn, ô soạn tin, bảng tệp |
| Kho hoàn thành | Bảng thư mục con của các thư mục khai trong cài đặt; tìm theo mã; nút mở Explorer |

Giới hạn:

- Tab do AHW vẽ theo kiểu chung: đủ chức năng nhưng không giống hệt OhtaTeams.
- 500 dòng mỗi bảng, 30 giây mỗi lệnh (trừ nút khai `timeout_s`). Plugin dùng bộ nhớ đệm trên đĩa để mở nhanh.
- Thẻ Adaptive hiện tiêu đề thẻ và văn bản thô.
- Chuỗi tin không tự cập nhật; có nút "Làm mới".

## 10. Kiểm thử

Danh sách test đầy đủ: [plugin-teams-tests.md](plugin-teams-tests.md).

- **`teams-graph`:** test đơn vị cho phân tích JSON; máy chủ HTTP giả cho đổi token, delta, `410`, `429`, `412`, `replies`.
- **`teams-plugin`:** test tích hợp chạy exe với stdin, so stdout; `TokenStore` giả chọn bằng biến môi trường; `AHW_TEAMS_DATA` trỏ thư mục tạm.
- **ahworkflow:** mỗi mục KH có test theo mẫu `crates/ahw-core/tests/` với `ahw-test-plugin`.
- **Tay, trên tenant thật:** hai tài khoản; một đơn thử đi hết vòng.
- **CI repo này** (`windows-latest`): `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, quét thông tin riêng tư.

## 11. Thứ tự làm

Xem [plugin-teams-tasks.md](plugin-teams-tasks.md). Tóm tắt: giao thức nghe ở ahworkflow làm và test trước (phần phức tạp nhất); mã Graph và đăng nhập làm song song; giao diện làm sau cùng.

## 12. Việc của PO (ngoài mã)

1. Entra, app hiện có: thêm nền tảng "Mobile and desktop applications" với redirect `http://localhost`.
2. Quản trị viên cấp phép `ChannelMember.Read.All`.
3. Chọn giấy phép cho repo công khai (hiện chưa có tệp LICENSE).

## 13. Rủi ro

| Rủi ro | Xử lý |
|---|---|
| Windows Credential Manager giới hạn 2560 byte mỗi mục; refresh token có thể dài hơn | Thử ở việc đầu tiên có đăng nhập. Quá giới hạn thì cắt thành nhiều mục; TK4 và TK8 xóa hết các mục. |
| Giao thức nghe có bảy loại dòng, hai khái niệm mới ở AHW (KH4, KH8) | Làm và test ở ahworkflow trước, bằng plugin giả. |
| Đọc `replies` mỗi 60 giây trái hướng dẫn của Microsoft | Chỉ đọc đơn đang đỗ; tôn trọng `Retry-After`; chu kỳ chỉnh được tới 600 giây. |
| Bộ lọc sai làm chạy nhiều đơn | DV2, DV7, DV8. |
| Engine chỉ chạy sau khi bấm Run | Ngoài phạm vi; ghi trong spec. |
| Mã chép sang chưa có test cho phần gọi mạng | Máy chủ giả. |
| Mã công khai lộ thông tin nội bộ | Soát tay + CI quét. |
