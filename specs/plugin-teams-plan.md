# Plan: Plugin Teams cho AHW

Trạng thái: **đã duyệt ở bước 3; mục 15 thêm ở bước 4, chờ duyệt**. Spec: [plugin-teams.md](plugin-teams.md).

Nguồn sự thật của plan này: mã `ohta-teams-core` (đọc 2026-12-15), mã ahworkflow nhánh `staging` tại `9d2dba8`, tài liệu Microsoft Graph trên learn.microsoft.com (đọc 2026-12-15). Chưa chạy thử gì.

## 1. Tổng thể

```
ahw-plugin-teams (repo này)                 ahworkflow (repo khác)
┌────────────────────────────────┐          ┌───────────────────────────┐
│ crates/teams-graph   (lib)     │          │ ahw-core                  │
│   Graph, Lists, chuỗi tin, tệp │          │   khối nguồn có lệnh nghe │
│   đăng nhập PKCE, kho token    │          │   giới hạn job đang chạy  │
│ crates/teams-plugin  (exe)     │◄─JSON────│   khối run_workflow       │
│   block | tool | tab | listen  │  stdin/  │   tab: thread, sections,  │
│   | login                      │  stdout  │   ô nhập, bấm dòng        │
│ plugin/plugin.toml             │          │ ahw-app: vẽ các kiểu mới  │
└────────────────────────────────┘          └───────────────────────────┘
```

Một exe `teams-plugin.exe`, chế độ chọn bằng tham số đầu. `plugin.toml` khai mọi khối, công cụ, tab, cài đặt trỏ về exe đó.

## 2. Công nghệ

| Việc | Chọn | Lý do |
|---|---|---|
| Ngôn ngữ | Rust 2024, stable | Như ahworkflow. |
| HTTP | `reqwest` 0.12 + `tokio` | Mã chép sang đã viết bằng hai thư viện này (44 hàm async). Đổi sang `ureq` là viết lại. |
| Đăng nhập | Tự viết PKCE S256 trên `reqwest`; nhận mã qua `TcpListener` ở `http://localhost:<cổng bất kỳ>` | Microsoft bỏ qua cổng khi so redirect `http://localhost`. Không cần thư viện OAuth cho một luồng. |
| Kho token | `keyring` 4.2 (Windows Credential Manager) | Quyết định 7. Cùng thư viện với ahw-core. |
| Thư viện Graph | Không dùng `graph-rs-sdk` | Không có bản mới từ 2025-04; mã chép sang đã gọi REST trực tiếp. |
| JSON, thời gian | `serde`, `serde_json`, `chrono` | Đã dùng trong mã chép sang. |
| `unsafe` | Cấm ở cả workspace | Bỏ `dpapi.rs` (FFI thô) vì token chuyển sang `keyring`. |

## 3. Chép mã từ `ohta-teams-core`

**Chép và sửa:** `graph_client.rs`, `parse_graph.rs`, `chat.rs`, `edit_order.rs`, `models.rs`, phần đọc delta của `thong_bao.rs`, hai hàm `loai_anh` và `guid_tu_etag` của `forward.rs`.

