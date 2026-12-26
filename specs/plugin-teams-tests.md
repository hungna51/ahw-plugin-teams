# Tests: Plugin Teams cho AHW

Trạng thái: **đã duyệt và khóa 2026-12-15**. Sửa sau khóa (có duyệt): I-TK-07, I-WF-02 ngày 2026-12-15, theo quyết định 45. Danh sách này bị khóa: không sửa test để cho mã qua. Muốn đổi phải quay lại bước 7 và xin duyệt lại.

Spec: [plugin-teams.md](plugin-teams.md). Việc: [plugin-teams-tasks.md](plugin-teams-tasks.md).

## Cách đọc

| Tiền tố | Loại | Chạy ở đâu |
|---|---|---|
| `U-` | Đơn vị, không mạng | `cargo test` repo này |
| `I-` | Tích hợp: chạy `teams-plugin.exe` với stdin, so stdout và mã thoát | `cargo test` repo này |
| `A-` | Test ở repo ahworkflow, dùng plugin giả | `cargo test` repo ahworkflow |
| `M-` | Tay, trên tenant thật | Bước 9 |

Môi trường chung cho mọi test `I-`:

- Máy chủ HTTP giả thay Microsoft; exe nhận địa chỉ qua biến môi trường. Máy chủ ghi lại mọi yêu cầu nhận được.
- Kho token giả trong bộ nhớ thay Windows Credential Manager, có sẵn hai tài khoản nhãn `AI` và `Nguoi`.
- `AHW_TEAMS_DATA` trỏ thư mục tạm. Có sẵn nguồn `N1` đã gán đủ năm vai cột, trừ khi test nói khác.
- "Lỗi" nghĩa là mã thoát khác 0 và thông báo trên stderr.

Mã test viết trước mã chạy, đúng theo danh sách này; lúc viết xong mọi test `I-` và `U-` phải đỏ.

## Khung

| ID | Cho | Khi | Thì |
|---|---|---|---|
| I-RT-01 | `plugin.toml` của repo | AHW nạp bằng `ahw plugin install` (bản `staging`) | Nạp không lỗi; có 8 khối hành động, khối đầu vào, khối chờ phản hồi, 8 công cụ, 4 tab |
| I-RT-02 | Mã nguồn repo | Chạy bước quét riêng tư của CI trên một tệp chứa GUID, tên miền `*.sharepoint.com` hoặc email | Bước quét thất bại và nêu tệp, dòng |

## Phân tích dữ liệu (U)

| ID | Cho | Thì |
|---|---|---|
| U-01 | JSON cột và dòng của Lists | Ra đúng danh sách đơn với mọi cột |
| U-02 | Cột người một giá trị và nhiều giá trị | Ra đúng tên và id |
| U-03 | Trang delta có đơn đổi và đơn xóa | Tách đúng hai nhóm và lấy được token |
| U-04 | Văn bản có `@Tên` và danh sách người | Ra HTML có thẻ `at` và mảng `mentions` đúng id |
| U-05 | Tin có ảnh dán, tệp kèm, thẻ Adaptive | Ra văn bản, đường dẫn ảnh, tệp; thẻ ra tiêu đề |
| U-06 | Giá trị sửa cho từng vai cột | Ra đúng thân `PATCH` (người dùng `LookupId`, ngày dạng UTC) |
| U-07 | Cột ẩn chứa thông tin chuỗi của đơn | Ra đúng id nhóm, kênh, chuỗi |
| U-08 | Bộ lọc theo vai cột và một đơn | Khớp khi mọi vai có khai đều khớp; vai trống không lọc |

## Tài khoản và cài đặt

