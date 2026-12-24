# Plan, Checklist, Tasks: mở đơn nhanh

Spec: [mo-don-nhanh.md](mo-don-nhanh.md), PO duyệt 24/12/2026.
Nhánh: `feat/mo-don-nhanh` ở `ahw-plugin-teams` và `ahworkflow`.

## 1. Đo từng yêu cầu (đơn thử, chỉ đọc, 24/12/2026)

| Lệnh | Tổng | Trong đó |
|---|---|---|
| `doc` | 3,85 s | xin quyền 3 lần (0,41 + 0,24 + 0,20); đơn 0,26; cột 0,39; tìm danh sách người 0,20; mỗi người 0,13; thành viên kênh 1,41; quyền sửa 0,23 |
| `tep-ds` | 1,0 s | xin quyền 0,46; danh sách 0,24; mỗi tệp 0,09 |
| `chat-doc` | 10,9 s | 22 yêu cầu lần lượt; 8 yêu cầu chỉ để tìm nhóm của kênh (4,2 s), 4 yêu cầu để lấy tên (2,5 s) |
| `chat-thanh-vien` | 1,7 s | xin quyền 0,44; thành viên 1,27 |
| Hỏi đơn nào đổi (`items/delta`) | 0,12 s | cộng xin quyền 0,41; lần đầu đọc hết 3.790 dòng mất 4,8 s |

Ước tính sau khi sửa, khi đã nhớ sẵn: ô 0,7–0,9 s (mục tiêu 1,5), chat 2,2–2,6 s (mục tiêu 3). Khi chưa nhớ gì: ô khoảng 1,8 s, chat khoảng 4,5 s. Nhịp ngầm làm mới phần nhớ trước khi hết hạn, nên khi AHW đã chạy hơn một nhịp thì là trường hợp đầu.

Giới hạn của Microsoft (learn.microsoft.com/graph/throttling-limits, bản 19/11/2026): đọc tin của một kênh **1 lần/giây/kênh**; mặc định GET cũng là 1 lần/giây/kênh và 30 lần/giây cho cả công ty. Đúng con số trong spec.
Mỗi nhịp gửi: 1 lần delta + 1 lần mỗi kênh có chuỗi đơn (hiện 2 kênh), tức khoảng 0,02 lần/giây/kênh. Lần chạy đầu: tải từng đơn một, nghỉ 3 giây giữa hai đơn.

## 2. Cách làm

### 2.1 Plugin `ahw-plugin-teams`

| Việc | Cách |
|---|---|
| Nhớ sẵn (B2) | `teams-graph/src/nho_tam.rs`: tệp JSON ở `<dữ liệu plugin>/nho/<id tài khoản>/`. `GraphClient` chỉ dùng khi lệnh bật (`doc`, `chat-doc`, `chat-thanh-vien`, `doi`). `luu` và mọi lệnh ghi không bật, nên vẫn đọc mới. Quyền sửa không có trong phần nhớ. Đăng xuất thì xóa thư mục của tài khoản |
| Xin quyền | Mỗi quyền chỉ xin một lần dù nhiều câu hỏi cùng chờ. Không ghi quyền ra tệp |
| Hỏi cùng lúc (B3) | `doc`, `tep-ds`, `chat-doc`: những câu hỏi độc lập gửi cùng lúc; hai chuỗi cùng lúc |
| Lệnh `dang-dung` | Tài khoản đang dùng và các tài khoản còn đăng nhập. Không gọi mạng |
| Lệnh `doi` | Đơn đã đổi, đơn bị xóa, chuỗi có tin mới, tính từ mốc AHW đưa vào. Lỗi một kênh không làm hỏng cả nhịp |
| Lệnh `tai` | Tải ảnh, tệp đơn, tệp chat vào đúng đường dẫn AHW đưa: ghi tệp tạm rồi đổi tên; giới hạn cỡ; tệp không đổi thì không tải lại |
| `chat-doc` với `anh: false` | Trả chữ ngay, kèm danh sách ảnh còn thiếu |

### 2.2 AHW `ahworkflow`

