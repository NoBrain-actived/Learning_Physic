# Blender 5.3 qua MCP

Làm việc trong `D:\physics-studio-xingchi-lab`. Không thay đổi dự án gốc, key ba slot, profile Blender mặc định hay cấu hình MCP toàn máy.

## Sử dụng

```powershell
powershell -ExecutionPolicy Bypass -File D:\physics-studio-xingchi-lab\scripts\start-pipeline.ps1 -SkipBuild
```

Mở `http://127.0.0.1:3001`. Checkbox **Sử dụng 3D · Blender MCP** mặc định bỏ chọn:

- Không chọn: giữ luồng 2D và validator mặt phẳng hiện có.
- Chọn rồi **Mở cảnh mẫu**: dựng tàu container trong Blender thật qua MCP, không gọi AI.
- Chọn rồi **Phân tích và dựng cảnh**: pipeline ANALYZE → GENERATE → REVIEW trả scene 3D; backend kiểm tra rồi gọi MCP dựng GLB. Trước khi gọi AI, backend kiểm tra/kết nối Blender. Hiện chế độ này dùng nguồn API với pipeline ba slot.
- Trang `/video` có checkbox mở viewer Blender, giữ đề đã nhập; không tự gọi AI khi chuyển trang. Nút tấm nổi SVG cũ vẫn chỉ là cách xem SVG, không phải model Blender.

Blender được khởi động riêng khi cần, từ `D:\Blender_5.3\blender.exe`, với factory startup và profile trong `.lab-runtime/blender-profile`. Add-on không hỗ trợ `--background`; app dùng một phiên GUI riêng được ẩn. Cầu nối chỉ nghe `127.0.0.1:9877`. Không can thiệp phiên Blender khác; marker profile phải là đường dẫn tuyệt đối đúng lab. Nếu cổng đang do phiên khác giữ, app báo lỗi thay vì sửa/đóng phiên đó.

Đã kiểm tra Ctrl+C qua launcher dọn cả app và Blender do app tự mở. Phiên Blender đã mở thủ công trước đó không bị xem là tiến trình con cần đóng. Muốn chạy cầu nối riêng để chẩn đoán: `scripts/start-blender.ps1`; status qua `.lab-runtime/blender-mcp-source/.venv/Scripts/python.exe scripts/blender_mcp_worker.py status`.

## Hình học và video

Three.js tải GLB do Blender xuất, gắn các root có `physicsId` vào phương trình chuyển động của app. Có xoay camera, zoom, tua timeline, PNG và ghi WebM. Hình học Blender không phải render ảnh/video AI. Mỗi entity có kích thước XYZ, vị trí, góc Euler XYZ, tốc độ quay và motion. Model phức tạp ghép tối đa64 parts từ box/sphere/cylinder/cone/torus; toàn scene tối đa512 bộ phận. +Y hướng lên, đơn vị SI; chuyển đổi tọa độ Blender được thực hiện trong worker trước khi xuất glTF +Y-up.

Phần chỉnh JSON có thể dựng lại geometry Blender và lưu project mới mà không gọi lại AI. Thay đổi hình học làm đổi geometry hash, giúp phát hiện GLB cũ không còn khớp. Cache 3D và 2D tách biệt. Project GLB bị thiếu không tự phát sinh lần gọi AI thay thế.

Hiện hỗ trợ các motion static/ballistic/harmonic/keyframes trong XYZ, quay đều, composite geometry và distance tĩnh. Dừng tại mặt đất chỉ hỗ trợ primitive không xoay. Không có solver tổng quát cho va chạm, chất lỏng, dây/khớp hoặc kiểm chứng mọi bài vật lí; Blender không tự bảo đảm model AI phân tích đúng. 3D xuất WebM qua viewer; MP4 của trang SVG vẫn là luồng 2D cũ.

## Runtime và artifact

Nguồn `ahujasid/mcp-for-blender` đã ghim commit `a5a8acf2c6ae44a73670e0caf34663f16456d645`, package2.3.1/MCP SDK1.29.0, Python3.11 trong `.lab-runtime/blender-mcp-source/.venv`. Add-on cần thêm `requests==2.32.5`, đã cài riêng trong runtime này. Khi cài lại: `uv sync --frozen --no-dev --python 3.11` ở thư mục source rồi `uv pip install --python .venv/Scripts/python.exe requests==2.32.5`.

Không tải tài nguyên trả phí/asset ngoài; tắt telemetry và tự cập nhật của cầu nối. Builder nhận JSON đã kiểm tra, sinh Python từ template tin cậy và gọi MCP `initialize`, `list_tools`, `execute_blender_code` ở safe mode. Không nhận Python tùy ý từ AI hoặc mở thêm tool Cline.

`/.lab-runtime/blender-jobs/<id>/` chứa response JSON, scene.glb, manifest và lỗi nếu có. GLB được phục vụ qua `/api/blender/models/<id>`; không có route tải tùy ý file trên ổ đĩa. Dữ liệu đề bài nằm cục bộ trong artifact, không chia sẻ thư mục runtime.

Kiểm tra: `cargo test`, `npm --prefix web test`, Python `tests/blender_worker_test.py`. `node lab/test-blender-app.mjs --record` dùng API giả lập loopback nhưng Blender/MCP thật để kiểm tra ba slot, GLB, checkbox, timeline, giữ2D và WebM. Script này không gọi API trả phí.