| ID | YC | Cho | Khi | Thì |
|---|---|---|---|---|
| I-TK-01 | TK1 | Hai tài khoản, một cái token hỏng | Chạy tab Tài khoản | Bảng có 2 dòng: nhãn, tên, email, trạng thái đúng từng cái |
| I-TK-02 | TK2 | Máy chủ giả cấp mã đăng nhập | `login --label Moi` rồi gọi địa chỉ loopback với mã | Có tài khoản `Moi`; token nằm trong kho token |
| I-TK-03 | TK3 | Đã có nhãn `AI` | `login --label AI` | Lỗi nêu nhãn trùng; không mở đăng nhập |
| I-TK-04 | TK4 | Hai tài khoản | Đăng xuất `Nguoi` | Kho token không còn mục của `Nguoi`; mục của `AI` còn nguyên |
| I-TK-05 | TK5 | Token giả có chuỗi dấu hiệu | Chạy mỗi khối, công cụ, tab một lần, kể cả đường lỗi | Chuỗi dấu hiệu không xuất hiện trong stdout, stderr, hay bất kỳ tệp nào dưới thư mục dữ liệu và workspace |
| I-TK-06 | TK6 | Có tệp `token.bin` của OhtaTeams ở chỗ quen thuộc | Chạy một hành động | Tệp không bị đọc, không bị đổi |
| I-TK-07 | TK7 | Hai tài khoản | Chạy tab Tài khoản; đặt mặc định cho workflow là `Nguoi`; đặt mặc định là nhãn không có | Tab có hai ô chọn mặc định, lựa chọn là các nhãn hiện có; lần đặt đầu được lưu; lần sau lỗi theo WF1 |
| I-TK-08 | TK8 | Hai tài khoản | "Đăng xuất tất cả" | Kho token không còn mục nào của plugin |
| I-TK-09 | TK9 | Nhãn `Nguoi` | Đổi nhãn thành `Hung` chưa xác nhận; rồi có xác nhận | Lần đầu: không đổi, trả cảnh báo. Lần hai: nhãn mới dùng được, nhãn cũ báo lỗi theo WF1 |
| I-TK-10 | TK10 | `AI` đang là tài khoản AI mặc định | Đăng xuất `AI` | Lựa chọn tài khoản AI thành trống |
| I-TK-11 | TK11 | Cài đặt thiếu `clientId` | Chạy một hành động | Lỗi chỉ tới cài đặt plugin; máy chủ giả không nhận yêu cầu nào |
| I-TK-12 | TK12 | Máy chủ giả trả 403 kèm lý do | Chạy "Đọc chuỗi đơn" | Lỗi chứa nguyên văn lý do |

## Hành động

Mỗi test chạy cả dạng khối và dạng công cụ, trừ khi ghi khác.

