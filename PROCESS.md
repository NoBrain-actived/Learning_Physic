# Tien do Physics Studio Xingchi Lab

Cap nhat: 2026-11-29. Day la diem doc dau tien khi tiep tuc du an.
Cap nhat file nay sau moi buoc hoan thanh, lan kiem thu hoac blocker; khong
ghi key, prompt rieng tu hay ket qua chua duoc xac minh.

## Moi nhat: API400 va visual system prompt (2026-11-29)

- User config ca image/video model=gpt-6.2-astra, URL api.openai.com/v1. Catalog GET200 co model nay va GPT Image, khong thay Sora. Bug cu gui mainline model vao Images/Videos va an detail loi. Da them Auto/Images/Responses; Astra dung Responses image_generation voi underlying imageModel editable (default gpt-image-1-mini), quality low, store=false, reasoning low cho GPT5/6. Direct GPT Image bo qua chi phi mainline. Image reference: Responses input_image, Images edits multipart. Khong tu fallback/retry paid calls.
- Video Auto dung JSON voi OpenAI (input_reference.image_url), multipart gateway tuy chon. Astra khong phai model Videos: preflight chan truoc khi generateall tao anh; khong tu doi slot cua user sang Local hoac Sora. User can chon Local/render FFmpeg hoac model video hop le va quyen truy cap. Catalog khong tu chung minh duoc quyen tao video.
- Nut check_models chi GET catalog, khong sinh noi dung; giu key backend/masked. LoiAPI hien slot + status + code/param/message da redact key/URL. Rustallowlist moi da deploy managed3001.
- System prompt per-project o composer, default dung nguyen style hand-drawn comic cua user trong story_worker/visual-style.txt. Truyen vao writer, local image, API image instructions/prompt va API video. Bo paper-cut ep cung. Save style khong call writer, invalidate image/video va exports, giu voice. Legacy project hien notice can save default moi. Cache planHash co style. Khong sua .env/keys/model/URL cua user.
-22 Python tests pass, frontendbuild va realChrome style default/save/reload/reset/voice preservation/mobile,3slot modelchecks pass. Test fixtures doc lap; da sua test_worker de khong doc liveAPIconfig cho mock tests. Old RED diagnostic hit invalid legacy Images request400, khong tra media; sau do test protocol qua mock va read-only checks.
- Live smoke chi1 anh, qualitylow, Astra+gpt-image-1-mini Responses: thanh cong1024x1024/1496655bytes/23.82s. Evidence `.lab-runtime/style-api-qa/live-image-check.json`, `comic-api-smoke.png`, browser `verification.json`. Khong test native paid video. Fixture QA style archived, originalsample project hash unchanged.

## Phase 2 Story Studio (2026-11-28)

- User yeu cau UI theo iContent, sidebar tach Phase1/Phase2/ghep/config va pipeline cau chuyen30s. Module moi `src/story.rs`, `story_worker/`, `web/src/story.ts`, shared shell; xem `README-PHASE2.md` va `docs/superpowers/plans/2026-11-28-phase2-story-studio.md`.
- Model/runtime doc tu iContent, khong sua iContent/original/.env Phase1: Qwen3 local bien kich, FLUX Klein storyboard, VieNeu v3 Turbo ONNX CPU, FFmpeg narrated Ken Burns. Native diffusion video local khong duoc tim thay; khong goi anh chuyen dong la native AI video/lip-sync.
- 3 slot media Local/API doc lap luu `.phase2-settings.json`, key backend-only/masked/blank preserves/explicit clear. Adapter Images/Speech/Videos co wire contract ro, khong hua URL/model/key chay voi moi vendor. Khong paid calls trong dev.
- JSON decoding enum source quotes + strict contract/numeric guard; structurally safe rejected draft cho sua nhung khong duoc render. Khong tu retry AI, khong run model code. Teacher review van can thiet; khong claim chung minh toan bo physics/nghia.
- Ghép: upload/probe video, selected clips/reorder/trim/speed/volume, fit blur/black/crop,7 transitions, per-clip preview va finalMP4preview/export. Caches stage hash, generated media own project folders, worker cancellation/process tree.
- Kiem thu da chay:105 Rust tests,62 frontend tests,16 Python tests (gom FFmpeg that va mock HTTP media adapters) pass. Chrome story/settings/merge/upload/numericguard/mobile va Phase1PlayReset pass zeroexternalrequests. Evidence `.lab-runtime/story-browser/`.
- Localfull da pass: project1795813452427-41caa7c5 / Chuyến tàu tăng tốc;5anhFLUX+5voiceVieNeu+5clip+film30.000s H264/AAC1280x720. File cuoi film-fea8e8ded39eb9de2afe3890.mp4. Kich ban co editorial correction tieu de va loi canh3; khong them du kien/loi giai. `lab/test-story-final.mjs` da kiem tra auto-assembly tu app, cacheanhkhongdoi, playback/mobile/noJSerrors; evidence `.lab-runtime/story-final/verification.json`. Khong claim fullsemantic validation/lip-sync.

