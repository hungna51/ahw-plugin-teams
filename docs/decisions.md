# Quyết định thiết kế

## Grill 2026-12-15

1. **Phạm vi.** Đơn trên Microsoft Lists, tin nhắn Teams, tệp đính kèm. Không có Phòng AI.
2. **Hình thức.** Plugin là tiến trình riêng theo khung plugin hiện có (`plugin.toml`, JSON qua stdin/stdout). Không dựng thẳng vào `ahw-app`.
3. **Giao diện.** Đầy đủ như OhtaTeams, dựng bằng tab của plugin. Khung tab của AHW được mở rộng thêm kiểu hiển thị mới khi plugin cần (chuỗi tin nhắn, ô soạn tin).
4. **Mã nguồn.** Exe Rust mới, dùng lại crate `ohta-teams-core`. Crate được sửa để hỗ trợ nhiều tài khoản.
5. **Nơi đặt mã.** Repo mới riêng cho plugin. Repo ahworkflow chỉ nhận phần mở rộng khung chung.
6. **Tài khoản.** Nhiều tài khoản, một tenant, đăng nhập cùng lúc, mỗi tài khoản một nhãn.
7. **Đăng nhập.** OAuth PKCE qua trình duyệt hệ thống. Dùng lại app Entra của OhtaTeams (cùng `clientId`, cùng scope), thêm redirect `http://localhost`. Token lưu trong Windows Credential Manager, riêng cho từng nhãn.
8. **Workflow.** Plugin cung cấp hành động (khối và công cụ). Sự kiện Teams kích hoạt workflow để bản sau.
9. **Chọn tài khoản trong khối.** Khối ghi nhãn; để trống thì dùng tài khoản cho workflow.
10. **Chọn tài khoản khi AI gọi.** Công cụ nhận nhãn tùy chọn; để trống thì dùng tài khoản AI. AI được truyền nhãn khác khi người dùng yêu cầu. Không có hộp hỏi riêng cho việc chọn tài khoản.
11. **Gửi ra ngoài.** Công cụ ghi (gửi tin, sửa đơn, đính tệp) khai mức `irreversible`. Trợ lý hỏi trước khi gửi và hộp hỏi ghi rõ nhãn tài khoản. Khối `ai` chỉ tự gửi khi bật `allow_irreversible`.
12. **Duyệt trong workflow.** Dùng khối `approval` sẵn có, đặt theo từng bước. Không thêm cơ chế duyệt mới.
13. **Token hết hạn.** Khối tạm dừng kèm lý do; đăng nhập lại thì khối chạy tiếp.
14. **Giao hàng.** Một đợt duy nhất.

## Clarify 2026-12-15

Quyết định 8 bị thay bởi 19 đến 23. Quyết định 4 và 5 được sửa bởi 17.

15. **Khung AHW.** Mã plugin nằm trọn ở repo này. Repo ahworkflow vẫn nhận các thay đổi khung chung mà plugin cần (mục KH trong spec).
16. **Thay OhtaTeams.** Plugin thay hẳn OhtaTeams cho đơn, tin nhắn, tệp. Phần AI (Phòng AI, Thử nhanh, Mẫu vẽ, CAD) do workflow của AHW đảm nhận, không thuộc plugin.
17. **Chủ crate.** Mã Graph của `ohta-teams-core` chuyển hẳn sang repo này và được sửa cho nhiều tài khoản. Repo không phụ thuộc `OHTA_TOOL`.
18. **Màn hình.** GD1 đến GD4 và Kho hoàn thành. Không có ghim đơn, tính giá.
19. **Teams là đầu vào.** Plugin khai báo một khối đầu vào. Đơn khớp bộ lọc của khối tự tạo job, không cần người bấm.
20. **Nhận đơn mới.** Hai cách. Có máy chủ trung gian thì nhận tín hiệu đẩy. Không có thì hỏi thay đổi mỗi 30 đến 60 giây. Chỉ chạy khi AHW đang mở.
21. **Giới hạn chạy cùng lúc.** Hai mức: giới hạn riêng ở mỗi khối đầu vào (mặc định 1) và trần chung của plugin. Đơn vượt giới hạn xếp hàng, không bị bỏ.
22. **Phân loại rồi giao AI.** Một workflow phân loại đơn (ví dụ chấm độ khó) rồi gọi thẳng workflow làm đơn.
23. **Bộ lọc.** Khối đầu vào lọc theo các cột của đơn (trạng thái, người phụ trách, độ khó).
24. **Nhãn.** Đổi tên và xóa nhãn luôn được phép, có cảnh báo. Khối dùng nhãn không còn tồn tại thì báo lỗi khi chạy.
25. **Tài khoản AI.** Là một tài khoản Microsoft 365 thật, đã có giấy phép Teams và đã ở trong kênh đơn.
26. **Nguồn người.** Người phụ trách và người được tag lấy từ thành viên kênh đơn.
27. **Tên.** Repo `ahw-plugin-teams`, công khai. `id` của plugin là `teams`.