| ID | YC | Cho | Khi | Thì |
|---|---|---|---|---|
| I-HD-01 | Liệt kê đơn | 150 đơn, 40 đơn trạng thái X | Lọc trạng thái X | Ra đúng 40 đơn; cờ "còn nữa" tắt |
| I-HD-02 | Liệt kê đơn | 150 đơn | Không lọc | Ra 100 đơn; cờ "còn nữa" bật |
| I-HD-15 | Liệt kê đơn (G23) | 150 đơn, 40 đơn trạng thái X | Lấy 41 đơn, nêu đầu tên cột, "đã xong" gồm X | Tổng 150; 40 đơn đầu đã xong; chỉ có cột được nêu; có tên các nguồn |
| I-HD-03 | Đọc đơn | Một đơn | Đọc theo id | Ra mọi cột, kèm giá trị theo vai |
| I-HD-04 | Tệp | Đơn có 2 tệp | Liệt kê; rồi tải một tệp | Ra tên, kích thước, ngày; tệp nằm trong workspace, đúng nội dung |
| I-HD-05 | Đọc chuỗi | Chuỗi 3 tin, 1 tệp kèm | Đọc | Ra 3 tin đúng thứ tự: người gửi, giờ, nội dung, tệp |
| I-HD-06 | Sửa đơn | Một đơn | Sửa từng vai: trạng thái, hạn, người làm, người check, độ khó | Máy chủ giả nhận `PATCH` đúng cột của từng vai |
| I-HD-07 | Đính tệp | Tệp trong workspace | Đính lên đơn | Máy chủ giả nhận tệp đúng tên, đúng nội dung |
| I-HD-08 | Gửi tin | Đơn có chuỗi | Gửi tin có tag một người và một tệp | Máy chủ giả nhận trả lời trong chuỗi, có `mentions` và tệp |
| I-HD-09 | Gửi tin | Đơn chưa có chuỗi | Gửi tin | Máy chủ giả nhận tin đầu chuỗi mới; id chuỗi được ghi lại vào đơn |
| I-HD-10 | Mức | `plugin.toml` | Đọc mức của 8 công cụ | 5 công cụ đọc là `read`; 3 công cụ ghi là `irreversible` |
| I-WF-01 | WF1 | Nhãn `Khong` không có | Hành động với `tai_khoan=Khong` | Lỗi nêu `Khong` và liệt kê `AI`, `Nguoi` |
| I-WF-02 | WF2 | Chưa đặt tài khoản mặc định | Khối để trống nhãn; công cụ đọc để trống nhãn | Lỗi chỉ tới tab Tài khoản |
| I-WF-03 | WF3 | Token của `AI` bị từ chối | Chạy khối; rồi `listen` thấy `AI` đăng nhập lại | Khối thoát bằng yêu cầu đỗ khóa `auth:<id>`; `listen` in dòng `resume` cho khóa đó |
| I-WF-04 | WF4 | Token của `AI` bị từ chối | Chạy công cụ | Lỗi "Tài khoản `AI` cần đăng nhập lại"; không có yêu cầu đỗ |
| I-WF-05 | WF5 | | Ba hành động ghi thành công | Đầu ra có nhãn tài khoản đã dùng |
| I-WF-06 | WF6 | `plugin.toml` | Đọc lược đồ tham số của 3 công cụ ghi | `tai_khoan` là bắt buộc; gọi thiếu thì lỗi |
| I-WF-07 | WF7 | Nguồn `N2` chưa gán vai "độ khó" | Lọc theo độ khó trên `N2`; hành động với nguồn `Khong` | Lỗi nêu tên nguồn và vai thiếu; lỗi nêu nguồn không có |
| I-WF-08 | WF8 | Máy chủ giả trả 412 một lần; rồi luôn 412 | Sửa đơn | Trường hợp một: thành công sau một lần đọc lại. Trường hợp hai: lỗi, đúng 2 lần `PATCH` |

## Đầu vào workflow

Test chạy `listen`, gửi dòng `blocks`, điều khiển máy chủ giả, đọc các dòng in ra. Chu kỳ rút xuống mức test.