**Không chép:** `gui_don.rs`, `lich.rs`, `mau_lua_chon.rs`, `biet_danh.rs`, `dang_lam.rs`, `table_rules.rs`, `bo_loc.rs`, `moc_don.rs`, `dpapi.rs`, `config.rs`, toàn bộ crate AI và CAD, thư mục `bin\`.

**Sửa cho nhiều tài khoản.** `GraphClient` đã là struct truyền theo tham chiếu; chỗ gắn cứng một tài khoản gồm:

| Chỗ | Hiện tại | Sửa thành |
|---|---|---|
| Refresh token | Hàm tĩnh, một tệp `token.bin` | Trait `TokenStore` truyền vào `GraphClient`, khóa theo id tài khoản |
| `tenantId`, `clientId` | Đọc `teams.json` cạnh thư mục `06_Teams` | Tham số khi tạo client, lấy từ cài đặt plugin |
| Bộ nhớ đệm danh sách | Thư mục chung theo `list_id` | Thư mục theo tài khoản + `list_id` |
| Thư mục tải tạm | Cố định trong `%TEMP%\OHTA_TOOL` | Tham số; khối dùng workspace của job |
| Đăng nhập | Mã thiết bị | PKCE qua trình duyệt, `prompt=select_account` |
| Danh sách đang chọn | Registry `HKCU\Software\OFT_Lisp\...` | Tệp `sources.json` của plugin (mục 6) |

**Soát trước khi công khai (bắt buộc, làm trước commit đầu có mã):**

- Xóa tên người thật trong test (`chat.rs`, `moc_don.rs`), thay bằng tên giả.
- Không chép tên công ty, tên khách, tên kênh, đường dẫn `OHTA_TOOL`, `06_Teams`, khóa registry.
- Quy tắc tìm cột theo tên hiển thị ("han hoan thanh", "trang thai", "trien khai", "check") chuyển thành cài đặt, không để mặc định trong mã.
- GUID trong URL deep-link Teams (`parse_graph.rs:482`): có vẻ là id công khai của app Lists, chưa xác minh. Xác minh hoặc chuyển thành cài đặt.
- Thêm bước CI quét GUID, `*.sharepoint.com`, `*.onmicrosoft.com`, email; có thì CI đỏ.

## 4. Đăng nhập và tài khoản

- `teams-plugin login --label <nhãn>`: mở trình duyệt, nhận mã ở cổng loopback, đổi lấy token, đọc `/me`, lưu.
- Scope xin: đúng bộ OhtaTeams đang dùng, thêm `ChannelMember.Read.All` và `offline_access`.
- Lưu: refresh token vào `keyring`, service `ahw-plugin-teams`, khóa là id người dùng Entra. Bảng nhãn → id, tên, email ở `accounts.json`.
- Mỗi lần chạy, exe đổi refresh token lấy access token mới rồi ghi refresh token mới. Microsoft không thu hồi refresh token cũ khi đã dùng, nên hai tiến trình chạy cùng lúc không làm hỏng nhau.
  `shortcut:` không lưu đệm access token, mỗi lần gọi tốn thêm một yêu cầu; nâng cấp khi tab chậm thấy rõ.
- Refresh token hết hạn sau 90 ngày không dùng, hoặc bị thu hồi: exe thoát với mã lỗi riêng và thông báo "Tài khoản `<nhãn>` cần đăng nhập lại" (WF3).
- Dữ liệu của plugin (`accounts.json`, `sources.json`, trạng thái nghe) đặt ở `%LOCALAPPDATA%\ahw-plugin-teams\`, không đặt trong thư mục plugin. Lý do: AHW chỉ cập nhật plugin bằng gỡ rồi cài lại, thư mục plugin bị xóa.

## 5. Hành động: khối và công cụ

Tám hành động trong spec, mỗi hành động một `[[block]]` và một `[[tool]]` cùng mã xử lý.

- Tham số chung: `nguon` (tên danh sách đơn), `tai_khoan` (nhãn).
- **Công cụ ghi bắt buộc truyền `tai_khoan`.** Hộp hỏi của AHW hiện tên công cụ và tham số dạng JSON; bắt buộc truyền thì hộp hỏi luôn có nhãn tài khoản (WF5) mà không phải sửa AHW. Mô tả công cụ ghi rõ: dùng tài khoản AI trừ khi người dùng yêu cầu khác.
- Công cụ đọc: `tai_khoan` tùy chọn, mặc định tài khoản AI.
- Khối: `tai_khoan` trong `config`, trống thì dùng tài khoản cho workflow.
- Sửa đơn dùng `If-Match` như mã cũ; đơn đã bị người khác sửa thì thử lại một lần rồi báo lỗi.
- Tệp đính kèm của đơn đi qua SharePoint REST (`AttachmentFiles`), không qua Graph, như mã cũ.

## 6. Danh sách đơn (nguồn)

- Tab "Thiết lập": chọn nhóm → kênh → tab Lists, đặt tên nguồn. Lưu `sources.json`: tên, id nhóm, kênh, site, list, URL.
- Ánh xạ cột (hạn, trạng thái, người triển khai, người check, độ khó) đặt theo từng nguồn, vì mỗi danh sách đặt tên cột khác nhau.
- Không giới hạn số nguồn.

## 7. Nghe đơn mới

Chỉ hỏi thay đổi, không có tín hiệu đẩy (quyết định 28).

- `teams-plugin listen`: AHW khởi chạy một tiến trình cho mỗi khối đầu vào khi workflow đang chạy.
- Mỗi 30 giây gọi `GET /sites/{site}/lists/{list}/items/delta` kèm token lần trước. Một yêu cầu, một đơn vị tài nguyên. Chu kỳ chỉnh được, 15 đến 300 giây.
- Delta không hỗ trợ `$filter`: plugin tải đơn đã đổi rồi tự so bộ lọc.
- Token delta và tập "đơn đã kích hoạt" lưu xuống đĩa theo từng khối. Tắt mở lại vẫn nhận đơn tới lúc tắt (DV5), không kích hoạt lại đơn cũ (DV2).
- Microsoft trả `410 Gone` (token hết hạn): quét lại toàn bộ, vẫn lọc qua tập đã kích hoạt.
- Lần chạy đầu tiên của một khối: đơn đang khớp bộ lọc **không** kích hoạt, chỉ ghi nhận. Chỉ đơn khớp về sau mới chạy. Tránh chạy hàng loạt đơn cũ khi vừa bật.
- `429` hoặc `503`: dừng mọi yêu cầu đúng theo `Retry-After`.
- Gửi `User-Agent` dạng `NONISV|<tên công ty trong cài đặt>|ahw-plugin-teams/<phiên bản>`.

## 8. Thay đổi trong ahworkflow

Mỗi mục là một PR riêng vào `staging`, theo quy trình 9 bước của repo đó.

| Mục | Thay đổi | Chỗ chạm |
|---|---|---|
| **KH2** | Lệnh tab và nút tab nhận `AHW_SETTING_*` như khối; che bí mật trong đầu ra tab | `plugin_tab.rs` (core) |
| **KH1a** | `Action` có `inputs` (văn bản, nhiều dòng, chọn, ngày, tệp); giá trị gửi qua stdin thay cho `"{}"` cố định | `plugin_tab.rs` (core, app) |
| **KH1b** | Dòng bảng có `id` và `row_action`; bấm dòng chạy lệnh kèm `id` | như trên |
| **KH1c** | Kiểu `thread`: danh sách tin (người gửi, giờ, văn bản, ảnh từ tệp cục bộ, tệp kèm) | như trên |
| **KH1d** | Kiểu `sections`: xếp nhiều thân (bảng, văn bản, thread) trong một màn hình | như trên |
| **KH4** | `[[block]]` thêm trường `listen`. Engine giữ một tiến trình con cho mỗi khối loại này; đọc từng dòng JSON `{key, text, files}`, tạo job, ghi `{"ack": key}` lại stdin | `plugin.rs`, `engine.rs`, `registry.rs`; app: `palette.rs`, `canvas/draw.rs`, `inspector.rs` |
| **KH5** | Khối nguồn có `max_in_flight`: chỉ nhận mục mới khi số job từ nó chưa kết thúc dưới giới hạn. Thêm trần theo plugin, dùng chung giữa các workflow (theo mẫu `ai/limits.rs`). Hiện ô nhập trong inspector | `engine.rs`, `config_form.rs` |
| **KH6** | Khối dựng sẵn `run_workflow`: tạo job ở một khối của workflow khác, truyền văn bản JSON và tệp | `registry.rs`, `engine.rs` |
| **KH7** | `ahw plugin install` cài đè bản mới, giữ `settings.json` | `plugins.rs` |

Ghi chú thiết kế:

- **KH4, lỗi tiến trình nghe.** Tiến trình thoát với mã khác 0 thì khối chuyển `PausedError`, engine vẫn chạy. Hiện nay `folder_watch` lỗi là dừng cả engine; không lặp lại cách đó.
- **KH4, không mất đơn.** Plugin chỉ ghi "đã kích hoạt" sau khi nhận `ack`. AHW chết giữa chừng thì lần sau plugin báo lại đơn đó.
- **KH5 và KH6 khớp nhau.** Workflow được gọi nhận job tại chính khối đầu vào Teams của nó, nên job được gọi cũng tính vào giới hạn của khối đó và trần của plugin (DV9).
- **KH3 không cần nữa:** xem mục 5.
- **KH4 đảo một quyết định cũ của AHW** ("không làm hook chạy ngầm", G5). Cần ghi vào `docs/decisions.md` của ahworkflow.

## 9. Giao diện (tab)

| Tab | Dựng bằng |
|---|---|
| Tài khoản | Bảng + nút "Thêm", "Đăng xuất", "Đổi nhãn", "Đăng xuất tất cả" |
| Thiết lập | Ô chọn nhóm, kênh, tab; bảng nguồn; ánh xạ cột |
| Đơn | Ô chọn nguồn và tài khoản, ô tìm, bảng đơn; bấm dòng mở chi tiết |
| Chi tiết đơn | `sections`: các cột của đơn, nút sửa (ô nhập), `thread` chuỗi đơn, ô soạn tin, bảng tệp |
| Kho hoàn thành | Bảng thư mục con của các "thư mục đơn hoàn thành" trong cài đặt; tìm theo mã; nút mở thư mục |

Giới hạn cần biết:

- Tab là kiểu hiển thị chung do AHW vẽ. Giao diện sẽ đủ chức năng nhưng **không giống hệt** OhtaTeams (không có màu dòng theo trạng thái, không kéo thả, không tự làm mới).
- AHW giới hạn 500 dòng mỗi bảng và 30 giây mỗi lệnh. Danh sách dài phải lọc hoặc tìm; plugin dùng bộ nhớ đệm trên đĩa để mở nhanh.
- Chuỗi tin hiện văn bản và ảnh; thẻ Adaptive hiện dạng văn bản rút gọn.
- Chuỗi tin không tự cập nhật; có nút "Làm mới". Microsoft cấm hỏi thay đổi tin Teams quá một lần mỗi ngày nếu không dùng đăng ký đẩy.

## 10. Kiểm thử

- **`teams-graph`:** test đơn vị cho phân tích JSON (chép 26 test sẵn có, bỏ test dính tên thật). Thêm máy chủ HTTP giả trong test cho: đổi token, delta nhiều trang, `410`, `429` kèm `Retry-After`, `412` khi sửa đơn.
- **`teams-plugin`:** test tích hợp chạy exe với stdin và so stdout, cho từng khối, công cụ, tab; `TokenStore` trong bộ nhớ.
- **Nghe đơn:** test với máy chủ giả: không kích hoạt lại sau khi khởi động lại; không mất đơn khi không có `ack`; lần đầu không kích hoạt đơn cũ.
- **ahworkflow:** mỗi mục KH có test theo mẫu `crates/ahw-core/tests/` với `ahw-test-plugin`.
- **Tay, trên tenant thật:** đăng nhập hai tài khoản; một đơn thử đi hết vòng đọc, sửa, gửi tin, đính tệp, tự kích hoạt workflow.
- **CI repo này:** `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, quét thông tin riêng tư. Chạy trên `windows-latest`.

