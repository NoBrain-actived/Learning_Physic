# Physics Studio Rust

**Mới: [Thủy tĩnh khối gỗ trong nước](README-SIMULATION.md#khối-gỗ-trong-nước--thủy-tĩnh)** — mẫu [buoyancy-wood.json](examples/buoyancy-wood.json), lực nổi tính theo thể tích chìm, không phải hoạt ảnh/lực hằng.

**Tài liệu kỹ thuật hiện hành: [ARCHITECTURE.md](ARCHITECTURE.md)** — pipeline AI, Blender MCP, Rapier, cache/token, vòng đời tiến trình và kiểm thử.

Tien do va diem tiep tuc: [PROCESS.md](PROCESS.md). So chuc nang hien co: [APP-NOTES.md](APP-NOTES.md).

**Mới: [Blender 5.3 qua MCP](README-BLENDER.md)** — checkbox 3D tùy chọn, model GLB thật, timeline/PNG/WebM trên viewer; không chọn vẫn dùng 2D. Dùng “Mở cảnh mẫu” khi đã tick3D để thử không gọi AI.

> Cấu hình hiện tại của bản lab: [3 API slots](README-API-SLOTS.md). File `.env` mới có 3 slot trống để tự điền; cấu hình cũ đã sao lưu.

> Đây là bản clone thử nghiệm Xingchi/Cline riêng. Hướng dẫn chạy đúng bản này: [README-XINGCHI.md](README-XINGCHI.md). Các hướng dẫn bên dưới được giữ từ dự án gốc.

## Bản lab hiện tại

Trang `/` dùng Three.js và `/api/analyze` để biến đề thành phân tích cùng đặc tả scene JSON. Theo cấu hình, API có thể chạy pipeline ba slot độc lập `ANALYZE → GENERATE → REVIEW`; local provider và Cline/Xingchi cũng có adapter riêng. Key chỉ được dùng ở backend/worker, không gửi xuống trình duyệt. Xem cách chạy đúng branch này tại [README-XINGCHI.md](README-XINGCHI.md) và contract slot tại [README-API-SLOTS.md](README-API-SLOTS.md).

Scene chỉ là **minh họa 2D trên mặt phẳng XY**; chế độ khối nổi không suy ra hình học 3D. Có phát/dừng, tua, tốc độ, lưu PNG và ghi WebM bằng trình duyệt. `/video` là luồng SVG/GSAP riêng để xem trước và xuất MP4; project đã lưu mở bằng `/video?video=<id>`. `/classic` là đường dẫn tương thích tới Three.js.

Các scene sai contract, có tọa độ z khác 0 hoặc vượt bounds bị từ chối thay vì tự sửa âm thầm. Video chỉ chấp nhận SVG/CSS có cấu trúc và animation GSAP theo allowlist; preview sandbox và renderer giới hạn mạng. Đây vẫn là ứng dụng local/lab: validator hình học không chứng minh toàn bộ ngữ nghĩa vật lý, AI có thể sai, và giáo viên cần kiểm tra nội dung. Chưa phù hợp để public như dịch vụ nhiều người dùng; trước đó cần có xác thực/phân quyền, quota, lưu trữ bền vững, cô lập worker và vận hành production.

## Dừng và khởi động lại trên Windows

Luôn khởi động bằng `scripts/start-cloud.ps1` hoặc `scripts/start.ps1`. Launcher quản lý một Windows Job Object cho mỗi phiên, bao gồm backend và các tiến trình con như Qwen, Node, Chrome, FFmpeg. Nhấn **Ctrl+C** hoặc đóng terminal sẽ kết thúc cây tiến trình do phiên đó tạo; không dừng các ứng dụng khác hoặc xóa project/video đã lưu. Chạy trực tiếp file `.exe` hay `cargo run` sẽ không có lớp quản lý này.

Launcher kiểm tra cổng trước khi build. Nếu cổng đã bị chiếm, nó báo cổng và PID thay vì khởi động bản thứ hai. Để dừng một bản chạy nền cũ của đúng dự án này, chạy `powershell -ExecutionPolicy Bypass -File .\scripts\stop.ps1`, rồi mở lại launcher. Không cần kill toàn bộ `node.exe`, Chrome hoặc các AI engine trên máy.

Để khởi động nhanh sau khi đã build: `scripts/start-cloud.ps1 -SkipBuild`. Kiểm thử thu hồi tiến trình: `powershell -ExecutionPolicy Bypass -File tests/process-lifecycle.ps1` hoặc chạy cùng file bằng `pwsh`.

## Thử nghiệm ảnh storyboard bằng AI local iContent

`scripts/local-storyboard.py` là pilot độc lập: gọi text API trong `.env` để viết storyboard 3 cảnh, dùng FLUX.2 klein 4B sẵn trong iContent để vẽ, dùng ảnh đầu làm reference cho hai ảnh sau, rồi tạo project HyperFrames. Không tải/copy model và không thay đổi mã iContent. Chế độ thử dùng Vulkan với ngân sách 1,8 GiB, text encoder và VAE trên CPU để phù hợp GTX 1650 4 GB.

```powershell
& 'D:\Youtube\Tools\iContent-0.6.1\iContent\.venv\Scripts\python.exe' scripts/local-storyboard.py --problem-file render/ship-problem.txt
node scripts/hyperframes-render.mjs video-jobs/local-storyboard-pilot
```

Kết quả nằm trong `video-jobs/local-storyboard-pilot/`: `storyboard.json`, `assets/scene-*.png`, `index.html`, `output.mp4`. Chạy lại sẽ tái sử dụng storyboard và ảnh đã có; dùng `--output video-jobs/ten-moi` cho một thử nghiệm khác. Video này là ảnh minh họa với chuyển cảnh/zoom và nhãn, chưa phải mô phỏng liên tục vật thể theo phương trình. Pilot chưa được nối vào nút tạo video của website.

## Video HTML/SVG + GSAP (HyperFrames)

Giao diện phụ `/video` dùng luồng: nhập đề → AI phân tích và chọn loại cảnh → dựng SVG/CSS + animation GSAP → xem trước → xuất MP4 bằng HyperFrames. Không cần Blender. Giao diện chính Three.js mở tại `/`.

Yêu cầu thêm: Node.js 22+, Chrome và FFmpeg trong PATH. Launcher tự cài dependency tại `render/` (HyperFrames được ghim phiên bản). Chạy `scripts/start-cloud.ps1` để dùng API hoặc `scripts/start.ps1` để dùng đồng thời API/Local. Chỉ chạy một launcher mỗi lần.

1. Mở `http://127.0.0.1:3000/video`.
2. Chọn **Xem mẫu khối gỗ** để kiểm tra preview và render mà không gọi AI.
3. Hoặc chọn nguồn AI, nhập đề rồi bấm **Tạo video bằng AI**.
4. Phát/dừng/tua để kiểm tra hình và nội dung. Bấm **Xuất MP4**, chờ render, rồi **Tải MP4**.

Video hiện là 1280×720, 30fps, không có âm thanh. Mỗi project lưu HTML, JSON và MP4 tại `video-jobs/<id>/`; lỗi render có `render.log` và `render-live.log`. Nút xuất lại tái sử dụng project, không gọi AI lại. Sau khi server khởi động lại, mở URL `/video?video=<id>` để khôi phục project từ JSON đã lưu và tạo lại HTML bằng runtime hiện tại. Job đã khôi phục dùng nhãn nguồn 'Project đã lưu' vì metadata provider cũ chưa được lưu bền vững. File cũ cần dọn thủ công khi không dùng.

Preview chạy trong iframe sandbox, các kết nối mạng của composition bị chặn bằng CSP; GSAP dùng bản cục bộ. Render được xếp hàng một tác vụ mỗi lần, giới hạn 10 phút. Đây là bản chạy local để kiểm chứng; trước khi public thành dịch vụ nhiều người cần bổ sung đăng nhập, quota, lưu job bền vững và worker/container cô lập. Chất lượng khoa học của output AI vẫn cần giáo viên xem lại. Vòng AI tự xem ảnh và sửa cảnh chưa được tự động hóa ở bản này.

Thư viện hiển thị và cache chỉ đọc/kiểm tra tối đa 200 project mới nhất; các project cũ vẫn nằm trên đĩa và mở được bằng ID/URL đã lưu, nhưng có thể không còn được trả từ cache.

Prompt video ở `src/video-prompt.txt`. AI hiện trả JSON gồm `title`, `summary`, `duration`, `storyboard`, `warnings`, `svg`, `css`, `animation`. Host đăng ký timeline HyperFrames; model chỉ viết các tween vào `tl` và không cần sinh code quản lý render.

`render/cargo-ship.json` là mẫu tàu chở hàng được dựng và kiểm tra trực tiếp. Luồng **Tạo video bằng AI** đã dùng mẫu này cho tàu đi thẳng trên biển phẳng với vận tốc đầu/cuối không âm và khoảng thời gian được cho rõ. Model chỉ trích số, đơn vị và câu gốc bằng prompt `src/video-plan-prompt.txt`; Rust đối chiếu từng cặp số–đơn vị với đề, đổi đơn vị, tính gia tốc/quãng đường và tạo easing/nhãn từ dữ kiện mới. Không lấy 18/36/100 từ mẫu khi AI thiếu dữ kiện. Ví dụ 18→36 km/h trong 100 s cho 750 m; 36→54 km/h trong 40 s cho 500 m. Gia tốc bằng 0 hoặc âm cũng được xử lý. Cảnh dựng theo mẫu được ghi rõ trong storyboard/lưu ý.

Nhánh tàu dùng một lần gọi AI. Dạng chưa có mẫu dùng hai lần: phân tích, rồi sinh SVG/GSAP kèm ví dụ hoàn chỉnh để tham khảo nét vẽ/bố cục; chất lượng nhánh này vẫn phụ thuộc model. Các câu hỏi phụ chỉ được tính khi AI trích kèm số/đơn vị và câu gốc. Hiện thư viện cảnh đã kiểm tra chỉ có tàu; ô tô, mặt nghiêng, gỗ nổi và các dạng khác vẫn dùng nhánh SVG tùy chỉnh. Đây không phải hệ thống tự nhìn ảnh và sửa mọi cảnh.

Với các model OpenAI suy luận được nhận diện bởi tên GPT-5/GPT-6/o1/o3/o4, app dùng `max_completion_tokens`, `reasoning_effort=low` và ngân sách 4.096 token cho phân tích, 16.384 token cho sinh cảnh. Giới hạn này bao gồm cả suy luận và nội dung trả về, không chỉ phần SVG/JSON nhìn thấy. DeepSeek/generic vẫn dùng 2.400/10.000 token; local strict dùng 2.400/5.000. Không có vòng retry trả phí tự động. Nếu bị cắt, lỗi ghi rõ bước, số token suy luận, số ký tự nhận được và tên file chẩn đoán.

Mỗi job AI lưu `ai-plan.txt` và `ai-plan-info.json` (finish reason, usage); nhánh SVG lưu thêm `ai-content.txt` và `ai-content-info.json`. `generation-info.json` ghi nhánh dựng và số lần gọi. Dữ kiện sai sẽ báo lỗi, không âm thầm đổi sang video mẫu hay gọi AI lặp vô hạn. SVG SMIL (`animate`, `animateMotion`, `animateTransform`, `set`) bị từ chối vì không tua đồng bộ với GSAP; mọi chuyển động dùng timeline `tl`.

Ứng dụng web tiếng Việt biến đề toán và vật lí thành phân tích có thể kiểm chứng và hình minh họa 2D chạy bằng Three.js. Rust/Axum giữ API key ở máy chủ, gọi endpoint tương thích OpenAI, kiểm tra JSON rồi mới chuyển cảnh tới trình duyệt.

Blender và Spline không bắt buộc. Cảnh mẫu hoạt động ngay cả khi chưa có API key.

## Hướng dẫn lịch sử của project gốc

Các hướng dẫn bên dưới được giữ lại từ upstream tại `D:\physics-studio-rust`; không dùng chúng để khởi động clone Xingchi này. Dùng `scripts/start-pipeline.ps1` và các hướng dẫn ở đầu README.

### Yêu cầu

- Rust stable (đã cài qua rustup)
- Node.js 22+
- Chrome, Edge hoặc Firefox mới

### Chạy nhanh

Trong PowerShell:

```powershell
cd D:\physics-studio-rust
.\scripts\start.ps1
```

Mở <http://127.0.0.1:3000>. Script dùng trực tiếp Qwen3 4B và llama.cpp đã có trong iContent, sau đó build và chạy Physics Studio. Không sao chép model và không cần API key. Nếu `.env` đã có cấu hình cloud, giao diện sẽ hiện đồng thời hai lựa chọn **API · mạnh và nhanh** và **Local · miễn phí**; bạn đổi nguồn ngay trên màn hình mà không cần khởi động lại.

Mặc định iContent được tìm tại `D:\Youtube\Tools\iContent-0.6.1\iContent`. Nếu bạn chuyển thư mục, đặt biến môi trường trước khi chạy:

```powershell
$env:ICONTENT_ROOT = 'D:\duong-dan-moi\iContent'
.\scripts\start.ps1
```

Qwen dùng cổng `11435`, context 8192 và có thể mất 20–40 giây để nạp lần đầu. Model chiếm phần lớn VRAM 4 GB khi Physics Studio đang chạy; đóng cửa sổ hoặc nhấn `Ctrl+C` để script trả tài nguyên. Có thể đổi cổng bằng `-AiPort 11436`.

### Bật thêm AI cloud

Sao chép `.env.example` thành `.env` và điền:

```dotenv
AI_API_KEY=...
AI_BASE_URL=https://api.openai.com/v1
AI_MODEL=gpt-4o-mini
AI_TIMEOUT_SECONDS=180
AI_STRICT_JSON_SCHEMA=false
PORT=3000
```

Sau khi điền `.env`, bạn có hai cách chạy:

```powershell
# Chỉ API cloud
.\scripts\start-cloud.ps1

# API cloud và Qwen local cùng lúc, có nút switch trên giao diện
.\scripts\start.ps1
```

Endpoint phải hỗ trợ `POST /chat/completions` và `response_format: {"type":"json_object"}`. `AI_STRICT_JSON_SCHEMA=true` chỉ nên bật cho provider hỗ trợ JSON Schema như llama.cpp. `AI_REDACT_API_KEY=true` giữ cơ chế chống phản chiếu khóa cho cloud. Launcher local đặt riêng các biến `LOCAL_AI_*`, bật strict schema và tắt kiểm tra phản chiếu cho placeholder `local`; nó không ghi đè cấu hình `AI_*` trong `.env`.

API được chọn mặc định khi khả dụng; nếu không có API thì Local được chọn. Trình duyệt nhớ lựa chọn hợp lệ gần nhất. Một nguồn bị lỗi sẽ trả lỗi rõ ràng và **không** âm thầm chuyển sang nguồn còn lại, nên bạn luôn biết kết quả đến từ đâu. Không có nguồn nào, giao diện vẫn tải cảnh mẫu tại `/api/demo`.

### Phát triển project gốc

Chạy backend:

```powershell
cargo run
```

Chạy frontend ở terminal khác:

```powershell
npm --prefix web run dev
```

Script này build bundle, bật Vite build watcher và chạy Rust trên <http://127.0.0.1:3001>; refresh trang sau khi frontend được build lại.

## Kiểm thử

```powershell
cargo test --all-targets
npm --prefix web test
npm --prefix web run build
node --test lab/*.test.mjs tests/video-validation.test.mjs tests/video-render-guard.test.mjs
```

Rust kiểm tra contract JSON, giới hạn cảnh, quỹ đạo, API, redaction, project và static files. Vitest kiểm tra chuyển động, request ownership, preview channel và recording lifecycle. Node tests kiểm tra worker, SVG/JS allowlist và giới hạn mạng của renderer. Tùy chọn browser smoke test cần đặt `VIDEO_TEST_CHROME` trỏ tới Chrome executable rồi chạy `node --test tests/video-render-smoke.test.mjs`.

## Khả năng hiện tại

- Primitive 2D: point/circle, rectangle, line, polyline và text trên mặt phẳng XY.
- Motion: static, ballistic, harmonic và keyframes.
- Play, pause, tua, tốc độ 0.5×–2×.
- Xuất PNG và ghi WebM trong trình duyệt.
- Responsive, hỗ trợ bàn phím và reduced motion.

Đây là MVP minh họa, không phải bộ giải vật lí tổng quát. AI có thể hiểu sai đề; người dùng cần kiểm tra dữ kiện và phép tính được hiển thị.

# Thí nghiệm tương tác mới

Xem [README-SIMULATION.md](README-SIMULATION.md): checkbox tương tác, kéo giữ vật, đổi tham số, bộ kiểm dữ kiện và hai mẫu chạy không tốn API.