| ID | YC | Cho | Khi | Thì |
|---|---|---|---|---|
| I-DV-00 | giao thức | | Gửi `blocks` sai định dạng; gửi đúng | Sai: thoát lỗi. Đúng: bắt đầu hỏi delta |
| I-DV-01 | DV1 | Bộ lọc trạng thái ∈ {A, B} và độ khó ∈ {1} | Đơn đổi thành (A,1); (A,2); (C,1) | Chỉ đơn (A,1) ra dòng `job` |
| I-DV-02 | DV2 | Khối tắt "tự nhận đơn"; khối bật nhưng bộ lọc trống | Gửi `blocks` | Khối tắt: không hỏi delta. Khối bật trống: báo lỗi cấu hình cho khối đó |
| I-DV-03a | DV3 | Đơn đã có job, chưa nhận `done` | Đơn rời bộ lọc rồi khớp lại | Không có dòng `job` mới |
| I-DV-03b | DV3 | Như trên, đã nhận `done` | Đơn rời bộ lọc rồi khớp lại | Có dòng `job` mới |
| I-DV-03c | DV3 | Đơn vẫn khớp, đổi một cột không thuộc bộ lọc | Hỏi delta | Không có dòng `job` mới |
| I-DV-04a | DV4 | Đã in `job`, đã nhận `ack` | Tắt `listen`, chạy lại | Không in lại `job` của đơn đó |
| I-DV-04b | DV4 | Đã in `job`, chưa nhận `ack` | Tắt `listen`, chạy lại | In lại `job` của đơn đó |
| I-DV-04c | DV4 | `listen` đang tắt | Một đơn chuyển sang khớp; chạy `listen` | In `job` cho đơn đó |
| I-DV-05 | DV5 | Đơn có 2 tệp | Đơn khớp | Dòng `job` có tên nguồn, mã đơn, id, mọi cột, 2 tệp |
| I-DV-06 | DV6 | Chu kỳ đặt 10 giây và 900 giây | Chạy | Dùng 15 giây và 300 giây |
| I-DV-07a | DV7 | Chưa có trạng thái; 3 đơn đang khớp | Chạy lần đầu | Không có dòng `job` |
| I-DV-07b | DV7 | Đã chạy; đổi bộ lọc, 2 đơn đang khớp bộ lọc mới | Gửi `blocks` mới | Không có dòng `job`; đơn khớp sau đó thì có |
| I-DV-11a | DV11 | Máy chủ giả trả 429 với `Retry-After: 3` | Hỏi delta | Không có yêu cầu nào trong 3 giây; sau đó hỏi tiếp; không thoát lỗi |
| I-DV-11b | DV11 | Máy chủ giả đóng kết nối | Hỏi delta 3 lần | Không thoát lỗi; khoảng cách giữa các lần tăng dần |
| I-DV-11c | DV11 | Máy chủ giả trả 410 | Hỏi delta | Quét lại toàn bộ; không in `job` cho đơn đã khớp từ trước |
| I-DV-12 | DV12 | Token tài khoản của khối bị từ chối | Hỏi delta; rồi đăng nhập lại | Báo khối tạm dừng với lý do "cần đăng nhập lại"; sau đăng nhập hỏi delta tiếp |

DV8, DV9, DV10: xem A-KH5, A-KH6, M-05.

## Chờ phản hồi

| ID | YC | Cho | Khi | Thì |
|---|---|---|---|---|
| I-CP-01 | CP1 | Nhận `wait` cho đơn có chuỗi, tài khoản `AI` | Chuỗi có tin mới tag `AI` | In `resume` đúng khóa |
| I-CP-02a | CP2 | Như trên | Tin mới không tag ai; tin tag `Nguoi` | Không in `resume` |
| I-CP-02b | CP2 | Như trên | Tin do `AI` gửi, tự tag `AI` | Không in `resume` |
| I-CP-03 | CP3 | Sau mốc có 2 tin không tag rồi 1 tin tag, 1 tệp kèm | In `resume` | Đầu ra có cả 3 tin (người gửi, giờ, nội dung, tệp) và mốc mới; không có tin trước mốc |
| I-CP-04a | CP4 | 2 job đỗ, 5 đơn khác không đỗ | Chạy 2 chu kỳ | Máy chủ giả chỉ nhận yêu cầu `replies` của 2 chuỗi đó |
| I-CP-04b | CP4 | Chu kỳ đặt 5 giây và 5000 giây | Chạy | Dùng 30 giây và 600 giây |
| I-CP-05 | CP5 | Job đỗ | 3 chu kỳ không có tin; rồi nhận `cancel` | Vẫn đỗ, không lỗi; sau `cancel` không còn yêu cầu cho chuỗi đó |
| I-CP-06 | CP6 | Job đỗ; tắt `listen` | Tin tag tới; chạy lại `listen` | In `resume` |
| I-CP-07 | CP7 | Đơn chưa có chuỗi | Nhận `wait` | Báo lỗi cho khóa đó; không đỗ |

CP8: xem M-06.

## Giao diện (đầu ra của lệnh tab)

Test so JSON mà lệnh tab in ra. Việc AHW vẽ đúng JSON đó nằm ở các test A-KH1.

