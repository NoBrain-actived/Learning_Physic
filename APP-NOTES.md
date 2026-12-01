# So chuc nang Physics Studio Xingchi Lab

Cap nhat: 2026-11-27. Tien do thi cong: [PROCESS.md](PROCESS.md).
So nay ghi kha nang thuc te; y tuong va thu nghiem khong duoc danh dau la tinh nang da co.

- Bo sung status tuong tac tren viewport va nut huong dan; canh animation khong co SimulationSpec se giai thich ly do khong keo duoc vat, khong an im lang. Nut bat yeu cau khong tu goi AI.

- Sua fail-closed interactive: model tra simulation:null/khong co dynamic interactive body thi bao loi, khong thay bang animation. Prompt interactive rieng, cache cung kiem kha nang tuong tac. Bai doc3D that da qua browser hold/release/gravity/friction va doi chieu v3s.

- Them dieu khien support: click-drag di chuyen, Shift-drag xoayZ, chon vat va nhap XYZ/gocXYZ. Kinematic cap2m/s60deg/s, contacts quyet dinh chuyen dong, khong reset quán tính. Active timeline>=60s khong loop3s, pose history replay/reset va WebM local. Frontend55 tests + real GLB pointer/rotation pass.

- Khi chuyen canh animation sang tuong tac, frontend gui force:true cho lan chuyen doi, backend bo cache null/thieu body keo duoc. Cache interactive hop le van tiet kiem token. Backend3001 da restart ban moi, regression cache-hit/cache-miss da qua provider gia lap.

- Ket qua simulation:null gio hien ly do provider (vi du phan ung hoa hoc), khong chi bao thieu vat keo. Preflight hep cho phan ung baking soda–giam tra422 truoc goi AI; khong chan chi nhac coc giam chuyen dong. Chua co chemical/full-flow solver; module thuy tinh box moi duoc ghi ben duoi.

## Thuy tinh box (2026-11-27)

- Da co simulation.fluids cho box xoay trong nuoc dung yen; rho*g*Vchim tai centroid, co mo-men; khong force hang/keyframe. Body density tinh mass tu geometry,2D can depth met. Nuoc khong collider, toi da4 reservoir khong chong lap; fixed supports giu dung yen.
- UI mass/%chim/F_A, doi rho/g/can va drag/release local. Can/angle damping tu chon la assumption, khong co song/flow/splash/doi muc nuoc. Mau `examples/buoyancy-wood.json`; real GLB project1795771919775-2.
- Da kiem real browser:60%/48N, full80N, rho900→90%, nhan chim roi tha noi len, zeroAI calls. Chi tiet ky thuat va gioi han trong ARCHITECTURE.md/README-SIMULATION.md.

## Khung nhin va dieu khien (2026-11-27)

- Border canvas + rectangle/wire-box theo scene.bounds; whole-body drag clamp va screen margin. Bien la guide, khong co wall collider gia. Vat tu di ra ngoai thi pause/bao reset; ghi video khong bi pause guard nay.
- Cuon chuot tren canvas cuon trang, khong zoom; dung nut-/+ va reset-view.
- Play/Reset/timeline/speed o dock fixed bottom tren desktop/mobile. Canvas co height gioi han, khong mat transport duoi bang tham so.
- Chi tiet ky thuat chung: [ARCHITECTURE.md](ARCHITECTURE.md). Browser UX regression, real GLB interaction va57 frontend tests da qua.

## Tuong tac SimulationSpec (da kiem tra 2026-11-27)