## Thuy tinh khoi go trong nuoc (2026-11-27)

- User bao loi REVIEW cho Archimedes. Da them module thuy tinh box thay vi chi sua thong bao/ep force hang. Khong co full fluid dynamics: nuoc dung yen, muc nuoc/binh co dinh, khong song/splash/current.
- `buoyancy.ts`: clip polyhedron box da quay theo6 mat reservoirAABB, signed tetrahedra tinh Vchim + centroid; force rho*g*V tai centroid, co mo-men. Moi step reset ca external force va torque (tranh cong don torque), dt1/120s. Linear drag theo ti le ngap dung exponential velocity damping on dinh, angular damping optional; cac he so nay la assumption neu de khong cho.
- Schema mo rong `fluids`, unit kg/m3; dynamic body chon mass HOAC density, mass=density*geometry do code tinh. 2D can depth reference met va khoa input kich thuoc;3D dung dimensionsXYZ. Backend check ref/unit/nguon/mass limits/water static non-collider/khong overlap/toi da4 fluid/one fluid per body/targets simple box. Cho bể nước khi graph co fluids, khong dung rigid graph don thuan de gia noi.
- Prompt interactive hien da mo ta hydrostatic module, khong con tu choi tat ca Archimedes. Nguon VI density1.000 kg/m³ voi ngu canh khoi luong rieng duoc doi1000; ambiguous mass notation cu van bi tu choi. Khong thay .env/model/key/effort, khong goi paid AI trong phien nay; generated AI graph moi chua danh gia bang paid API, pipeline contract duoc test fake providers.
- UI nuoc transparent + surface line, chi cho drag wood va doi rho/g/drag; fixed supports khong di chuyen trong mo hinh reservoir tinh. UI hien mass/%Vchim/F_A, checkbox phan anh scene da co graph. Canh bao vat co the nghieng:60%V khong tu dong la12cm height.
- Mau reviewable `examples/buoyancy-wood.json`, project3D/Blender that1795771919775-2 (asset1795771914179-1), khong thay project cu. Da test mouse nhan chim/release, equilibrium60%/48N, fully submerged80N, rho900→90%, gravityoff/reset. Density1200 sink va invalid high-density edit atomic duoc test local.
- 103 Rust tests pass;62 frontend tests pass; build Rust release/frontend pass. Real Chrome+GLB/WASM test `lab/test-buoyancy-app.mjs` pass zeroAI/MCP interaction calls. WebM that `.lab-runtime/buoyancy-fix/video-1795772212412/physics-studio.webm`: VP9,1029x702,19.998650s,2388760 bytes. Evidence verification.json/browser.png trong cung thu muc.
- Final regression: real buoyancy, real inclined GLB, desktop/mobile viewport UX va fake pipeline hydrostatic schema/caches/preflight pass. Live project va bundle main-DD-RhRga da verify.
- Da deploy/restart managed server3001 ban contract moi, khong chi doi binary tren dia. README-SIMULATION/ARCHITECTURE/APP-NOTES cap nhat. Ctrl+F5 va mo project1795771919775-2 de test ngay, khong can goi lai AI.