| ID | YC | Cho | Khi | Thì |
|---|---|---|---|---|
| I-GD-01a | GD1 | Nguồn có 30 đơn | Tab Đơn, lọc trạng thái X, tìm mã `AB` | Bảng chỉ có đơn khớp cả hai; mỗi dòng có `id` và lệnh bấm dòng |
| I-GD-01b | GD1 | Nguồn có 700 đơn | Tab Đơn, không lọc | 500 dòng và thông báo cần lọc thêm |
| I-GD-02 | GD2 | Chi tiết một đơn | Nút sửa với giá trị mới cho từng vai | Máy chủ giả nhận `PATCH` đúng; màn hình trả về hiện giá trị mới |
| I-GD-03a | GD3 | Chuỗi có văn bản, ảnh, tệp, thẻ | Mở chi tiết | Phần `thread` có đủ tin; ảnh là tệp cục bộ; thẻ hiện tiêu đề |
| I-GD-03b | GD3 | Chi tiết một đơn | Soạn tin có tag và tệp, bấm gửi | Máy chủ giả nhận tin đúng; chuỗi trả về có tin mới |
| I-GD-04 | GD4 | Đơn có 2 tệp | Tải một tệp; đính một tệp | Tệp nằm trong thư mục tải về của cài đặt; máy chủ giả nhận tệp đính |
| I-GD-05 | GD5 | Tài khoản đang chọn là `Nguoi` | Gửi tin từ chi tiết đơn | Yêu cầu tới máy chủ giả mang token của `Nguoi` |
| I-GD-06a | GD6 | Kênh có 4 thành viên | Lấy danh sách người | Ra đúng 4 người; người chưa có trên site được ghi sau một lần `ensureuser` |
| I-GD-06b | GD6 | Máy chủ giả từ chối đọc thành viên | Mở chi tiết đơn | Ô chọn người báo lỗi rõ; cột, chuỗi, tệp vẫn hiện |
| I-GD-07 | GD7 | Hai thư mục kho, 5 thư mục đơn | Tab Kho hoàn thành, tìm mã `12` | Chỉ thư mục có `12` trong tên; mỗi dòng có lệnh mở; không lệnh nào ghi vào kho. Đã bỏ cùng tab ngày 25/12/2026 (G21) |
| I-GD-08 | GD8 | Máy chủ giả có 2 nhóm, kênh, danh sách | Thêm nguồn, gán vai, sửa tên, xóa | `sources.json` đúng sau từng bước; tên nguồn trùng thì lỗi |

## Khung AHW (ở repo ahworkflow)

Mức yêu cầu. Spec và test chi tiết viết ở ahworkflow khi làm từng việc; các test dưới đây là tối thiểu phải có.

