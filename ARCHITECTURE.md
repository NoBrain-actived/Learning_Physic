# Physics Studio Lab — kiến trúc và kỹ thuật đã triển khai

Phạm vi: `D:\physics-studio-xingchi-lab`. Dự án gốc `D:\physics-studio-rust` được giữ riêng. Đây là tài liệu kỹ thuật hiện hành; lịch sử công việc ở [PROCESS.md](PROCESS.md), hướng dẫn tính năng ở [APP-NOTES.md](APP-NOTES.md).

## Từ đề bài đến cảnh

1. Web gửi đề, provider và lựa chọn `use3d` / `interactive` đến Rust/Axum.
2. Pipeline hiện có ba slot độc lập: **ANALYZE → GENERATE → REVIEW**. URL, model, key và reasoning effort do `.env` của lab cấu hình. Hỗ trợ adapter Responses, Chat Completions và adapter Cline/Responses riêng cho Xingchi. Không dùng cấu hình Codex toàn máy làm cấu hình app.
3. ANALYZE giao bản phân tích ngắn; GENERATE tạo JSON khai báo cảnh; REVIEW duyệt hoặc thay thế project. Validator local kiểm tra lại kết quả cuối, kể cả khi reviewer chấp thuận.
4. Cảnh 2D dùng Three.js primitives. Khi chọn Blender 3D, backend dựng GLB qua MCP rồi Three.js tải bằng GLTFLoader. Luồng SVG/GSAP vẫn là trang video riêng, không tự trở thành thí nghiệm vật lí.
5. Cảnh được kiểm tra và lưu vào thư viện project. Cache phân biệt cấu hình/provider, 2D/3D và yêu cầu tương tác. Cache `simulation:null` không được dùng cho yêu cầu tương tác; cache tương tác hợp lệ vẫn tiết kiệm request. Nút chuyển từ animation sang tương tác gửi `force:true` cho lần chuyển đổi.

Preflight hẹp nhận biết yêu cầu phản ứng baking soda/NaHCO3 với giấm/CH3COOH, trả HTTP422 trước gọi AI/Blender vì chưa có bộ giải hóa học. Đây không phải bộ phân loại mọi môn học: nhắc một cốc giấm đang trượt không đủ để chặn. Nếu model trả simulation:null ở các trường hợp khác, lỗi hiển thị lý do warnings thay vì chỉ nói thiếu body. Không tự chuyển sang minh họa hoặc giả phản ứng bằng vật rắn.

Không có cơ chế tự retry AI khi hết token hoặc project sai. Khởi động lại server sau khi đổi cấu hình hoặc binary backend; Ctrl+F5 chỉ nạp lại frontend.

## Ngân sách token và chẩn đoán API

- Adapter trực tiếp: ANALYZE có trần mặc định 32768 khi thinking, 16384 khi không; GENERATE/REVIEW 16384. Trần không phải lượng token bắt buộc tiêu thụ.
- Có optional `*_MAX_OUTPUT_TOKENS` từ1024 đến65536; adapter Cline chưa nhận override này. Model/key/effort không tự thay đổi.
- Prompt ANALYZE yêu cầu JSON ngắn, tối đa3000 ký tự, nhằm giảm input lặp lại ở các bước sau.
- Responses `incomplete` / Chat `finish_reason:length` bị từ chối. Lỗi hiển thị reason, budget và số output/reasoning nếu provider báo; không giả số liệu khi thiếu.
- Artifact pipeline nằm trong `.lab-runtime/pipelines`. Không in key, nội dung reasoning hoặc toàn bộ `.env` vào báo cáo chẩn đoán. Dùng số liệu usage để phân biệt trần cấu hình và token thực tế.

Chi tiết: [README-API-SLOTS.md](README-API-SLOTS.md).

## SimulationSpec và ranh giới trách nhiệm AI

`src/simulation.rs` nhận đồ thị thành phần có schema đóng, không thực thi code/công thức/tool do model sinh. Đồ thị gồm đại lượng SI có nguồn, bodies, gravity, constant forces và rope/spring/spherical/revolute joints.

