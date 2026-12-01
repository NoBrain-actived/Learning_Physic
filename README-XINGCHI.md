# Physics Studio · Xingchi Lab

> Tài liệu lịch sử cho bản một key. Cấu hình hoạt động hiện tại là `.env` với ba slot độc lập: xem [README-API-SLOTS.md](README-API-SLOTS.md). Không chạy probe một key cũ trong chế độ ba slot.

Bản thử nghiệm độc lập tại `D:\physics-studio-xingchi-lab`, sử dụng Cline CLI thật và `gpt-6.1-sol` qua Xingchi Responses API. Không dùng cấu hình Codex/Cline toàn máy. Không chỉnh dự án gốc `D:\physics-studio-rust`.

## Chạy

```powershell
cd D:\physics-studio-xingchi-lab
powershell -ExecutionPolicy Bypass -File .\scripts\start-xingchi.ps1
```

Mở http://127.0.0.1:3001. Những lần sau có thể thêm `-SkipBuild`. Nhấn Ctrl+C trong terminal để dừng cây tiến trình của phiên lab. Launcher không dừng ứng dụng đang chiếm cổng.

Key và model nằm trong `.env.xingchi` (đã có cấu hình riêng); mẫu là `.env.xingchi.example`. Không dùng `.env` của dự án gốc. Cline được cài cục bộ, cố định phiên bản 3.0.75 trong `tools/cline-runtime`.

## Luồng hoạt động

Cấu hình hiện tại: `gpt-6.1-sol`, reasoning `xhigh`, giới hạn 600 giây. Giới hạn được đồng bộ ở Rust, bridge, CLI và provider. Trong lúc tạo, giao diện đọc `/api/lab-progress` và chỉ hiển thị trạng thái có request ID khớp với lần gọi hiện tại; không hiển thị nội dung suy luận.

Log lần gọi `1424b5fc-5cf8-43bc-8541-edd068a0658b` xác nhận 35 sự kiện phản hồi từ model trước khi giới hạn cũ 300 giây hủy tác vụ. Thông báo cũ “API AI chưa phản hồi” không chính xác cho trường hợp đã có phản hồi nhưng chưa trả xong cảnh. Bản sửa đổi thông báo thành chưa hoàn tất cảnh, giữ reasoning XHIGH theo yêu cầu. Tăng giới hạn không bảo đảm model luôn hoàn thành.

Giao diện Three.js → Rust `/api/analyze` → Node worker → Cline CLI → Xingchi `/v1/responses` → JSON cảnh được backend kiểm tra → hoạt ảnh Three.js trên mặt phẳng XY. Có phát/dừng, tua, lưu PNG và ghi WebM trong trình duyệt.

Worker giữ system prompt mặc định của Cline. Cấu hình `openai-compatible` kết hợp `client: openai` và `protocol: openai-responses`; không dùng `openai-native` vì chế độ đó tự thêm công cụ tạo ảnh mà nhóm API hiện tại từ chối. Các công cụ shell, file, browser, MCP và agent đều bị tắt. Không tự tạo lại cảnh khi lỗi. Cline dùng giới hạn thử lại tối thiểu CLI hỗ trợ (`--retries 1`).

## Kiểm tra và chẩn đoán

```powershell
node --test lab/*.test.mjs tests/video-validation.test.mjs tests/video-render-guard.test.mjs
node lab/probe.mjs
powershell -ExecutionPolicy Bypass -File scripts/verify-isolation.ps1
```

Input/config Cline riêng và thư mục job tạm được xóa khi request kết thúc hoặc bị hủy. Runtime có thể còn artifact pipeline được giữ để chẩn đoán; các artifact được kiểm tra không chứa key nhưng có thể chứa đề bài riêng tư, nên không chia sẻ. `.lab-runtime` và `.env.xingchi` bị loại khỏi Git. Progress công khai chỉ có metadata, không có prompt hay output model.

Giao diện Three.js ở `/` và SVG/GSAP ở `/video` đều dùng Cline Responses khi chạy lab với Xingchi. SVG dùng một lần gọi với prompt SVG riêng, kiểm tra `Composition`, rồi dựng preview/xuất MP4 bằng pipeline hiện có. Không dùng prompt/schema Three.js để tạo SVG. Các cấu hình không phải Xingchi hoặc không bật lab giữ đường HTTP cũ. JSON hợp lệ không bảo đảm mọi minh họa đều đẹp hoặc đúng vật lí; cần đánh giá riêng từng bài trước khi dùng giảng dạy.

Kiểm tra SVG thực tế: project `1795603844504-0` được tạo từ model qua `/api/videos`, đã đạt trạng thái `ready`. Trình duyệt xác nhận timeline GSAP dài 6 giây, SVG thay đổi từ t=0 đến t=3 và không có lỗi JavaScript. Xem tại `/video?video=1795603844504-0`. Đây là kết quả API thật trong app; chưa chạy xuất MP4 cho project thử này.

## Kết quả kiểm tra ngày 25/11/2026

- Kết nối Cline thật trả được `{"ok":true}` với `gpt-6.1-sol`.
- Các con số kiểm thử ở báo cáo này là snapshot lịch sử, không phải kết quả hiện tại. Chạy lệnh kiểm thử trong `README.md` sau mỗi thay đổi.
- Tạo cảnh con tàu đầy đủ: lần đầu dừng vì log streaming lặp (đã sửa); hai lần sau không nhận nội dung trước giới hạn 180 và 300 giây. **Chưa xác nhận tạo cảnh/video thành công qua Xingchi.** Job tạm và log có dữ liệu request hiện được dọn khi worker kết thúc.
- Kiểm tra mã nguồn, `.env` gốc và cấu hình Codex không thay đổi đã qua.

Cập nhật: lần gọi tiếp theo của người dùng đã trả cảnh khối gỗ sau 36 giây, nhưng thừa một `}` trước `]` cuối mảng keyframe. Worker nay chỉ loại bỏ đúng một dấu thừa kiểu này khi toàn bộ JSON sau đó parse được; không bổ sung dữ kiện hoặc hoàn thiện JSON bị cắt. Các lỗi JSON còn lại được chuyển nguyên tới backend để báo đúng lỗi định dạng. Timeout Cline được ánh xạ đúng sang lỗi hết thời gian chờ. Cảnh khối gỗ đã lưu được kiểm tra bằng validator Rust và phát lại ở giao diện (3 entity, 12 giây, không lỗi JavaScript), không gọi API thêm. Các lần timeout trước vẫn là kết quả thực tế của các lần gọi đó.