| ID | YC | Cho | Khi | Thì |
|---|---|---|---|---|
| A-KH2-01 | KH2 | Plugin có cài đặt thường và bí mật | Chạy lệnh tab và lệnh nút tab | Tiến trình nhận `AHW_SETTING_*` của cả hai |
| A-KH2-02 | KH2 | Lệnh tab in ra giá trị bí mật | Hiển thị | Giá trị thành `***` |
| A-KH7-01 | KH7 | Plugin đã cài, có `settings.json` và bí mật | Cài đè bản mới | Bản mới chạy; cài đặt và bí mật còn nguyên |
| A-KH4-01 | KH4 | Workflow có khối nguồn của plugin | Bấm chạy; tiến trình nghe in dòng `job` | Có đúng một job ở khối đó với văn bản và tệp; tiến trình nhận `ack` |
| A-KH4-02 | KH4 | Như trên | Dừng workflow; tắt plugin; thoát app | Tiến trình nghe kết thúc trong cả ba trường hợp |
| A-KH4-03 | KH4 | Tiến trình nghe thoát mã 1 | | Các khối của plugin tạm dừng kèm lý do; khối khác và engine vẫn chạy |
| A-KH4-04 | KH4 | Hai dòng `job` cùng `key` | | Chỉ một job |
| A-KH4-05 | KH4 | Workflow không có khối nào của plugin | Bấm chạy | Không khởi chạy tiến trình nghe |
| A-KH8-01 | KH8 | Job tới khối đỗ | | Tiến trình nhận `wait`; job đỗ, không chiếm chỗ chạy |
| A-KH8-02 | KH8 | Job đỗ | Tiến trình in `resume` kèm đầu ra | Job chạy tiếp, khối sau nhận đầu ra đó |
| A-KH8-03 | KH8 | Job đỗ | Hủy job | Tiến trình nhận `cancel` |
| A-KH8-04 | KH8 | Job đỗ | Dừng rồi chạy lại workflow | Job vẫn đỗ; tiến trình nhận lại `wait` |
| A-KH8-05 | KH8 | Khối thường thoát bằng mã xin đỗ kèm khóa | Tiến trình in `resume` cho khóa | Job đỗ không tính là lỗi; sau `resume` khối chạy lại với cùng đầu vào |
| A-KH5-01 | KH5 | `max_in_flight` = 1, 3 dòng `job` | | Một job chạy, hai job xếp hàng đúng thứ tự, hiện trong hàng đợi |
| A-KH5-02 | KH5 | Như trên | Job đầu đỗ ở khối duyệt hoặc khối chờ | Job thứ hai được chạy |
| A-KH5-03 | KH5 | Như trên | Job đầu tạm dừng vì lỗi | Job thứ hai vẫn chờ |
| A-KH5-04 | KH5 | Trần plugin = 2, hai workflow mỗi cái `max_in_flight` = 2 | 4 dòng `job` | Tổng job đang chạy không quá 2 |
| A-KH5-05 | KH5 | Job từ khối nguồn kết thúc | | Tiến trình nhận `done` đúng khóa |
| A-KH6-01 | KH6 | Workflow A có `run_workflow` trỏ khối nguồn của B | Job của A tới khối đó | B có job mới với JSON và các tệp truyền sang; job của A đi tiếp không chờ |
| A-KH6-02 | KH6 | Workflow trỏ `run_workflow` về chính nó, `max_in_flight` = 1 | Job gọi rồi kết thúc | Job mới chạy sau khi job gọi kết thúc; không kẹt |
| A-KH6-03 | KH6 | Trỏ tới workflow hoặc khối không có | | Khối lỗi kèm lý do |
| A-KH1-01 | KH1 | Nút có ô văn bản, nhiều dòng, chọn, ngày, tệp | Điền và bấm | Lệnh nhận đúng giá trị qua stdin |
| A-KH1-02 | KH1 | Nút không có ô nhập | Bấm | Chạy như hiện nay |
| A-KH1-03 | KH1 | Khai ô nhập sai kiểu | Nạp | Nút đó bị bỏ kèm lý do, tab vẫn hiện |
| A-KH1-04 | KH1 | Ô nhập | Bàn phím và trình đọc màn hình | Có nhãn, tới được bằng Tab |
| A-KH1-05 | KH1 | Bảng có `id` và lệnh bấm dòng | Bấm dòng | Lệnh nhận `id` của dòng |
| A-KH1-06 | KH1 | Bảng không có lệnh bấm dòng | Bấm dòng | Không có gì xảy ra |
| A-KH1-07 | KH1 | Thân `thread` với văn bản, ảnh, tệp | Hiển thị | Thấy người gửi, giờ, văn bản, ảnh, tên tệp |
| A-KH1-08 | KH1 | Tin chứa mã HTML | Hiển thị | Hiện dạng chữ, không chạy |
| A-KH1-09 | KH1 | Đường dẫn ảnh ngoài thư mục cho phép | Hiển thị | Không nạp ảnh |
| A-KH1-10 | KH1 | Thân `sections` gồm bảng, văn bản, thread | Hiển thị | Thấy cả ba theo thứ tự |
| A-KH1-11 | KH1 | `sections` lồng `sections` | Nạp | Lỗi phân tích |
| A-KH9-01 | KH9 | Nút khai `timeout_s` = 120; nút khai 5000 | Chạy lệnh mất 60 giây | Nút đầu chạy xong; nút sau bị giới hạn ở 600 |