## Moc moi: SimulationSpec tuong tac (2026-11-27)

- Da noi checkbox tuong tac vao pipeline 3 slot hien co; schema dong trong `src/simulation.rs`, prompt rieng `src/simulation-prompt.txt`. Khong sua `.env`, model/key/effort hay project goc.
- Rapier 0.19.3 lazy-load, fixed step 1/120 s; do thi vat/luc/khop thay vi template bai. UI keo/giu/tha, sua tham so, bat/tat trong luc, reset, timeline replay va WebM deu local, khong goi AI/MCP. 2D opt-in cho quay z cua body; 3D cung runtime voi GLB.
- Provenance doi chieu quote/so/doi SI voi de goc; unknown/code/refs/units/ranges bi chan truoc khi hien thi, sau REVIEW va luc save/open. Given sai bi tu choi du reviewer approved=true. Giả định va proxy collider hien ra truoc khi giao vien bat dau.
- Khong hua AI khong bao gio hallucinate: code khong chung minh duoc toan bo ngu nghia/mo hinh/hinh hoc/loi giai. Cac mien chua ho tro can simulation=null+warning; keyword guard khong phai bo hieu de tong quat. Xem `README-SIMULATION.md`.
- ANALYZE direct adapter da bo cap4096: default32768 neu thinking,16384 neu khong; GENERATE/REVIEW16384. Xem moc analyze-budget ben duoi. Khong doi model/effort, khong them slot/call; Cline giu hanh vi cu.
- Da qua Chrome/WASM that: luc+mass, pointer hold/release, day+gravity, 0 AI calls cho tuong tac, fake 3-slot request va provenance rejection. Script `lab/test-simulation-app.mjs --record`; report/screenshot `.lab-runtime/simulation-qa/`.
- Da xuat WebM that tu app: `.lab-runtime/simulation-qa/video-1795751500306/physics-studio.webm`, ffprobe VP9, 1029x1300, 4.986378 s, 74950 bytes. Da chay lai fake pipeline Three.js + SVG (6 request loopback, khong phi).
- Final verification: Rust full suite 96 tests pass, frontend build va 53 tests pass (co doi chieu gia toc mat phang nghieng g=10, goc30, mu0.2). Release build pass. Fake pipeline Three.js/SVG va real-browser SimulationSpec pass; bang tham so dong bo lai gia tri khi seek/replay. Original source/.env khop baseline; port3001 trong sau khi dung process test. Khong tu reset global config (baseline cu co thay doi da biet tu truoc).
- Gioi han: chi rigid body, constant forces, gravity, contacts va rope/spring/spherical/revolute; khong fluid/optics/circuits, expressions, geometry parameter bindings hay initial angular velocity. History chi trong phien, project luu model goc. Chua dung paid AI de danh gia chat luong sinh do thi voi nhieu de that.

## Sua trang thai tuong tac khong ro (2026-11-27)

- Dieu tra project API gan nhat: ca 2D/3D mat phang nghieng khong co SimulationSpec; chi la animation/camera. Checkbox 3D khong tu bat yeu cau simulation. Truoc day bang simulation bi an im lang nen nguoi dung tuong co the keo vat.
- Them status ngay tren viewport: thieu mo hinh / cho bat dau / dang tuong tac; nut bat yeu cau chi chon checkbox, khong goi AI. Bang co spec tu mo de thay buoc kiem tra va Bat dau thi nghiem. Can tao lai project co simulation de co vat li tuong tac, khong tu suy dien vao animation cu.
- Frontend build va real Chrome/WASM test pass; them regression case cho canh khong co spec, nut opt-in khong goi API va status active sau start. Server3001 hien co duoc giu nguyen; chi can reload frontend.

