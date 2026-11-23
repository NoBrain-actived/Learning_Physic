# Physics Studio Rust

Ứng dụng web tiếng Việt biến đề vật lí thành phân tích có thể kiểm chứng và cảnh 3D chạy bằng Three.js. Rust/Axum giữ API key ở máy chủ, gọi endpoint tương thích OpenAI, kiểm tra JSON rồi mới chuyển cảnh tới trình duyệt.

Blender và Spline không bắt buộc. Cảnh mẫu hoạt động ngay cả khi chưa có API key.

## Yêu cầu

- Rust stable (đã cài qua rustup)
- Node.js 22+
- Chrome, Edge hoặc Firefox mới

## Chạy nhanh

Trong PowerShell:

```powershell
cd D:\physics-studio-rust
.\scripts\start.ps1
```

Mở <http://127.0.0.1:3000>. Script dùng trực tiếp Qwen3 4B và llama.cpp đã có trong iContent, sau đó build và chạy Physics Studio. Không sao chép model và không cần API key.

Mặc định iContent được tìm tại `D:\Youtube\Tools\iContent-0.6.1\iContent`. Nếu bạn chuyển thư mục, đặt biến môi trường trước khi chạy:

```powershell
$env:ICONTENT_ROOT = 'D:\duong-dan-moi\iContent'
.\scripts\start.ps1
```

Qwen dùng cổng `11435`, context 8192 và có thể mất 20–40 giây để nạp lần đầu. Model chiếm phần lớn VRAM 4 GB khi Physics Studio đang chạy; đóng cửa sổ hoặc nhấn `Ctrl+C` để script trả tài nguyên. Có thể đổi cổng bằng `-AiPort 11436`.

## Dùng AI cloud thay cho local

Sao chép `.env.example` thành `.env` và điền:

```dotenv
AI_API_KEY=...
AI_BASE_URL=https://api.openai.com/v1
AI_MODEL=gpt-4o-mini
AI_TIMEOUT_SECONDS=180
AI_STRICT_JSON_SCHEMA=false
PORT=3000
```

Sau khi điền `.env`, chạy script cloud để cài dependency, tạo `web/dist`, build Rust và khởi động ứng dụng:

```powershell
.\scripts\start-cloud.ps1
```

Endpoint phải hỗ trợ `POST /chat/completions` và `response_format: {"type":"json_object"}`. `AI_STRICT_JSON_SCHEMA=true` chỉ nên bật cho provider hỗ trợ JSON Schema như llama.cpp. `AI_REDACT_API_KEY=true` giữ cơ chế chống phản chiếu khóa cho cloud; launcher local tự tắt riêng kiểm tra này vì chuỗi `local` không phải bí mật. Không có khóa, giao diện vẫn tải cảnh mẫu tại `/api/demo`. Nếu provider lỗi hoặc JSON không hợp lệ, server trả lỗi thật và không thay thế bằng cảnh mẫu.

## Phát triển

Chạy backend:

```powershell
cargo run
```

Chạy frontend ở terminal khác:

```powershell
npm --prefix web run dev
```

Vite chạy tại <http://127.0.0.1:5173> và proxy `/api` sang Rust.

## Kiểm thử

```powershell
cargo test
npm --prefix web test
npm --prefix web run build
```

Rust kiểm tra contract JSON, giới hạn cảnh, quỹ đạo, API, redaction và static files. Vitest kiểm tra công thức chuyển động tương ứng cùng quyền sở hữu kết quả request.

## Khả năng hiện tại

- Primitive 3D: sphere, box, cylinder, line, polyline và text.
- Motion: static, ballistic, harmonic và keyframes.
- Play, pause, tua, tốc độ 0.5×–2×.
- Xuất PNG và ghi WebM trong trình duyệt.
- Responsive, hỗ trợ bàn phím và reduced motion.

Đây là MVP minh họa, không phải bộ giải vật lí tổng quát. AI có thể hiểu sai đề; người dùng cần kiểm tra dữ kiện và phép tính được hiển thị.