## Tay, trên tenant thật (bước 9)

| ID | YC | Việc | Thì |
|---|---|---|---|
| M-01 | TK2 | Đăng nhập 2 tài khoản qua trình duyệt | Cả hai hiện trong tab; mở Credential Manager thấy 2 mục (hoặc các mục cắt nhỏ) |
| M-02 | bảng hành động | Một đơn thử: đọc, sửa trạng thái, gửi tin có tag, đính tệp, bằng tài khoản AI | Thấy đúng trên Teams và Lists, mang tên tài khoản AI |
| M-03 | WF6 | Nhờ trợ lý gửi tin bằng tài khoản người | Hộp hỏi hiện nhãn tài khoản người, đơn, nội dung |
| M-04 | DV1 đến DV7 | Workflow có khối đầu vào; đổi một đơn cho khớp | Job xuất hiện trong khoảng 1 phút; đổi lại cho khớp lần nữa không sinh job trùng |
| M-05 | DV8 đến DV10 | Workflow phân loại gọi workflow làm đơn; giới hạn 1; cho 3 đơn khớp | Từng đơn chạy lần lượt; hai đơn còn lại hiện trong hàng đợi |
| M-06 | CP1 đến CP8 | Workflow gửi check rồi chờ; người check trả lời có tag AI; workflow gọi lại chính nó | Job chạy tiếp trong khoảng 2 phút, nhận đủ tin mới; vòng hai lại đỗ chờ |
| M-07 | WF3 | Thu hồi phiên của tài khoản AI trên Entra lúc job đang chạy; rồi đăng nhập lại | Job đỗ kèm lý do; đăng nhập lại xong job tự chạy tiếp |
| M-08 | GD1 đến GD8 | Bấm thử mọi nút của 4 tab và màn chi tiết đơn | Không lỗi; kết quả đúng trên Teams và Lists |
| M-09 | GD9 | Như M-08 ở theme sáng, theme tối, cửa sổ 375px | Không vỡ bố cục, chữ đọc được |
| M-10 | rủi ro | Để workflow có job đỗ chạy 8 giờ | Ghi lại số lần Microsoft giới hạn tần suất |

## Đối chiếu yêu cầu với test

| Yêu cầu | Test |
|---|---|
| TK1 đến TK12 | I-TK-01 đến I-TK-12; M-01 |
| Bảng hành động | I-HD-01 đến I-HD-10; M-02 |
| WF1 đến WF8 | I-WF-01 đến I-WF-08; M-03, M-07 |
| DV1 đến DV7, DV11, DV12 | I-DV-01 đến I-DV-12; M-04 |
| DV8, DV9 | A-KH5-01 đến A-KH5-05; M-05 |
| DV10 | A-KH6-01 đến A-KH6-03; M-05 |
| CP1 đến CP7 | I-CP-01 đến I-CP-07; M-06 |
| CP8 | A-KH6-02; M-06 |
| GD1 đến GD8 | I-GD-01 đến I-GD-08; M-08 |
| GD9 | A-KH1-04, A-KH1-07, A-KH1-10; M-09 |
| KH1, KH2, KH4 đến KH9 | A-KH* |

## Không test được trước khi chạy thật

- Microsoft có giới hạn tần suất việc đọc chuỗi mỗi 60 giây không (M-10 chỉ quan sát).
- Refresh token thật có vừa giới hạn 2560 byte của Windows Credential Manager không (M-01).
- Hình dạng thật của thẻ Adaptive do Lists tạo; I-GD-03a dùng mẫu chép từ một tin thật đã xóa thông tin riêng.
