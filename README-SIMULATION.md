# Thí nghiệm tương tác

Chạy bản lab bằng `scripts/start-pipeline.ps1` như trước, mở cổng 3001. Không thay `.env`, model, key hay cấu hình OpenAI hiện có.

## Sử dụng

1. Để thử không tốn API, chọn **Mẫu lực** hoặc **Mẫu dây**.
2. Mở **Thí nghiệm tương tác**, đọc nguồn dữ kiện và giả định, đánh dấu đã kiểm tra rồi bấm **Bắt đầu thí nghiệm**.
3. Giữ chuột trái trên vật được khai báo tương tác để dừng/kéo riêng vật đó; vật khác vẫn chạy. Thả chuột đặt vận tốc vật giữ về 0. Trong 3D, kéo trên mặt phẳng hướng về camera; góc nhìn vẫn dùng OrbitControls khi không giữ vật.
4. **Mặt đỡ / vật cố định có collider**: kéo bằng chuột để di chuyển, giữ **Shift + kéo ngang** để xoay quanh trục Z. Trong bảng chọn vật điều khiển rồi nhập vị trí X/Y/Z và góc X/Y/Z (độ); 2D chỉ có góc Z. Hệ thống chỉ chuyển vật sang chế độ kinematic khi bạn thao tác, giữ nguyên trạng thái khối gỗ và để contact solver xử lí. Giới hạn 2 m/s, 60°/s. Nhập góc/vị trí tự tiếp tục chạy thí nghiệm; nếu cần dừng, dùng Pause. Target trong ô là góc yêu cầu, output góc Z của vật là trạng thái đang đạt được. Góc mới có thể làm hộp mất tiếp xúc hoặc rơi; không ép hộp trượt ngược theo kịch bản.
5. Bật/tắt trọng lực hoặc sửa đại lượng số trong bảng. Thay khối lượng/lực/trọng lực giữ nguyên trạng thái hiện tại; sửa vận tốc áp dụng ngay tại thời điểm đang xem. Tham số dây/lò xo cập nhật khớp nối, có thể gây quá độ.
6. Nút khôi phục đưa về dữ liệu và thời gian ban đầu. Thí nghiệm chạy đến ít nhất60 giây, không tự lặp sau thời lượng video gốc; timeline mở rộng tương ứng. Timeline phát lại lịch sử thử nghiệm; chỉnh tại thời điểm trước sẽ bỏ phần lịch sử phía sau. WebM ghi lại lịch sử tới thời điểm hiện tại (ít nhất bằng thời lượng cảnh gốc). Lịch sử tương tác chỉ nằm trong phiên trình duyệt; project JSON lưu mô hình gốc.

Để AI tạo mô hình, chọn **Thêm thí nghiệm tương tác · cơ học** trước khi gửi đề; có thể kết hợp checkbox Blender 3D. Dùng pipeline API ba slot. Cảnh cũ không tự có tương tác vật lí: cần tạo lại khi bật tùy chọn hoặc nhập SimulationSpec hợp lệ. Trang SVG/GSAP vẫn là video; tương tác này ở trang Three.js.

## Tiết kiệm token

- Giữ nguyên ba bước ANALYZE → GENERATE → REVIEW, không thêm bước gọi AI. Mặc định không yêu cầu SimulationSpec.
- Khi bật, AI chỉ khai báo đồ thị thành phần nhỏ và trích dẫn dữ kiện; không sinh vòng lặp MCP hoặc code vật lí. ANALYZE có trần 32768 token khi thinking, 16384 khi không thinking ở adapter Responses/chat trực tiếp; JSON phân tích được yêu cầu ngắn; không thay reasoning effort/model đã cấu hình.
- Kéo vật, đổi tham số, phát lại, xuất PNG/WebM đều chạy cục bộ; không gọi AI hoặc Blender/MCP. Cache tách riêng chế độ tương tác và 2D/3D; mở project đã lưu không gọi AI.
- Rapier 0.19.3 chỉ tải khi bấm bắt đầu thí nghiệm. Không gọi API trả phí trong các bài kiểm thử mới.

## Chặn dữ kiện bịa và giới hạn