- `given` phải trích đúng đề gốc, số và chuyển đổi đơn vị phải khớp bằng code; kiểm tra lại sau review và save/open project.
- Đại lượng tự chọn phải là `assumption`, có lý do. Giao diện hiển thị nguồn, giả định và collider proxy trước khi bắt đầu.
- Kiểm ID, tham chiếu, đơn vị, phạm vi số, hình học và loại collider. Không nhận component ngoài danh sách hay JSON thiếu.
- Yêu cầu tương tác phải có ít nhất một dynamic body cho phép tương tác. `simulation:null` không được báo thành thí nghiệm thành công.
- Kiểm dữ kiện không chứng minh AI hiểu đúng toàn bộ đề, dựng đúng hình hay giải đúng mọi phương trình. Giáo viên vẫn phải kiểm tra mô hình. Thủy tĩnh hộp trong nước đứng yên đã có module riêng. Những miền như dòng chảy chất lỏng, điện, quang học chưa có bộ giải tương ứng; không giả chúng bằng quỹ đạo cứng.

Giới hạn hiện tại:64 đại lượng,32 body/force/joint mỗi loại ở validator. Body của graph dùng scene motion static; runtime sở hữu quỹ đạo của chúng. Nét mặt đất chỉ là hình minh họa; muốn có tiếp xúc phải có body sàn.

## Vật lí và điều khiển tại trình duyệt

`web/src/simulation-runtime.ts` dùng **Rapier 0.19.3**, tải trễ khi bắt đầu thí nghiệm. Bước thời gian cố định1/120s; 2D khóa tịnh tiến Z và quay X/Y. Three.js hiển thị trạng thái position/quaternion từ solver thay cho animation của graph bodies.

- Vật động: giữ/kéo riêng vật; thả đặt vận tốc về0 theo thao tác thí nghiệm hiện có. Các vật khác tiếp tục chạy.
- Mặt đỡ khai báo fixed và có collider: chỉ chuyển sang position-based kinematic khi người dùng thao tác. Kéo để di chuyển, Shift+kéo ngang để xoay Z; bảng điều khiển có vị trí XYZ/metres và Euler XYZ/degrees, 2D chỉ quay Z.
- Mặt đỡ đi tối đa2m/s, xoay tối đa60°/s. Dùng next-kinematic pose từng step, không teleport mặt đỡ hoặc đặt lại vận tốc hộp để ép đổi chiều. Tiếp xúc, quán tính và ma sát quyết định kết quả.
- Đổi mass/force/gravity giữ trạng thái đang có; sửa velocity áp dụng ngay. Contact friction/restitution dùng quy tắc kết hợp trung bình; khi đề cho hệ số cặp tiếp xúc, dùng cùng tham chiếu trên hai vật.
- Event log theo tick lưu thay đổi tham số, giữ/thả và target pose. Seek/replay khôi phục có xác định; chỉnh tại thời điểm trước bỏ lịch sử tương lai. Reset trả mô hình gốc. Lịch sử chỉ trong phiên, không được tự ghi thành dữ kiện đề.
- Thí nghiệm không tự lặp tại thời lượng video gốc; UI mở đến ít nhất60s. Runtime có giới hạn an toàn600s. Xuất WebM phát lại lịch sử đến thời điểm đang xem, tối thiểu bằng duration cảnh gốc.

Mọi thao tác trên chạy local, không gọi AI hay Blender/MCP. Nghiệm số có sai số; xoay dốc có thể khiến hộp mất tiếp xúc hoặc rơi, không bắt buộc trượt ngược. Chưa hỗ trợ lực/công thức tùy ý, vật mềm, sóng/dòng chảy chất lỏng, initial angular velocity hoặc tham số hóa kích thước hình học.

## Thủy tĩnh: box trong reservoir đứng yên