## 11. Thứ tự làm

Giao một đợt (quyết định 14), nhưng làm theo thứ tự này để mỗi bước chạy thử được:

1. Soát và chép mã Graph; `TokenStore`; đăng nhập PKCE; tab Tài khoản bằng kiểu tab sẵn có.
2. KH2, KH7 trong ahworkflow.
3. Tám hành động dạng khối và công cụ; tab Thiết lập.
4. KH4, KH5, KH6 trong ahworkflow; `listen`.
5. KH1a đến KH1d trong ahworkflow; tab Đơn, Chi tiết đơn, Kho hoàn thành.

## 12. Việc bạn phải làm (ngoài mã)

1. Trong Entra, app hiện có: thêm nền tảng "Mobile and desktop applications" với redirect `http://localhost`.
2. Quản trị viên cấp phép `ChannelMember.Read.All` (quyền mới, do chọn lấy người từ thành viên kênh).
3. Chọn giấy phép cho repo công khai. Hiện chưa có tệp LICENSE: người ngoài xem được mã nhưng không có quyền dùng lại.

## 13. Rủi ro

| Rủi ro | Xử lý |
|---|---|
| Windows Credential Manager giới hạn 2560 byte mỗi mục; refresh token của Microsoft có thể dài hơn | Thử ngay ở bước 1. Quá giới hạn thì cắt token thành nhiều mục liên tiếp. |
| Các mục KH là thay đổi lớn ở ahworkflow, KH4 là khái niệm mới | Mỗi mục một PR nhỏ; KH4 làm trước KH5. |
| Bộ lọc sai làm chạy hàng loạt đơn | Lần đầu không kích hoạt đơn cũ; `max_in_flight` mặc định 1; trần plugin. |
| Engine chỉ chạy sau khi bấm Run trong AHW, không tự chạy khi mở app | "Chỉ khi AHW mở" thực tế là "khi workflow đang chạy". Tự chạy khi mở app là việc của AHW, ngoài plan này. |
| Mã chép sang chưa có test cho phần gọi mạng | Thêm máy chủ giả (mục 10). |
| Mã công khai lộ thông tin nội bộ | Soát tay + CI quét (mục 3). |
| `ChannelMember.Read.All` chưa được cấp thì không chọn được người | Thiếu quyền thì báo lỗi rõ, các phần khác vẫn chạy. |