## Sua loi interactive null cho bai mat phang nghieng (2026-11-27)

- Nguoi dung da chon checkbox. Dieu tra `final.json` cua job API that `35904-1795752353112-9`: model tra simulation:null va canh dong hoc; validator cu cho phep null khi co warnings. Ket luan truoc ve checkbox la chua du. Day la loi chap nhan fallback animation cho request interactive.
- Them require_interactive: phai co it nhat mot dynamic interactive body; kiem sau REVIEW, truoc build Blender, o API va cache. Cache animation/null khong duoc tra lam ket qua interactive. Khong tu retry AI.
- Prompt interactive tach khoi video base bang `simulation-scene-prompt.txt`, khong con yeu cau body ballistic/keyframes/giu hinh trong khi solver can motion static. Mo ta contact/friction cho doc; prompt compact va giu nguyen 3 calls/model/keys/effort.
- Regression test null du reviewer approved=true da do truoc va pass sau fix. Full Rust 97 tests pass.
- Da tao ban sao sua cua project that: `1795753506843-15`, title Mat phang nghieng30 tuong tac, Blender asset `1795753504250-14`; giu nguyen project goc. Graph fixed doc + dynamic khoi, m5/g10/mu0.2 dung quote de goc, xoa force arrows dong hoc de khong noi sai khi keo. Khoang cho tiep xuc0.002m va kich thuoc minh hoa duoc khai bao gia dinh.
- Real Chrome + GLB/WASM cua chinh project: v3s=9.804 m/s so voi giai tich9.8038476; hold dung vat, release truot tiep; gravity off v=0; mu0 thi v~4.958 m/s o gan1s. Zero AI calls. Script `lab/test-incline-interaction.mjs`; bang chung `.lab-runtime/incline-fix/verification.json` va browser.png. Khong goi paid AI de tao ban sua nay.
- Build release moi va fake API/browser test (gom simulation:null du reviewer approved) pass. Da deploy binary da verify vao target/release, backup binary cu trong .lab-runtime/incline-fix/server-before-null-fix.exe. Giu nguyen server nguoi dung dang chay de khong cat phien: can stop/start terminal de ap dung prompt/backend moi; link project1795753506843-15 dung duoc ngay tren server hien tai.
- Test simulation-app duoc tach cwd vao sandbox tam de khong lam ran thu vien project that; co test null response va khong tu retry.

## Dieu khien mat do qua contact solver (2026-11-27)

- User da yeu cau trien khai keo/xoay mat phang de khoi phan ung vat li. Khong doi schema/model/key/URL/effort, khong them AI/MCP. Tat ca fixed body co collider duoc dieu khien trong phien thu nghiem, chi promote position-based kinematic khi nguoi dung thao tac; du lieu de goc van giu nguyen.
- Runtime record pose targets, cap nhat tung step1/120s voi max2m/s va60deg/s; khong teleport mat do, khong reset van toc vat dong khi doi goc. Replay/reset phuc hoi ca lenh dieu khien. Click-drag di chuyen, Shift-drag xoay Z; UI chon support va nhap XYZ/metres + Euler XYZ/degrees (2D chiZ).
- Active experiment khong con loop tai3s; mo timeline den it nhat60s. Video ghi toi thoi diem experiment hien tai, toi thieu duration goc. Lich su van chi trong phien.
- Tests: runtime controlled support reverse slide through contacts, inertia unchanged on command, bounded motion, drag/release support, deterministic seek/reset pass. Frontend55 tests pass. Real GLB project1795753506843-15: pose UI, Shift-pointer rotate, reset va time>3s pass, baselinev3s9.804 retained; zeroAI calls. Script `lab/test-incline-interaction.mjs`, screenshot/report `.lab-runtime/incline-fix/`.
- Final browser regression va WebM pass: `.lab-runtime/simulation-qa/video-1795755790628/physics-studio.webm`. Server3001 da xac nhan phuc vu bundle moi, khong restart hay dung process nguoi dung.
- Thay doi chi frontend, build Vite phuc vu ngay tu app3001 hien tai; Ctrl+F5 de load bundle moi. Project can co SimulationSpec; scene animation cu khong duoc tu suy dien. Xem README-SIMULATION.