## Plan 2026-12-15

Quyết định 20 bị thay bởi 28. Quyết định 18 được sửa bởi 30.

28. **Nhận đơn mới.** Chỉ hỏi thay đổi mỗi 30 giây bằng delta của Lists. Bỏ tín hiệu đẩy và máy chủ trung gian. Lý do: Microsoft ghi tín hiệu đẩy cho Lists trễ trung bình dưới 1 phút, tối đa 6 giờ, và sau tín hiệu vẫn phải gọi delta.
29. **Nguồn người.** Giữ quyết định 26 (thành viên kênh). Chấp nhận xin quản trị viên cấp quyền mới `ChannelMember.Read.All`.
30. **Kho hoàn thành.** Là các thư mục đơn hoàn thành trên máy hoặc ổ mạng, không phải đơn đã xong trên Lists. Bỏ 25/12/2026 (G21 của ahworkflow): đơn hoàn thành xem ở tab "Kho dữ liệu" của plugin `ohta-kho`.
31. **Nhiều danh sách đơn.** Plugin khai được nhiều nguồn, mỗi nguồn một tên. Không giới hạn số lượng.
32. **Thư viện.** Giữ `reqwest` và `tokio` của mã chép sang. Đăng nhập PKCE tự viết. Token trong `keyring`.
33. **Dữ liệu plugin.** Đặt ở `%LOCALAPPDATA%\ahw-plugin-teams\`, ngoài thư mục plugin, để cài lại không mất.
34. **Công cụ ghi.** Bắt buộc truyền nhãn tài khoản. Sửa quyết định 10 cho riêng công cụ ghi.
35. **Gỡ plugin.** Không tự xóa token. Có nút "Đăng xuất tất cả".

## Checklist 2026-12-15

Quyết định 13 được sửa bởi 39. Quyết định 26 được nói rõ bởi 40.

36. **Sửa theo phản hồi.** Workflow có khối chờ phản hồi: job dừng tới khi người check tag tài khoản của khối trong chuỗi đơn, rồi AI đọc tin mới, sửa và gửi check lại.
37. **Điều kiện chạy tiếp.** Chỉ tin tag đúng tài khoản của khối. Khi chạy tiếp, job nhận mọi tin mới kể từ mốc, không chỉ tin có tag.
38. **Phát hiện tin mới.** Đọc chuỗi của riêng các đơn đang đỗ, mỗi 60 giây, không dùng máy chủ. Chấp nhận rủi ro trái hướng dẫn "một lần mỗi ngày" của Microsoft.
39. **Token hết hạn.** Sau khi đăng nhập lại, job tự chạy tiếp, không cần bấm trong workflow.
40. **Vai cột.** Người dùng gán vai cột (trạng thái, hạn, người làm, người check, độ khó) cho từng nguồn. Không cố định tên cột trong mã.
41. **Giới hạn chạy cùng lúc.** Job đỗ chờ duyệt hoặc chờ phản hồi không tính. Job tạm dừng vì lỗi có tính.
42. **Chờ phản hồi không hết hạn.** Job đỗ tới khi có tin tag hoặc bị hủy.
43. **Giữ ấm hội thoại AI 8 giờ.** Là tính năng của khối `ai` trong AHW; spec riêng ở ahworkflow, không thuộc plugin này.
44. **Vòng sửa.** AHW không cho nối vòng trong một workflow; vòng sửa và gửi check lại làm bằng workflow gọi lại chính nó.

## Implement 2026-12-15

45. **Tài khoản mặc định.** Hai tài khoản mặc định (cho workflow, cho AI) lưu trong `accounts.json` của plugin và đặt trong tab Tài khoản, không phải cài đặt của AHW. Lý do: cài đặt của AHW chỉ có lựa chọn cố định trong `plugin.toml` và plugin không ghi được vào đó. Sửa spec TK7, WF2 và test I-TK-07, I-WF-02.
46. **Kho token.** Windows Credential Manager nhận tối đa 1280 ký tự mỗi mục (đo trên máy thật). Token cắt thành mảnh 1200 ký tự: mục `<id>.n` giữ số mảnh, `<id>.0`... giữ từng mảnh.

## Implement 2026-12-16 (tiến trình nghe, P10 đến P13)

47. **Cấu hình khối qua `config` của AHW G7.** Khối đầu vào `teams_don_moi` và khối chờ `teams_cho_phan_hoi` khai `config` trong `plugin.toml`; AHW gửi giá trị người dùng đặt qua dòng `blocks`. Mỗi ô bộ lọc là một chuỗi, các giá trị cách nhau bằng dấu phẩy, vì `config` của AHW chỉ nhận chữ, số và bật/tắt. Tám khối hành động vẫn nhận tham số cố định qua `AHW_TEAMS_THAM_SO`; chuyển sang `config` là việc sau.
48. **Trạng thái của khối đầu vào lưu theo mã khối**, ở `listen/don-<mã khối>.json` trong thư mục dữ liệu plugin. Giao thức của AHW không cho tiến trình nghe biết nó chạy cho workflow nào, nên hai workflow có khối đầu vào trùng mã sẽ dùng chung trạng thái. Chấp nhận tạm; sửa khi AHW gửi kèm tên workflow.
49. **Báo lỗi cấu hình và "cần đăng nhập lại" của khối đầu vào ra stderr** (AHW ghi vào `runs/listen/<plugin>.log`). Giao thức của AHW chưa có dòng nào để tiến trình nghe đặt trạng thái cho một khối, nên khối đầu vào không hiện "tạm dừng" trên canvas như DV12 viết; nó chỉ thôi hỏi tới khi đăng nhập lại. Cần một dòng trạng thái ở AHW để làm đủ DV12.
50. **Mỗi khối đầu vào tự hỏi delta.** Plan mục 7a ghi các khối cùng nguồn và cùng tài khoản dùng chung một lần gọi; chưa làm, vì mỗi khối có mốc delta riêng theo bộ lọc của nó.
51. **Biết tài khoản đã đăng nhập lại bằng refresh token đổi.** Plan mục 7c ghi theo dõi trạng thái trong `accounts.json`, nhưng tệp đó không giữ trạng thái đăng nhập. Tiến trình nghe nhớ refresh token lúc job đỗ; token trong kho khác đi thì báo chạy tiếp cho khóa `auth:<id>`.
52. **`key` của job là `<mã khối>:<id đơn>`.** AHW không tạo job thứ hai cho một `key` chưa kết thúc, và plugin cũng tự giữ "đơn có job chưa kết thúc" tới khi nhận `done` (DV3).
53. **Đồng hồ thử.** Bản debug nhận `AHW_TEAMS_GIAY_MS`: một "giây" của các chu kỳ dài bấy nhiêu mili giây, để test không phải chờ chu kỳ thật. Bản release không đọc biến này.

54. **Tám khối hành động chuyển sang `config`.** Thay câu cuối của quyết định 47: tám khối hành động khai `config = { nguon = "", tai_khoan = "" }` trong `plugin.toml`, nhận hai tham số này từ `config` trong stdin của khối (cổng `in` đè `config`, chuỗi rỗng giữ mặc định) và bỏ hẳn biến môi trường `AHW_TEAMS_THAM_SO`.

## G16 việc B7 (cửa sổ đơn)

55. **Lệnh cửa sổ đơn là lệnh con của tab.** `tab cua-so-don <lenh>` (như `tab che-do-xem-luu` của G14), không thêm `[[tool]]` hay `[[tab]]`; test `i_hd_10` vẫn đếm 8 công cụ. Hợp đồng ở `docs/hop-dong-cua-so-don.md`. Công cụ AI cho các thao tác này chưa cần.
56. **`doc` tái dùng form G13.** Trả `form.groups` đúng mô tả G13 và `cot` đúng khung của tab Đơn, thay vì dựng khung thứ hai (G16 điều 18.1). `header`, `save` và ô `files` của G13 không trả.
57. **Cột chuỗi trò chuyện cấu hình được.** Cài đặt `cot_chuoi` (mặc định `teamsConversationMetadata`); đọc tối đa 2 chuỗi từ các cột đó (G16 M3, điều 21.1).
58. **Tệp đính kèm lớn không dùng phiên tải lên.** Đính kèm của dòng danh sách chỉ có `AttachmentFiles/add` của SharePoint (một yêu cầu); Graph và SharePoint không có phiên tải lên cho nó. Mọi cỡ tới trần 25 MB đi một yêu cầu. Phiên tải lên (Graph, mảnh 3,125 MB) dùng cho **tệp gửi kèm tin trò chuyện** lớn hơn 4 MB. Kiểm thật còn lại: một yêu cầu 25 MB có qua tenant không (xem tiến độ B7).
59. **M19 (emoji unicode nào Graph nhận): chưa kiểm thật.** Dùng đề xuất của spec: chỉ thả 6 loại của Teams (`like`, `heart`, `laugh`, `surprised`, `sad`, `angry`); bỏ biểu cảm nhận mọi loại.
60. **Trò chuyện chỉ còn thả tim (24/12/2026), thay quyết định 59.** `bo_cam_xuc` chỉ có `heart`; mọi biểu cảm đọc từ Teams gộp thành một tim, mỗi người tính một lần; bỏ tim thì gỡ mọi biểu cảm của tài khoản trên tin đó.