## 14. Lệch so với spec đã duyệt

Plan này đổi các điểm sau; spec và `docs/decisions.md` đã sửa theo.

- **DV4:** bỏ tín hiệu đẩy và máy chủ trung gian (quyết định 28).
- **TK8:** bỏ "gỡ plugin xóa token". AHW không báo cho plugin khi bị gỡ. Thay bằng nút "Đăng xuất tất cả".
- **KH3:** bỏ; công cụ ghi bắt buộc truyền nhãn tài khoản.
- **GD7:** Kho hoàn thành là duyệt thư mục đơn hoàn thành trên máy hoặc mạng, không phải đơn trên Lists (quyết định 30).
- **Thêm:** nhiều danh sách đơn (quyết định 31); KH7 cài đè plugin.

## 15. Bổ sung sau bước Checklist

Số yêu cầu trong các mục trên theo spec cũ; spec hiện tại đã đánh số lại. Bước 6 sẽ soát lại toàn bộ.

**Khối chờ phản hồi (CP1 đến CP8).**

- `[[block]]` kiểu `teams_cho_phan_hoi` có trường `listen` như khối đầu vào.
- Job tới khối: AHW đỗ job và gửi cho tiến trình nghe một dòng `{"wait": <khóa>, "inputs": {...}}`. Khóa là id job.
- Tiến trình nghe giữ danh sách đơn đang đỗ trên đĩa. Mỗi 60 giây, với từng đơn: `GET /teams/{nhóm}/channels/{kênh}/messages/{chuỗi}/replies`, lấy tin sau mốc.
- Có tin mà `mentions` chứa id tài khoản của khối: ghi dòng `{"resume": <khóa>, "outputs": {...}}`; AHW cho job chạy tiếp và trả `ack`.
- AHW báo `{"cancel": <khóa>}` khi job bị hủy.
- Giới hạn của Microsoft: 1 yêu cầu mỗi giây cho mỗi kênh. Plugin đọc tuần tự, cách nhau ít nhất 1 giây.