## Cache khi bat yeu cau tuong tac (2026-11-27)

- Nguoi dung gap cache loop: latest project1795756047170-19 co simulation fingerprint nhung simulation:null. PID35904 van chay binary truoc null/cache fix (started10:56); file release moi tren dia chua duoc nap. Day la loi trien khai thieu restart, khong phai user bo checkbox.
- Frontend nut bat yeu cau va checkbox tuong tac voi canh thieu spec danh dau force:true cho lan chuyen doi; xoa co sau ket qua co spec. Khong tu goi AI khi click nut. Cache interactive hop le van duoc dung khi khong yeu cau tao lai.
- Real browser regression test da fail truoc fix (force undefined), pass sau fix. Offline backend test seed cache null cung fingerprint: khong tra cache cu, goi pipeline moi; request sau dung cache interactive hop le va khong goi them provider. Null output/provenance tests van pass. Test sandbox rieng, khong ghi vao thu vien that.
- Da stop dung PID35904 sau xac minh executable thuoc lab, khoi dong lai `scripts/start-pipeline.ps1 -SkipBuild -Port3001` trong terminal quan ly co the Ctrl+C. Da verify PID moi va frontend main-BZxsZZAy. Khong doi .env/model/key/effort, khong xoa project/cache. Session `.lab-runtime/cache-fix-launcher.json`.
- Real project incline GLB/WASM test tren server moi pass, zeroAI calls. Frontend build pass; frontend suite55 tests da chay lai. Ctrl+F5 de nap bundle moi truoc khi chon bat yeu cau tuong tac va Phan tich.

## ANALYZE bi cat phan hoi (2026-11-27)

- Log 3 job gan nhat PID37704 chi luu loi incomplete chung, khong co reason/usage. Phat hien cap4096 do lan toi uu truoc; .env ANALYZE DeepSeek-v4-pro Responses, effort medium (DeepSeek map sang high). Official Responses docs xac nhan max_output_tokens gom output va reasoning: https://api-docs.deepseek.com/api/create-response/ . Khong ket luan reason chinh xac cua response cu vi chua luu chi tiet.
- Sua default ANALYZE thinking32768 (khac16384), GENERATE/REVIEW giu16384; JSON analysis compact <=3000chars duoc yeu cau. Khong tu doi .env/model/key/effort, khong auto-retry. Them optional *_MAX_OUTPUT_TOKENS1024..65536 cho direct adapters; Cline bao khong ho tro override. Defaultcap chi la tran, khong phai actual billing.
- Loi incomplete gio hien reason/budget/output/reasoning neu provider bao, absent thi unreported; khong print chain-of-thought hay key, khong dung JSON partial. Tests cap/override/usage/no-retry pass; 100 Rust tests pass, fake browser/API suite pass.
- Mot request that rieng ANALYZE, de doc goc: HTTP200/completed, output2194 (reasoning1672), JSON1255chars hop le,33.415s. Khong goi GENERATE/REVIEW. Script lab/probe-analyze-budget.mjs (explicit diagnostic only, khong tu chay trong app), ket qua .lab-runtime/analyze-budget-fix/probe.json.
- Build release verified va da restart server3001 bang managed terminal sau khi xac minh process thuoc lab; backup previous release trong .lab-runtime/analyze-budget-fix/server-before-budget-fix.exe, launch record launch.json. Khong lap lai loi chi doi binary ma de process cu chay.

## Khung quan sat, scroll va transport (2026-11-27)