`web/src/buoyancy.ts` cắt polyhedron box đã quay theo6 mặt AABB của reservoir, tạo mặt cắt kín rồi cộng tetrahedra có dấu để tính Vchìm và centroid. Đây là thể tích hình học được tính lại mỗi step, không voxel sampling, không lực nổi hằng. Runtime thêm `ρgV` tại centroid để có mô-men nghiêng, cản tuyến tính theo tỉ lệ ngập và optional angular damping. Reset cả external forces và torques trước bước mới để tránh cộng dồn mô-men sai.

Schema thêm unit kg/m3, body density thay thế mass (không cùng lúc), depth-reference cho body2D, và `fluids` tối đa4 volume tĩnh không chồng lấn. Fluid entity không là rigid body. Target giới hạn simple box; một target một fluid; vật cố định không được di chuyển trong giả thiết reservoir tĩnh. Khối lượng từ density×geometry do code tính, không để model đoán giá trị kg. VI density1.000 kg/m³ được đọc1000 khi đề dùng ngữ cảnh khối lượng riêng; số khối lượng1.000 kg không bị tự đoán theo quy tắc này.

Drag kg/s và angular damping1/s là giả định nếu đề không cho, phải hiển thị và được giáo viên kiểm tra. Không có sóng, displacement mực nước, nước bắn hay moving tank. Dữ liệu cho hướng dẫn chỉ là ρ/material ban đầu; thay tham số thí nghiệm không sửa đáp án đề gốc. UI báo mass, submerged fraction và F_A. Có tests exact volume/centroid box quay, m4.8kg, F80N full immersion, cân bằng60%/48N, density900→90%, density1200 chìm, gravity off, replay/reset và real GLB pointer drag/release. Mẫu versioned `examples/buoyancy-wood.json`; `lab/test-buoyancy-app.mjs` dùng scene đã lưu, không gọi AI.

## Khung quan sát và thao tác giao diện

- Renderer vẽ rectangle 2D / wire box 3D theo `scene.bounds`, kèm đường biên canvas. Đây là guide, không có collider và không thêm tường vật lí vào đề.
- Khi kéo/đặt mặt đỡ, runtime giới hạn theo toàn bộ kích thước vật, gồm rotation và envelope parts; không chỉ clamp tâm. Mục tiêu kéo trên màn hình có margin theo kích thước chiếu của vật, camera có thể lùi khi vật quá lớn để kéo an toàn. Góc khiến vật không vừa vùng quan sát được báo lỗi.
- Vật tự đi ra ngoài do diễn biến vật lí vẫn được solver tính. App tạm dừng thí nghiệm và báo khôi phục; không bounce/teleport vật về trong. Ghi video không bị cơ chế pause giao diện này can thiệp.
- `OrbitControls.enableZoom=false`: wheel trên canvas cuộn trang. Thu/phóng bằng nút −/+; góc gốc khôi phục camera. Orbit kéo chuột vẫn dùng khi không giữ vật.
- Thanh Play/Reset/timeline/tốc độ cố định ở mép dưới viewport, có khoảng đệm trang và bố cục mobile. Canvas có chiều cao giới hạn, không lớn theo chiều dài bảng tham số.

## Blender MCP và vòng đời tài nguyên

Blender ở `D:\Blender_5.3`; profile/socket/runtime được cô lập trong lab. Backend chỉ đưa JSON đã kiểm tra cho Python builder tin cậy, không chạy Python tùy ý từ AI. MCP dùng initialize/list_tools/execute_blender_code; GLB có root `physicsId`, metadata và geometry hash để kiểm asset khớp scene.

Three.js tải GLB theo transaction, kiểm root IDs; hủy kết quả async cũ và dispose geometry/material/texture khi thay cảnh. `RequestGate`, AbortController và task IDs ngăn request cũ ghi đè cảnh mới. Bộ giải WASM được free khi đóng/thay thí nghiệm.