- Checkbox **Thêm thí nghiệm tương tác · cơ học** o trang Three.js, ket hop duoc Blender 3D. Pipeline 3 slot hien co, khong them request AI; ANALYZE direct adapter cap32768 khi thinking,16384 khi không; có optional MAX_OUTPUT_TOKENS và chẩn đoán incomplete/usage, không auto-retry.
- **Mẫu lực / Mẫu dây** la do thi component khong goi AI. Xac nhan da kiem tra gia dinh truoc khi bat dau; nguon given/assumption va collider proxy hien ro.
- Keo/giu rieng vat, tha ve van toc0; bat/tat trong luc, sua dai luong co san, reset, replay/scrub va ghi WebM chay Rapier local. Do vi tri/van toc SI tren bang. Khong goi AI/MCP khi thao tac.
- Backend kiem schema/refs/units/ranges/provenance sau AI review va save/open. Co test chan given bia du AI reviewer approved. Noi dung ngu nghia, hinh hoc va loi giai van can giao vien xem lai; khong cam ket 0 hallucination.
- Pham vi va gioi han duoc ghi tai [README-SIMULATION.md](README-SIMULATION.md). Chrome that, WebM that, fake API pipeline va 53 frontend tests da qua; khong danh dau chat luong sinh model paid AI la da kiem tra.
Nguon: README, README-API-SLOTS.md va ma nguon hien tai. Cac chuc nang cu
duoi day chua duoc chay lai toan bo trong phien Blender MCP.

## Chuc nang web hien co

| Chuc nang | Vi tri | Trang thai va gioi han |
| --- | --- | --- |
| Nhap de toan/vat li, nhan phan tich va scene JSON | `/`, `/api/analyze` | Co code; tao bang AI can cau hinh provider hop le. |
| Hien thi minh hoa bang Three.js | `/`, `/classic` | 2D mac dinh; checkbox Blender3D dung GLB/MCP that va timeline XYZ. Kieu khoi noi cu van tach ro. |
| Vat the co ban va nhan | `web/src/renderer.ts` | 2D bat z=0; 3D opt-in co dimensions/rotation/parts va GLB physicsId, nhan huong camera. |
| Blender3D MCP | Checkbox o `/`, shortcut `/video` | Preflight truoc AI, model/GLB tu Blender5.3 qua MCP SDK; 2D khong can Blender. |
| Mau tau3D khong goi AI | `/api/blender/demo` | Da chay that Blender/MCP, GLTFLoader, checkbox va timeline tren browser. |
| Sua/import project3D | `/api/blender/build`, project import | Dung lai geometry khong goi AI, geometry hash phat hien asset cu, luu project moi. |
| Chuyen dong va dieu khien thoi gian | `web/src/physics.ts`, UI chinh | Static, ballistic, harmonic, keyframes; phat/dung, tua, toc do. |
| Xuat hinh va quay canvas | UI chinh | PNG va WebM bang trinh duyet; da ghi that WebM3D8s tu model Blender/MCP. |
| Luu va mo project scene | `src/projects.rs` | Luu cuc bo; khong phai luu tru nhieu nguoi dung. |
| Preview video SVG/CSS/GSAP | `/video` | Luong 2D rieng, iframe sandbox va GSAP cuc bo. |
| Render/tai video MP4 | `/api/videos`, `video-jobs/` | HyperFrames, Chrome, FFmpeg; hang doi render, log va gioi han thoi gian. |
| Mo lai video project | `/video?video=<id>` | Khoi phuc tu du lieu da luu; render lai khong can goi AI lai. |
| Pipeline ba API slot | `src/pipeline.rs` | ANALYZE -> GENERATE -> REVIEW; URL/model/key rieng cho tung slot. |
| Ket noi nhieu kieu API | Pipeline/backend | Responses, Chat Completions va Cline Responses cho Xingchi. |
| Bao cau hinh thieu va loi tung buoc | API/UI | Khong tu lay key backup; loi stage duoc ghi vao artifact pipeline. |
| Loi HTTP cua provider | Pipeline | Doc messageJSON cua API, gioihan800ky tu, loc keyca3slot truocUI/artifact; ResponsesJSONmode co markerJSON tronginput. |
| Kiem tra du lieu canh va video | `src/scene.rs`, `src/video/validation.rs` | Kiem tra contract, bounds, allowlist; khong chung minh toan bo vat li. |
| Quan ly cay tien trinh tren Windows | `scripts/ProcessLifecycle.psm1` | Launcher dung Job Object; dung phien khong kill ung dung khac. |

## Cong cu va thu nghiem rieng