- User yeu cau4 viec: bien quanh canh/han che drag out, scroll khong zoom, Play/Reset de thay, cap nhat md kem ky thuat.
- Renderer them rectangle2D/wire-box3D theo bounds, overlay border canvas va label noi ro khong phai tuong va cham. Runtime clamp target theo rotated whole-body extents/parts, khong chi tam; next-kinematic pose cung clamp tung step. Ray drag co screen margin theo projection footprint va auto fit khi vat qua lon.
- Khong them collider tuong gia: body roi do vat li van roi; khi ra ngoai bounds thi UI pause+bao reset, khong teleport/bounce. Khong can thiep recording. Rotation target khong vua workspace bao warning va ket thuc thao tac, khong pha runtime.
- OrbitControls.enableZoom=false nen wheel cuon trang. Them nut zoom-/+ va output%; reset-view giu vai tro goc goc. Transport Play/Reset/timeline/speed fixed bottom, co page padding va mobile layout; canvas cao clamp460px..760px theo65vh, khong phinh theo bang tham so.
- Test red truoc fix: whole-body bound chi clamp tam (x2 thay vi1.9); browser Play/Reset mat khoi viewport o page bottom. Sau fix57 frontend tests pass, build pass; browser desktop/mobile dock, wheel-scroll invariance, button zoom, guide pass; real GLB incline interaction/physics baseline pass. ZeroAI calls.
- Final verification:57 frontend tests, real desktop/mobile UX, real GLB incline, fake pipeline/cache va observation-auto-pause pass. WebM `.lab-runtime/simulation-qa/video-1795760590338/physics-studio.webm` da xuat; khong goi paid AI.
- Them `lab/test-viewport-ux.mjs`, anh/report `.lab-runtime/viewport-ux/`. Them [ARCHITECTURE.md](ARCHITECTURE.md) tong hop ky thuat da lam, cap nhat README/APP-NOTES/README-SIMULATION. Thay doi frontend, khong doi env/model/key/backend hay project goc; server3001 doc dist moi, Ctrl+F5.

## Loi REVIEW tuong tac cho phan ung baking soda–giam (2026-11-27)

- Da doc generate/review job that: bai baking soda tac dung giam, ca hai slot deu tra simulation:null va warning ro Rapier khong giai phan ung/dong chat long/bot khi. Khac voi loi missing graph cua bai co hoc truoc: day la mien chua ho tro, khong duoc ep rigid bodies de gia phan ung.
- Sua require_interactive de noi ro warning cua provider khi simulation:null (gioi han do dai), phan biet missing dynamic interactive. Khong chap nhan project kem/null va khong tu retry.
- Them preflight hep cho bai yeu cau phan ung baking soda/NaHCO3 voi giam/CH3COOH: tra HTTP422 voi ly do va huong dan bo checkbox neu chi can minh hoa, truoc ANALYZE/Blender. Khong phai subject classifier tong quat; chi nhac coc giam truot doc khong bi chan.
- Tests red/green cho ly do hoa hoc; preflight co test positive reaction va negative mechanical cup. Simulation9 tests, pipeline12 tests pass. Browser offline test kiem422 va zero calls cho phan ung. Khong goi paid AI trong ban sua nay.
- Final verification:102 Rust tests pass, release build pass, fake browser/API reaction422 zero-calls pass. Da deploy va restart managed server3001, verify live422 truoc AI/MCP; backup/launch record `.lab-runtime/unsupported-reaction-fix`. Khong doi .env/model/key/effort.
- Khong them chemical/fluids solver, khong auto doi mode. Bieu dien hoat anh khi bo tuong tac chi la minh hoa, khong chung minh mo phong hoa hoc dung.

## Pham vi va quyet dinh

- Lam viec tai `D:\physics-studio-xingchi-lab`, nhanh `experiment/xingchi-cline`.
- Giu nguyen du an goc `D:\physics-studio-rust` va cau hinh AI toan may.
- Huong phat trien: AI dung canh bang Blender qua MCP, ung dung web hien thi 3D tuong tac.
- Moc hien tai: da noi Blender MCP vao checkbox 3D, contract/pipeline/viewer; da qua kiem thu toan luong va WebM.
- Nguoi dung yeu cau duy tri file nay va so chuc nang [APP-NOTES.md](APP-NOTES.md).

