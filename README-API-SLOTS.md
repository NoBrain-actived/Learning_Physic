# Cấu hình 3 API riêng

File đang dùng: `D:\physics-studio-xingchi-lab\.env`.

Đã kiểm tra cả Three.js và SVG bằng server API giả lập cục bộ, xác nhận đúng thứ tự ba bước và key/model/URL riêng. Chưa gọi API thật với các slot mới vì đang để trống cho bạn điền.

Đã sao lưu cấu hình trước đó từ `.env.xingchi` sang `.env.backup-20261125-203526`, xác minh bản sao có cùng hash. Dự án gốc `D:\physics-studio-rust`, `.env` gốc và cấu hình Codex/Cline toàn máy không thay đổi. Bản lab trước đó chưa có file `.env`; cấu hình hoạt động là `.env.xingchi`.

Điền đủ 9 trường sau trong `.env`:

| Slot | URL | Model | Key |
|---|---|---|---|
| Phân tích đề | `ANALYZE_BASE_URL` | `ANALYZE_MODEL` | `ANALYZE_API_KEY` |
| Dựng animation | `GENERATE_BASE_URL` | `GENERATE_MODEL` | `GENERATE_API_KEY` |
| Kiểm tra/sửa | `REVIEW_BASE_URL` | `REVIEW_MODEL` | `REVIEW_API_KEY` |

URL là URL gốc của API, ví dụ `https://api.example.com/v1`, không nối `/responses` hoặc `/chat/completions`. Có thể dùng chung hoặc khác nhà cung cấp/model/key ở từng slot. Model ID phải khớp nhà cung cấp.

`*_API_MODE=auto`: riêng URL Xingchi dùng Cline CLI thật theo cách đã kiểm tra trong lab; các URL khác gọi Responses trực tiếp. Nếu nhà cung cấp chỉ hỗ trợ Chat Completions, đổi slot đó thành `*_API_MODE=chat_completions`. Có thể chọn `responses` tường minh. Cline chỉ được dùng khi slot chọn `cline_responses`, hoặc auto nhận đúng URL Xingchi; các slot khác không phụ thuộc Cline.

Mức suy luận hiện để `xhigh` ở cả ba slot theo lựa chọn trước đó. Bạn có thể đổi từng `*_REASONING_EFFORT` thành `high`, `medium`, `low`, hoặc để trống nếu model không hỗ trợ tùy chọn này. Timeout của mỗi bước riêng biệt là 600 giây (cho phép 15–600). Ba bước nối tiếp, nên đây không phải giới hạn 600 giây cho toàn pipeline. Tách slot không bảo đảm nhanh hơn; lựa chọn model/effort theo công việc mới quyết định tốc độ.

Sau khi điền, dừng terminal cũ bằng Ctrl+C và chạy:

```powershell
cd D:\physics-studio-xingchi-lab
powershell -ExecutionPolicy Bypass -File .\scripts\start-pipeline.ps1 -SkipBuild
```

Mở `http://127.0.0.1:3001` cho Three.js hoặc `/video` cho SVG/GSAP. Launcher cũ `start-xingchi.ps1` cũng chuyển sang launcher mới khi có `.env`.

Khi slot còn trống, app báo rõ các tên biến thiếu, vô hiệu hóa nguồn API và không gọi AI. Không đọc key từ `.env.xingchi` hoặc bản backup để thay thế. Chỉnh file cần khởi động lại server để nhận cấu hình mới. File mẫu sạch là `.env.pipeline.example`.

Luồng mới: ANALYZE trả JSON dữ kiện/phương trình/kế hoạch hình → GENERATE trả project theo đúng hợp đồng Three.js hoặc SVG → REVIEW trả kết luận và project sửa hoàn chỉnh nếu cần → validator Rust → preview/render. Có đúng ba lượt gọi khi cả ba bước thành công; không có vòng lặp tự gọi lại có phí. Render và các kiểm tra cục bộ không gọi API.

Kết quả từng bước: `.lab-runtime/pipelines/<id>/analyze.txt`, `generate.txt`, `review.txt`, `final.json`, `stages.json`; lỗi nằm trong `error.txt`. SVG dùng ID `video-<job-id>`. Lỗi chỉ rõ ANALYZE/GENERATE/REVIEW. Các artifact được kiểm tra không chứa key trước khi ghi nhưng có thể chứa đề bài riêng tư. Input và config Cline có key được đặt trong thư mục riêng, quyền truy cập bị giới hạn và được xóa sau mỗi request. Không chia sẻ `.lab-runtime`.

Với ngữ cảnh dài, worker Cline đặt tác vụ trong `AGENTS.md` của thư mục job riêng để Cline tự nạp context; các công cụ file/shell vẫn bị tắt. Đã kiểm tra đường này bằng API giả lập cục bộ với hơn 60.000 ký tự, không gọi nhà cung cấp thật. Giới hạn context của model vẫn áp dụng. Input, cấu hình và thư mục job tạm có key/prompt được xóa khi tác vụ kết thúc. Kiểm tra SVG/Three.js bằng code không chứng minh mọi nội dung đều đúng vật lí; bước REVIEW bổ sung kiểm tra AI nhưng giáo viên vẫn cần xem lại video.


## Ngân sách output và reasoning

Adapter Responses/chat trực tiếp không còn ép ANALYZE xuống4096 token. Với ANALYZE có thinking/effort (hoặc DeepSeek mặc định thinking), trần mặc định32768; trường hợp còn lại16384. GENERATE/REVIEW giữ16384. Đây là trần dùng chung reasoning và output, không phải số token bắt buộc tiêu thụ. Bản JSON phân tích được yêu cầu ngắn, tối đa3000 ký tự để giảm input các bước sau.

Có thể đặt riêng `ANALYZE_MAX_OUTPUT_TOKENS`, `GENERATE_MAX_OUTPUT_TOKENS`, `REVIEW_MAX_OUTPUT_TOKENS` (1024–65536) trong `.env`, rồi restart server; không bắt buộc điền. Cline adapter chưa hỗ trợ override này và sẽ báo rõ nếu đặt. Model/key/effort không bị tự đổi. Không tự retry khi hết token, không dùng JSON thiếu. Lỗi ghi `reason`, `budget`, `output`, `reasoning` nếu provider trả thống kê. Các giá trị absent hiện `unreported`, không đoán số liệu.