**KH8 trong ahworkflow.** Mở rộng KH4: tiến trình nghe nhận dòng `wait` và `cancel`, trả dòng `resume`. Job đỗ theo cách khối `approval` đang đỗ (không chiếm chỗ chạy). Trạng thái đỗ lưu trên đĩa như hàng đợi.

**Tự chạy tiếp sau đăng nhập (WF3, DV12).** Dùng lại KH8, không thêm cơ chế:

- Khối hành động gặp tài khoản cần đăng nhập lại: exe thoát với mã riêng kèm `{"wait": "auth:<id tài khoản>"}`; AHW đỗ job thay vì tính là lỗi.
- Tiến trình nghe theo dõi `accounts.json`; tài khoản đăng nhập lại thì ghi `resume` cho mọi job đỗ theo khóa đó. AHW chạy lại khối từ đầu.
- Cần một tiến trình nghe luôn chạy cho plugin ngay cả khi workflow không có khối đầu vào Teams: khai ở mức plugin trong `plugin.toml`, không ở mức khối. Đây là điểm đổi so với mục 8 (KH4 ghi "một tiến trình cho mỗi khối"): **một tiến trình nghe cho mỗi plugin mỗi workflow đang chạy**, phục vụ mọi khối của plugin trong workflow đó.

**KH9.** `Action` thêm `timeout_s`, trần 600 giây như khối.

**Vai cột (quyết định 40).** Thay "ánh xạ cột" ở mục 6. Gán trong tab Thiết lập; lưu trong `sources.json`. Khối và công cụ nhận tên vai, không nhận tên cột.

**Công tắc "tự nhận đơn" (DV2).** Trong `config` của khối đầu vào. Tắt thì tiến trình nghe không hỏi delta cho khối đó.

**Một job chưa kết thúc cho mỗi đơn (DV3).** Tiến trình nghe cần biết job kết thúc: AHW gửi dòng `{"done": <khóa>}` khi job từ khối nguồn kết thúc. Cũng là dữ liệu KH5 cần để đếm job đang chạy.

**Kiểm thử thêm.** Máy chủ giả cho `replies`: tin có tag, tin không tag, tin của chính tài khoản, tin tới lúc tiến trình tắt.

**Rủi ro thêm.** Giao thức giữa AHW và tiến trình nghe giờ có sáu loại dòng (`job`, `ack`, `wait`, `resume`, `cancel`, `done`). Đây là phần phức tạp nhất của cả việc; nên làm và test ở ahworkflow trước mọi phần khác của plugin.