## Da hoan thanh

- Ket noi MCP that: initialize/list_tools/execute_blender_code voi Blender 5.3.0, SDK 1.29.0, safe mode; xuat GLB co physicsId va root transforms identity.
- Profile Blender rieng, socket 127.0.0.1:9877; khong cai add-on vao profile mac dinh/toan may. Bo sung requests==2.32.5 trong runtime rieng.
- Checkbox 3D mac dinh khong chon; 2D van la luong cu. Trang SVG co checkbox chuyen sang viewer Blender va giu de qua sessionStorage, khong tu goi AI.
- Contract scene.dimension=3d voi dimensions XYZ, rotations, angularVelocity, parts cua model; kiem tra bounds/ID/hash geometry va z motion. Contract 2D van tu choi z khac0 va khong chap nhan scene3D khi chua opt-in.
- Luong ba slot co contract Blender rieng; preflight MCP truoc goi AI. Builder chi nhan geometry declarative da validate, khong chay Python do model tu viet.
- Viewer GLTFLoader gan physicsId vao timeline, labels, orbit camera; cache va project luu metadata Blender rieng, import/sua3D dung lai geometry khong goi AI.
- Them mau tau3D /api/blender/demo khong goi AI. Kiem thu API gia lap3slot + Blender/MCP that + browser: GLB15596bytes, timeline chuyen dong, checkbox, quay ve2D, khong loiJavaScript.
- Da kiem tra khoi dong Blender tu app khi chua co listener va Ctrl+C qua launcher: cong app3002 va MCP9877 deu duoc giai phong.
- Sua loi compile Path trong recent_video_ids cua code moi (nham axum Path voi std::path::Path); khong revert cac thay doi truoc do.

- Doc lai README, contract scene, renderer va pipeline ba API slot.
- Xac nhan app hien gio van gioi han scene o mat phang XY; backend tu choi z khac 0.
- Xac nhan `D:\Blender_5.3\blender.exe` la Blender 5.3.0, build `02f0899d78e3`.
- Xac nhan may co uv 0.11.26 va Python 3.11.9.
- Tai nguon `https://github.com/ahujasid/mcp-for-blender` vao `.lab-runtime/blender-mcp-source`.
- Ghim nguon MCP tai commit `a5a8acf2c6ae44a73670e0caf34663f16456d645`.
- Cai runtime rieng bang `uv sync --frozen --no-dev --python 3.11`: mcp-for-blender 2.3.1, MCP SDK 1.29.0.
- Chay thanh cong lenh `mcp-for-blender --help` trong runtime nay.

## Dang thuc hien

- Khong con buoc code bat buoc trong moc BlenderMCP/checkbox nay; cho giao vien thu de that voi key/model hop le.

## Chua hoan thanh

- Chua goi AI tra phi de sinh de that trong phien nay; cac API duoc gia lap de kiem tra wiring, Blender/MCP va viewer la that.
- Chua co solver va cham/day/chat long tong quat, arbitrary mesh modeling, vong AI nhin anh tu sua hay render MP4 Blender. 3D hien dung geometry to hop primitive va xuat PNG/WebM tren web.

## Luu y ky thuat

- Add-on hien tai tu choi che do Blender background; can phien Blender co cua so.
- Worker Cline van tat tool; worker Blender MCP rieng chi goi trusted builder qua execute_blender_code. Khong bat MCP toan quyen cho model.
- Moi truong, dependency va artifact thu nghiem nam trong `.lab-runtime/`, da duoc Git ignore.
- Worktree co nhieu thay doi tu truoc phien nay; khong reset, ghi de hay tu commit.
- Launcher app hien tai: `powershell -ExecutionPolicy Bypass -File scripts/start-pipeline.ps1 -SkipBuild`.