- Backend nhận schema đóng, cấm trường code/script và loại thành phần ngoài danh sách. Kiểm tra ID, tham chiếu, số hữu hạn, đơn vị, miền giá trị và hình học collider.
- Đại lượng `given` phải trích đúng đề gốc và khớp số sau chuyển đổi SI được tính bằng code. Kiểm tra lại sau REVIEW và khi lưu/mở project. AI review chấp thuận không vượt qua được kiểm tra này.
- Đại lượng thiếu phải ghi `assumption` và lý do; giao diện yêu cầu giáo viên kiểm tra mô hình trước khi chạy. Mặc định chưa khai báo: vận tốc/ma sát/độ nảy/cản = 0, không có trọng lực. Tiếp xúc dùng trung bình hệ số hai vật; đề cho hệ số cặp tiếp xúc cần dùng cùng tham chiếu cho cả hai vật.
- Chỉ hỗ trợ vật rắn, trọng lực đều, lực không đổi, va chạm/ma sát và khớp dây/lò xo/cầu/bản lề. 2D khóa trục z; được phép quay z cho vật trong đồ thị tương tác. 3D dùng cùng runtime với GLB Blender và collider proxy được công khai. Phải khai báo vật cố định làm sàn; đường mặt đất chỉ là nét vẽ.
- Lực nổi hiện có module thủy tĩnh hình hộp trong nước đứng yên (xem bên dưới). Quang học, mạch điện và chất lỏng có sóng/dòng chảy chưa có bộ giải tương ứng. AI được yêu cầu trả `simulation:null` kèm cảnh báo; yêu cầu tương tác sẽ báo chưa tạo được thí nghiệm, không nhận hoạt ảnh thay thế và không tự retry. Backend chặn một số dấu hiệu miền chưa hỗ trợ, thành phần lạ bị từ chối. Danh sách từ khóa không phải bộ hiểu ngữ nghĩa toàn diện.
- **Không thể bảo đảm AI không bao giờ hallucinate.** Trích dẫn khớp không chứng minh AI chọn đúng nguyên lí, gán đúng đại lượng, dựng đúng hình học/điểm neo hay viết đúng lời giải. Giáo viên phải xem lại; kết quả giải tích phía dưới vẫn thuộc đề gốc, không được tự nhận là kết quả thí nghiệm đã sửa.
- Chưa hỗ trợ biểu thức/lực tùy ý, đổi hình học bằng tham số, dòng chảy/sóng/chất lỏng biến dạng, vật mềm hay vận tốc góc ban đầu. Giới hạn: 64 đại lượng; 32 vật/lực/khớp mỗi loại; thời lượng 600 s. Bước vật lí cố định 1/120 s; nghiệm số có sai số, tham số quá cứng có thể không ổn định.

## Kiểm thử không mất phí

`cargo test --quiet`, `npm --prefix web test`, `npm --prefix web run build`.

Sau khi build Rust: `node lab/test-simulation-app.mjs --record` dùng ba provider giả trên loopback, Chrome thật và Rapier WASM thật, kiểm tra lực/khối lượng/kéo giữ/dây/trọng lực, đếm request AI và thử dữ kiện sai dù reviewer duyệt. Tạo screenshot, báo cáo và WebM dưới `.lab-runtime/simulation-qa`; process/port thử nghiệm được dọn trong `finally`.


## Khung quan sát và thanh điều khiển

Play/Reset/timeline/tốc độ luôn hiện ở mép dưới màn hình, kể cả khi đang cuộn xem tham số hoặc lời giải. Cuộn trên canvas chỉ cuộn trang; dùng nút −/+ để zoom, Góc gốc để khôi phục camera. Canvas có border và đường bounds 2D/3D. Kéo thả giới hạn theo kích thước toàn bộ vật; góc xoay không vừa vùng quan sát sẽ được báo.

Biên không phải tường vật lí. Nếu vật tự rơi hoặc đi ra ngoài do thí nghiệm, app tạm dừng và báo bấm↺ khôi phục; không tự bật nảy hoặc dịch vật về trong. Xuất WebM vẫn chạy theo lịch sử vật lí. Giải thích kỹ thuật tại [ARCHITECTURE.md](ARCHITECTURE.md).


## Khối gỗ trong nước — thủy tĩnh

Đã có module `simulation.fluids` cho box xoay tự do trong một thể tích nước hình hộp đứng yên. Không còn dùng lực nổi hằng hoặc hoạt ảnh để giả Archimedes. Runtime cắt thể tích hộp theo ranh giới nước, tính Vchìm và tâm thể tích chìm, rồi đặt lực `ρnước × g × Vchìm` tại tâm đó. Có mô-men khi vật nghiêng; force/torque được xóa rồi tính lại mỗi step.

- Body dynamic chọn `mass` kg **hoặc** `density` kg/m3. Density tính khối lượng theo thể tích hình học. 2D cần `depth` là tham chiếu đại lượng m; depth bị khóa ở UI vì thay kích thước cần dựng lại. 3D dùng dimensions XYZ.
- Fluid `{id,entityId,density,bodies,linearDrag?,angularDamping?}`; entityId là box nước tĩnh không xoay, không phải collider sàn. Tối đa4 reservoir không chồng lên nhau; một body chỉ thuộc một fluid, target chỉ hỗ trợ box không parts. Gravity bắt buộc.
- Cản tuyến tính kg/s và giảm chấn góc1/s là tùy chọn. Nếu tự chọn phải ghi assumption; không được coi thời gian quá độ là kết quả đo từ đề. Mặc định không cản. Không cho di chuyển fixed supports khi dùng mô hình reservoir tĩnh.
- UI báo khối lượng, phần trăm thể tích chìm và lực nổi. Khối có thể nghiêng; 60% thể tích chìm không luôn tương ứng12cm chiều cao. Với gỗ600/nước1000: m4.8kg, cân bằng khoảng60% chìm và48N; nhấn chìm hoàn toàn thì80N. Gỗ900/nước1000 cân bằng90%; vật nặng hơn nước sẽ chìm hoặc tựa đáy, không bị ép nổi.
- Nước có vật liệu trong suốt và đường mặt nước do viewer thêm; vẫn không có sóng, nước bắn, dòng chảy hay thay đổi mực nước. Cần chấp nhận giả thiết bể lớn, cố định.

Mẫu có thể import không gọi AI: [examples/buoyancy-wood.json](examples/buoyancy-wood.json); dùng Blender MCP để dựng GLB như các project3D khác. `node lab/test-buoyancy-app.mjs --record` kiểm scene GLB thật, thao tác chuột,60/90%/80N/gravity/reset và xuất WebM, không gọi AI.