Launcher PowerShell dùng Windows Job Object để Ctrl+C dọn tiến trình con thuộc phiên, gồm Blender auto-owned; không tự kill process lạ khi cổng bị chiếm. Socket MCP/GLB đã lưu không yêu cầu mỗi người dùng cài Blender trên máy: phần dựng thuộc máy chạy backend.

Chi tiết: [README-BLENDER.md](README-BLENDER.md), [README-SIMULATION.md](README-SIMULATION.md).

## Kiểm thử và bằng chứng

- Rust: `cargo test --quiet` — schema/provenance, API/pipeline, cache, truncation/no-retry, geometry, tasks và các luồng cũ.
- Frontend: `npm --prefix web test`, `npm --prefix web run build` — nghiệm giải tích rơi/trượt/lực, contact, joints, controlled supports, replay/reset và whole-body clamp; không thêm tường giả.
- `node lab/test-simulation-app.mjs --record` — ba provider giả trên loopback, Chrome/WASM thật, cache/provenance/controls/WebM; sandbox thư viện riêng, không dùng key trả phí.
- `node lab/test-incline-interaction.mjs` — project GLB mặt phẳng nghiêng thực: giữ/thả, góc, ma sát, gravity, Shift-drag; đối chiếu v3s khoảng9.804m/s với nghiệm9.8038476m/s, không gọi AI.
- `node lab/test-viewport-ux.mjs` — desktop/mobile dock, scroll trên canvas không đổi zoom, zoom bằng nút và khung quan sát; ảnh/báo cáo dưới `.lab-runtime/viewport-ux`.
- Probe ANALYZE thật chỉ chạy khi chủ động chẩn đoán: `lab/probe-analyze-budget.mjs`. Không tự chạy nó như test offline.

Ảnh/video test nằm trong `.lab-runtime`, không phải dữ liệu mẫu đảm bảo đúng cho mọi bài toán. Không commit key hoặc cấu hình bí mật vào tài liệu.
# Phase 2 extension — 2026-11-28

29/11/2026 director revision: fourth writer slot routes both initial story and motion plan through Local/Responses/Chat JSON adapter; no auto fallback. `storyboard.py` adds linked shot contracts; `writer_contract.py` deduplicates schemas; `director-ui.ts` exposes routing and shot edits; `motion-timeline.ts` samples timed poses/opacity and shot camera directly from time. Full storyboard-frame generation uses image slot and first-frame reference. Source facts and rendering code remain server-validated; no AI-generated executable code. See README-DIRECTOR.md for current behavior, cache rules, tests and limits.

2026-11-29: selectable Motion Canvas branch: reviewed story → fixed-slot Qwen plan → validated editable manifest → FLUX backgrounds/foregrounds → CPU U2NETP RGBA cutouts → pinned Motion Canvas3.17.2 scene entry → exact-frame Node/Chrome render → FFmpeg voice mux → existing montage. `motion_assets.py` owns schema/cutout/payload; `motion_pipeline.py` owns cache/orchestration; `motion-preview.ts` is shared by interactive preview and `render/motion.mjs`. No AI code execution. Separate asset-provider choice defaults local; video renders local explicitly. Editorial animation is independent of Phase1's verified rigid-body/hydrostatic solver. Invalid/repeated/still-only plans block export, require explicit correction/replan, never trigger automatic model retries. See README-PHASE2.md.

`src/story.rs` adds independently managed Python jobs and safe media endpoints to the existing Axum origin. `story_worker/core.py` owns contracts/settings/provenance; `models.py` uses installed iContent binaries/weights read-only in independent subprocesses and implements media HTTP adapters; `media.py` builds bounded FFmpeg clip/montage graphs; `worker.py` persists per-stage hashed outputs. No change to Phase1's three-slot .env or model protocol. UI entry `web/story.html` and `web/src/story.ts` serves `/phase2`, `/merge`, `/settings`; shared `shell.ts/css` preserves Phase1 IDs/runtime. See [README-PHASE2.md](README-PHASE2.md) for exact contracts, lifecycle, limitations and commands. Local story video is narrated moving stills, not a new physics solver or local diffusion video model.