## Nhat ky

| Ngay | Buoc | Ket qua |
| --- | --- | --- |
| 2026-11-27 | Khoi phuc ngu canh | Da doc tai lieu va doi chieu ma nguon 2D/pipeline. |
| 2026-11-27 | Xac minh Blender | CLI tra Blender 5.3.0. |
| 2026-11-27 | Chuan bi MCP | Da clone, ghi commit va cai dependency theo lockfile. |
| 2026-11-27 | Kiem tra CLI MCP | `--help` thanh cong; chua chung minh ket noi Blender. |
| 2026-11-27 | Them ghi chep | Tao PROCESS.md va APP-NOTES.md theo yeu cau nguoi dung. |
| 2026-11-27 | MCP that | Blender5.3.0, SDK1.29, safe mode, 7 root IDs/10meshes trong export smoke test. |
| 2026-11-27 | Web3D | 3 slot gia lap + MCP that + viewer: GLB15604bytes, checkbox, timelineXYZ, chuyen lai2D va SVG->3D giu de; zeroJSerrors. |
| 2026-11-27 | Video3D | Ghi WebM8s tuviewer thanh cong: `.lab-runtime/blender-qa/record-1795736160937/physics-studio.webm`, 2231935bytes. |
| 2026-11-27 | Lifecycle | Coldstart Blender tu launcher app, Ctrl+C giai phong3002 va9877; cac port QA3001/3002/9877 dang trong. |
| 2026-11-27 | Regression | 87Rust +44frontend +6Python tests pass; Rustrelease/frontend builds pass. |
| 2026-11-27 | Isolation | OriginalHEAD/status/.env khopbaseline; globalCodex hash khacbaseline cu25/11, khong ghi de hay reset. Khong tao MCP config toanmay. |
| 2026-11-27 | Sua Responses400 | OpenAI JSON mode yeu cau chuJSON trong input, khong chi instructions. Them markerJSON vaoinput cua tat ca slotResponses; test tai hien truocfix va passsaufix. JSONnho thu bangGENERATEdangcauhinh traHTTP200/completed. Giu nguyenURL/model/key. LoiAPIJSONhienchitiet co loc keyca3slot. 89Rusttests pass. |

## Buoc tiep theo

2026-11-29 / Motion Canvas: real Qwen first plan repeated character layers; rejected before image generation. Hardened wire schema to fixed slot objects and exact scene keys. Second plan structurally valid but all hold; added still-only export guard, editable rejected drafts and no automatic retry. Real FLUX revealed literal white-canvas background caused by weak planner wording. Demo prompts/motion explicitly edited (lab/edit-motion-demo.py), separately recorded in .lab-runtime/motion-editorial-note.json; do not describe the demo as fully autonomous AI planning. Local raster quality must be visually reviewed; schema is not a semantic/physics proof. Preview/export share deterministic runtime; narration tempo/readiness and stale-preview draft guards fixed after bounded review.

Chay start-pipeline.ps1, tick Su dung3D/BlenderMCP va Mo canh mau de kiem tra khong ton API. Khi cau hinh/so du nha cung cap hop le, thu de giao vien bang pipeline ba slot va xem lai vat li truoc khi giang.

- Hoan tat2026-11-28: build release/frontend pass, managed3001 da restart ban moi, staging/live executable hash khop. `.env` hash giu nguyen8524F404...05E2F; khong sua projectgoc/iContentconfig. Final review2 findings da fix + tests. Loi Windows sharing-lock statefile da reproduce RED va fix bounded atomic-rename retry (chi I/O, khong retry AI); interrupted cache read/run giu current clips/film.16 Python tests pass. Them checkbox reference: default newprojects independent frames de da dang gocmay; opt-in firstimage refco thelapbocuc. Doi reference+save khong bienkichlai, chi invalidatehinh/video. Da archive2 project QA/failed draft; mau that giu trongthu vien.