| Thanh phan | Trang thai |
| --- | --- |
| Storyboard bang AI local iContent | Script pilot doc lap; chua noi vao nut tao video. |
| Blender 5.3.0 | Da xac minh executable va xuat GLB thuc te tai `D:\Blender_5.3\blender.exe`. |
| Runtime MCP for Blender 2.3.1 | Da kiem tra initialize/list_tools/execute_blender_code qua SDK1.29, safe mode; profile marker bat buoc. |
| Launcher va profile Blender rieng | Da xac minh auto-start khi can va Ctrl+C dọn cong app/MCP cua phien; loopback9877, profile rieng. |

## Huong 3D da thong nhat

- AI phan tich vat the, thong so, quan he va mo hinh vat li tu de bai.
- Blender qua MCP tao/sua hinh hoc va chuan bi model theo de.
- Viewer web hien thi canh 3D tuong tac; bo tinh cua app dieu khien chuyen dong.
- Model can thong tin kich thuoc, don vi, diem gan, truc quay va dinh danh bo phan.
- Kiem tra hinh anh bo sung cho kiem tra so lieu; khong thay the bo kiem chung vat li.

## Chua co trong app

- Arbitrary mesh/CAD va solver rang buoc3D tong quat; hien co primitive/model parts, motionXYZ, cameraOrbit va distance tinh.
- Vong AI tu nhin anh, sua canh va gioi han ngan sach cho Blender.
- Bo giai va cham/day/chat long tong quat, hoac bao dam dung moi dang bai vat li.
- Xuat MP4 tu canh Blender/Three.js 3D theo pipeline moi (hien co PNG/WebM trong viewer).

## Cach cap nhat

- Them chuc nang sau khi da co code; ghi ro phan nao da kiem thu thuc te.
- Thu nghiem MCP cuc bo phai tach ro voi tao canh bang AI trong app.
- Ghi loi va buoc tiep theo vao PROCESS.md ngay khi phat hien.
- Khong ghi API key hoac noi dung de bai rieng tu vao hai file nay.
# Phase 2 Story Studio — 2026-11-28

29/11/2026: writer configurable riêng (Local/API Responses/Chat, URL/key/model/reasoning/budget/story guidance), dùng cho script và timeline. Storyboard nối ID cảnh + mục tiêu/hành động/camera; UI chỉnh shot, chủ động viết lại, vẽ khung tham chiếu. Motion Canvas thêm keyframes/opacity/camera/parallax, giữ source/number guards và không tự retry. Đổi visualBible invalidates cutouts, đổi camera giữ tranh/giọng; bí mật header/key che ở backend. README-DIRECTOR.md là hướng dẫn mới. Chưa có kiểm chứng paid request/creative quality của model do người dùng chọn; fixture chỉ kiểm kĩ thuật.

29/11/2026: thêm renderer Motion Canvas3.17.2 độc lập cho Phase2, default local FLUX asset + U2NETP CPU cutout. Kế hoạch JSON cache từ Qwen; scene dùng chung background/object/character; chỉnh transform không gọi lại model. Preview/play/reset/seek và H264/AAC export frame-exact dùng cùng runtime. API ảnh chỉ chạy khi chọn nguồn API; slot video không dùng trong renderer này. Chưa rig/lip-sync/solver vật lí. Kĩ thuật, kiểm thử và giới hạn: README-PHASE2.md mục Motion Canvas. Phase1 và `.env` không đổi.

Tài liệu thao tác/kĩ thuật: [README-PHASE2.md](README-PHASE2.md). Sidebar/UI theo iContent; Phase1 runtime và .env độc lập. Phase2 kể câu chuyện có nhân vật đặt câu hỏi, không đổi video minh họa thành mô phỏng đã kiểm chứng. Local=Qwen3/FLUX/VieNeu/FFmpeg; video local là ảnh chuyển động có giọng/phụ đề, không diffusion/lip-sync. API media có ba slot riêng, adapter giao thức cụ thể và không tự retry/fallback. Key không vào browser storage. Ghép video dùng FFmpeg, cắt/tốc độ/volume/fit/chuyển cảnh/reorder/preview/upload. Strict source/number guard không thay thế giáo viên duyệt.