| Việc | Cách |
|---|---|
| Bản lưu | `ahw-core/src/order_copy.rs`. Trong thư mục đơn có `ban-luu/`: `doc.json`, `tep.json`, `chat.json`, `anh/`, `so-tep.json` (sổ tệp AHW đã tải). Tệp chat ở `tep-chat/`. Mỗi JSON có số phiên bản, id tài khoản, giờ lưu và câu trả lời nguyên văn của plugin |
| Danh sách | `don/teams/_danh-sach/<nguồn>/<chế độ xem>.json`. Có từ tìm, tag, trang sau hoặc bộ lọc khác chế độ xem thì không lưu |
| Nhịp 60 giây | `ahw-core/src/order_sync.rs`, hai luồng sống cùng app: luồng chữ, và luồng ảnh + tệp, để tệp 100 MB không chặn nhịp. Sổ `don/teams/<nguồn>/_nhip.json` giữ mốc delta và việc còn dở, nên tắt giữa chừng thì chạy tiếp |
| Đơn đang mở | Cửa sổ tự đọc; nhịp ngầm bỏ qua đơn đó và chỉ báo cho cửa sổ biết đơn vừa đổi |
| AI đang làm | Trạng thái `Running` hoặc `Waiting` trong sổ phiên AI: tệp mới chờ, cửa sổ hiện tên tệp đang chờ. Tệp nhịp ngầm đã tải mà AI chưa được báo thì vẫn được báo ở tin kế tiếp |
| Nút quay | Quay khi mở cửa sổ, khi bấm, khi thử lại. Nhịp 60 giây của chat đang mở chạy lặng, không khóa ô nhập |
| Dọn | Mỗi giờ một lần. Ngày vào kho lấy từ `ohta-kho` (`kho-don`, trường `id` và `luc`) |

### 2.3 Điều chưa làm được trọn

- Tin cũ bị sửa hoặc thả tim không đẩy chuỗi lên đầu kênh, nên nhịp ngầm không thấy. Mở đơn thì đúng (spec A4.5).

## 3. Checklist soát spec

| Câu hỏi | Kết quả |
|---|---|
| Mỗi điều có cách kiểm không | Có, xem bảng ở mục 4 |
| Có điều nào mâu thuẫn không | Một chỗ: A6.3 nói nút quay thì chưa gửi tin được, A4.1 nói chat đọc lại mỗi 60 giây. Hiểu là nhịp tự động không quay nút, nếu không thì cứ 60 giây lại khóa ô nhập |
| Con số ước tính đã đo chưa | Đã đo từng yêu cầu ở mục 1; đo lại cả đường đi sau khi làm |
| Có gì ghi lên Teams không | Chỉ các mục nghiệm thu 4 đến 7, trên đơn thử |

## 4. Bộ test khóa

| Spec | Test |
|---|---|
| B2, B3 | plugin `i_nhanh`: lần hai không hỏi lại cột, người, nhóm, thành viên; quyền sửa luôn hỏi; `luu` luôn đọc mới; tài khoản khác không dùng chung; nhóm nhớ sai thì hỏi lại một lần; đăng xuất thì hết |
| A4, A8 | plugin `i_nhanh`: `doi` lần đầu, lần sau, mốc hết hạn, đơn xóa, một kênh lỗi |
| A2, A5 | plugin `i_nhanh`: `tai` ghi đè, quá cỡ, lỗi giữa chừng giữ bản cũ, tệp không đổi, tên lạ không ra ngoài thư mục |
| A3, A5, A7, A8 | app `order_copy`: hỏng, bản cũ, khác tài khoản; trùng tên tệp đơn và tệp chat; tệp tự để vào không bị đụng; chế độ xem nào được lưu |
| A1, A2, A4, A5, A9 | app `order_sync`: máy chủ giả chạy nhiều nhịp; AI đang làm; cửa sổ đang mở; dọn ở ngày 29 và 30; kho không trả lời; đăng xuất |
| A6, A8 | app `order_window`, `order_view`, `order_chat`: bản lưu thì không có khung xám và không sửa được; nút quay; thông báo lỗi |

Test đã viết xong thì không sửa để cho mã qua.

## 5. Tasks

1. Test và mã plugin: nhớ sẵn, hỏi cùng lúc, `dang-dung`, `doi`, `tai`, `chat-doc` không ảnh; tài liệu hợp đồng.
2. Test và mã `order_copy`.
3. Test và mã `order_sync`, dọn, nối vào app.
4. Cửa sổ đơn, cột chat, nút quay, bấm tệp mở bản trên máy.
5. Bảng đơn: lưu và hiện chế độ xem, nút quay.
6. Phiên AI được báo tệp nhịp ngầm đã tải.
7. `fmt`, `clippy`, test của hai gói; soát mã; so với spec.
8. Build, thử trên đơn thử, đo 5 lần, chụp hai theme và cửa sổ hẹp, chạy 30 phút.
9. PR ở hai repo.

## 6. Analyze

Mỗi điều A1–A9, B1–B3 có task và test ở trên. Không có task nào nằm ngoài spec.
