# Phase 2 — Câu chuyện bài toán

Mở `http://127.0.0.1:3001/phase2`. Menu trái tách Phòng thí nghiệm (Phase 1), Câu chuyện bài toán (Phase 2), Ghép video, SVG/GSAP và Cấu hình model. UI dùng tông tối ấm, amber và Be Vietnam Pro theo tham chiếu iContent; giữ nguyên DOM ID và runtime vật lí Phase 1.

## Luồng sử dụng

1. Dán đề, chọn khung hình và Nháp nhanh/720p. **Phân tích & viết câu chuyện** chạy Qwen3 local: 5 cảnh × 6 giây, nhân vật, lời thoại tiếng Việt, prompt tranh tiếng Anh và trích dẫn đề. Cảnh cuối nhân vật đặt câu hỏi. Project cùng đề/khung/chất lượng được mở lại từ cache.
2. Duyệt/sửa từng cảnh, tên/ngoại hình nhân vật, lời thoại, thời lượng và prompt. **Lưu chỉnh sửa kịch bản** kiểm tra cấu trúc, tổng 28–32 giây, số và trích dẫn với đề gốc. Bản nháp đúng cấu trúc nhưng sai kiểm tra được giữ để sửa, không được tạo media. Không tự gọi lại AI để sửa.
3. **Tạo hình, tiếng & video** tạo các cảnh còn thiếu hoặc đã đổi; nút từng cảnh tạo lại riêng phân đoạn đó. Mỗi cảnh có ảnh, nghe thử và video preview. Khi tạo toàn bộ xong, app tự ghép thành phim và hiện preview/tải MP4 ngay; có thể sang bàn ghép để biên tập tiếp. Mặc định từng cảnh dùng prompt/góc máy riêng. Có checkbox dùng ảnh cảnh đầu làm tham chiếu: giữ hình gần nhau hơn nhưng có thể lặp bố cục. Đổi checkbox rồi Lưu kịch bản để đổi chế độ mà không gọi lại biên kịch. Cả hai chế độ chưa bảo đảm tuyệt đối đồng nhất nhân vật.
4. **Ghép video** chọn clip, thêm MP4/WebM/MKV từ máy, đổi thứ tự bằng kéo hoặc ↑/↓, cắt đầu/cuối, tốc độ 0.5–2×, âm lượng 0–1× và fit nền mờ/viền đen/cắt đầy. Chọn khung và chuyển cảnh rồi xuất MP4. Preview clip không cần gọi AI; kết quả có chuyển cảnh được preview sau khi FFmpeg xuất xong. Tổng thời lượng giảm khi chồng chuyển cảnh.

## Local thực sự sử dụng gì?

Đọc model/binary từ `D:/Youtube/Tools/iContent-0.6.1/iContent`, không import manager/config/key của iContent và không sửa nguồn iContent:

- `.venv/Scripts/python.exe`: môi trường VieNeu/Pillow/requests sẵn có.
- `ai/engines/llama-b12223/llama-server.exe` + `ai/models/Qwen3-4B-Q4_K_M.gguf`: kịch bản JSON, tắt thinking, context8192, tối đa3500 output tokens, grammar schema có enum trích dẫn nguyên văn. Process riêng, port loopback tạm và log trong project; dừng trước khi vẽ.
- `ai/engines/sd-fc350be/sd-cli.exe` + `flux-2-klein-4b-Q4_0.gguf`, Qwen3, `flux2-vae.safetensors`: FLUX Klein 4 steps/euler/CFG1, prompt UTF-8 qua file. Seed có thể thay đổi khi chủ động tạo lại hình.
- `vieneu.Vieneu(device='cpu', backend='onnx', babble_retries=0)`: VieNeu v3 Turbo cached, giọng mặc định Thiện Minh. Offline flags ngăn tải model ngầm. Giữ watermark mặc định của thư viện.
- FFmpeg/ffprobe trên PATH: ảnh zoom/pan (Ken Burns), phụ đề tiếng Việt được vẽ bằng font Segoe UI và lời thoại, H264/AAC MP4 faststart. Chỉ tăng tốc giọng tối đa1.28× để vừa cảnh; quá dài phải sửa lời, không cắt mất lời hoặc tự viết lại.

**Video local là ảnh chuyển động có lời thoại, đúng renderer local của iContent. Không phải diffusion video, không có lip-sync hoặc nhân vật tự diễn hoạt.** Native AI video trong iContent đang là adapter cloud; không có model video local tương đương được tìm thấy trong bộ cài này. Hình/narrative là minh họa, không thay mô phỏng định lượng của Phase 1. Các guard không chứng minh được toàn bộ ngữ nghĩa hoặc độ đúng vật lí; giáo viên vẫn cần duyệt.

### Máy ít VRAM

Máy kiểm thử có GTX1650 4GB. Mặc định `te=cpu`, `--max-vram 1.5`, VAE GPU tiling; diffusion chia theo bộ nhớ GPU, text encoder ở CPU; không đóng app khác để lấy VRAM. Chi phí token API bằng0 ở Local, nhưng thời gian phụ thuộc CPU/GPU; ảnh tham chiếu vẫn có thể mất vài phút/cảnh. Thử thực tế: cảnh tham chiếu768×432 dùng VAE CPU mất342s; VAE GPU/giới hạn1.5GB giảm còn185s trên cùng máy.

Có thể đặt biến môi trường cho launcher khi chuyển máy: `PHYSICS_ICONTENT_ROOT`, `PHYSICS_STORY_PYTHON`, `PHYSICS_STORY_SD_BACKEND`, `PHYSICS_STORY_MAX_VRAM`. Không cần sửa `.env` Phase1. Chưa tự tải model hoặc engine mới.

## Ba slot API độc lập

Cập nhật29/11/2026: có thêm slot thứ tư **Biên kịch & đạo diễn storyboard**, Local/API, URL/key/model/protocol/reasoning/budget và định hướng kể chuyện. Các slot media cũ giữ nguyên. Storyboard mới có nối cảnh/mục tiêu/hành động/camera; timeline có keyframe/opacity/parallax/chuyển cảnh. Hướng dẫn hiện tại: [README-DIRECTOR.md](README-DIRECTOR.md). Những mô tả3 slot dưới đây là nền media được giữ tương thích.

**Cập nhật29/11/2026:** ảnh hỗ trợ Auto/Images/Responses. Mainline như `gpt-6.2-astra` đi qua Responses + công cụ image_generation; chọn riêng Model công cụ vẽ (mặc định gpt-image-1-mini) và quality (mặc định low). Nếu muốn giảm chi phí điều phối, dùng GPT Image trực tiếp với Images. Kiểm tra kết nối & model chỉ đọc catalog; không tạo nội dung và không bảo đảm quyền tạo ảnh/video.

Ô **System prompt · định hướng hình ảnh** nằm dưới chất lượng/khung hình, mặc định nguyên văn style comic vẽ tay của giáo viên. Sửa rồi Lưu kịch bản để giữ giọng, bỏ cache hình/video cũ và áp dụng khi chủ động tạo lại. Không biên kịch lại khi chỉ sửa style. Phong cách đi vào cả writer lẫn hình và video; không còn ép paper-cut. Project cũ giữ media hiện có đến khi lưu/áp dụng style mới.

Trang `/settings`, mỗi slot có Local/API, URL, Model ID, key; TTS có Voice ID. Lưu backend tại `.phase2-settings.json` (gitignored), không đưa key vào localStorage, project hoặc HTTP GET. Key trống giữ key cũ; checkbox xóa key riêng. URL không nhận credential/query/fragment. Không nhập key vào URL.

Các adapter hỗ trợ **giao thức cụ thể**, không hứa mọi vendor chỉ cần thay model là chạy:

| Slot | Wire protocol |
| --- | --- |
| Storyboard | Images: `/images/generations` (hoặc `/images/edits` khi có tham chiếu). Responses: `/responses` mainline + image_generation tool, nhận `image_generation_call.result`. |
| TTS | `POST <base>/audio/speech` JSON `{model,input,voice,response_format:"wav"}` → binary WAV |
| Video | `/videos` JSON `input_reference.image_url` cho OpenAI; multipart file cho gateway hỗ trợ. Cần model video, không dùng mainline GPT. Poll `/videos/{id}`, download `/content`. |

Base URL có thể chứa `/v1`; endpoint đầy đủ được nhận nếu khớp suffix. Key gửi Bearer, không được chuyển tiếp sang CDN ảnh. Video API tạo8s được fit/cắt theo thời lượng cảnh rồi thêm giọng riêng. Không auto-retry API, không tự chuyển Local/API, không auto-review trả phí. Hủy worker local không bảo đảm hủy job/tính phí phía nhà cung cấp.

Đối chiếu hợp đồng: [Images](https://developers.openai.com/api/reference/resources/images/methods/generate), [Speech](https://developers.openai.com/api/reference/python/resources/audio/subresources/speech/methods/create), [Videos](https://developers.openai.com/api/reference/resources/videos/methods/create). Fal/Replicate/ComfyUI và Vertex AI/Veo cần adapter riêng; chưa được xác nhận bằng paid requests trong phiên triển khai.

### Gemini Developer API cho video

Bước 04 hỗ trợ giao thức **Gemini Interactions · image → video**. Chọn **Điền mẫu Gemini Omni**, nhập API key Google AI Studio Paid, kiểm tra kết nối rồi lưu. Cấu hình chuẩn: URL `https://generativelanguage.googleapis.com/v1beta`, model `gemini-omni-1.2-flash`. Backend gửi key bằng `x-goog-api-key`, ảnh cảnh dưới dạng PNG base64 và nhận MP4 inline hoặc qua File API. Không dùng Bearer/OAuth cho chế độ này, không tự retry và không gọi tạo video khi chỉ kiểm tra model. Veo preview cũ không còn là đường Gemini Developer API hiện hành; Vertex AI/Veo cần adapter OAuth riêng và chưa thuộc slot này.

## Backend và dữ liệu

- `src/story.rs`: routes job/status/cancel/upload/media, same-origin write guard, giới hạn body, serialize tác vụ thay đổi/GPU bằng semaphore. Worker nhận JSON qua stdin; không truyền key trên command line hoặc lưu request có key vào job file.
- `story_worker/core.py`: contract/schema/provenance/settings/path/cache.
- `story_worker/models.py`: model discovery, process riêng và media API adapters.
- `story_worker/media.py`: ffprobe, caption, render clip và montage. Chỉ cho phép edit/filter định sẵn, không chạy code hoặc filter do AI sinh.
- `story_worker/worker.py`: điều phối plan/save/generate/merge/import, lưu từng stage để tiếp tục sau lỗi.
- `story-projects/<id>/project.json` + assets hash: project và các phiên bản media, không copy model GBs.
- `.lab-runtime/story-jobs/<id>.json/.log/.owner/.cancel`: trạng thái và chẩn đoán; không được serve. Media route chỉ nhận tên/đuôi allowlist, không serve JSON/prompt/log.
- Cancel dừng worker tree thuộc tác vụ; launcher managed hiện có dọn toàn bộ children khi Ctrl+C. Các tác vụ cũ không tự gọi lại AI sau khi server restart.

API: `POST /api/story/jobs` body `{action,...}` trả `{id}`; `GET /api/story/jobs/{id}` trả running/done/error; `POST /api/story/jobs/{id}/cancel`. Upload raw bytes `POST /api/story/upload/{mp4|webm|mkv}`, sau đó action import chạy ffprobe. Action hỗ trợ inspect/settings/plan/load/save/generate/merge/import/new_montage.

Action bổ sung `check_models` nhận slot và form config, chỉ GET /models và trả danh sách/cảnh báo; không tự ghi config, không tạo media. API lỗi giữ code/param/message hữu ích sau khi xóa key và URL. Generate-all kiểm tra model video sai loại trước khi tốn request hình ảnh. Không tự đổi videoAPI sang Local. Đã test thực tế một ảnh qua Astra/Responses+mini thành công; chưa test native video trả phí. 22 Python tests và real-browser style/model checks pass, bằng chứng `.lab-runtime/style-api-qa/`.

## Kiểm thử

```powershell
& 'D:/Youtube/Tools/iContent-0.6.1/iContent/.venv/Scripts/python.exe' -X utf8 -m unittest discover -s story_worker -p 'test_*.py' -v
cargo test --quiet
npm --prefix web test
npm --prefix web run build
```

`lab/test-story-local.py`: gọi model local thật cho bài tàu, lưu evidence `.lab-runtime/story-local-qa.json`. `lab/prepare-story-fixture.py` + `lab/test-story-browser.mjs`: fixture được ghi rõ, không giả làm ảnh AI; kiểm tra UI, guard, slots, actual FFmpeg merge/preview/upload, mobile và Phase1. Fake media HTTP server kiểm tra wire adapters và việc không forward bearer sang CDN. Không gọi paid API trong các kiểm thử này.

## Motion Canvas + asset local — 29/11/2026

Project mới mặc định **Motion Canvas · asset tách lớp**, nguồn vẽ **Local**. Project cũ giữ renderer storyboard. Đổi renderer ở sidebar rồi **Lưu chỉnh sửa kịch bản** để chuyển project hiện có; không viết lại câu chuyện. Phase1, `.env` và ba slot media hiện tại độc lập.

Quy trình: duyệt kịch bản → **Chia asset · Qwen local** → kiểm tra prompt/JSON → **Vẽ asset còn thiếu** → **Preview chuyển động** → **Tạo hình, tiếng & video**. Nút cuối tự dùng kế hoạch/asset/giọng đã cache, xuất từng cảnh và ghép bằng bàn ghép hiện có. Có thể chọn API ảnh đã cấu hình bằng nguồn asset API; mặc định local không gọi API ảnh dù slot ảnh toàn cục đang là API. Giọng đọc vẫn theo slot voice. Motion Canvas render local và không dùng slot API video; đây là lựa chọn renderer hiển thị rõ, không phải fallback sau lỗi.

`story_worker/motion_assets.py` kiểm tra manifest tối đa6 asset, đủ scene ID, foreground/background đúng tham chiếu, transform hữu hạn và trong giới hạn. Chỉ nhận JSON `{assets,scenes}`: mỗi layer gồm `asset,from,to,easing`, mỗi transform gồm `x,y,size,rotation`; easing linear/smooth/hold. `x/y` là tọa độ tương đối quanh tâm, y xuống; size là chiều cao tương đối. Renderer giữ silhouette quay trong khung và dành vùng dưới cho phụ đề. Không thực thi JS/TS/SVG do model sinh. Cảnh kể chuyện không phải solver vật lí.

`motion_pipeline.py`: Qwen chỉ chia asset một lần và lưu `motionSpec`; wire schema dùng slot a1..a5 và object theo scene ID để ngăn trùng layer, rồi chuyển thuần dữ liệu sang manifest biên tập. Chỉ gửi đề gốc, nhân vật và ID/tên/thoại cảnh; bỏ prompt và trích dẫn lặp để tiết kiệm context. Kế hoạch không có chuyển động (mọi layer hold/from=to) cũng bị chặn khi xuất. Kế hoạch lỗi được giữ dạng motionDraft cho phép sửa JSON, chặn tạo ảnh/video và không tự gọi lại AI; FLUX vẽ nền trống + từng foreground đơn lẻ, U2NETP CPU tách nền RGBA. Weight4.6MB được tải vào `.lab-runtime/models`, kiểm MD5 từ upstream rembg; không cài package hoặc sửa iContent. Mask rỗng/chiếm gần hết ảnh bị chặn; kiểm tra mask chỉ là kiểm tra kỹ thuật, không chứng minh đủ chi tiết mỹ thuật. Cần duyệt mắt asset/preview. Nút vẽ lại từng asset tạo phiên bản seed mới khi giáo viên chủ động yêu cầu; không tự retry model.

Cache: sửa transform giữ tranh và giọng; sửa prompt asset chỉ bỏ tham chiếu asset tương ứng; sửa style bỏ asset/video, giữ giọng; đổi thoại bỏ giọng/video cảnh liên quan. Kế hoạch, raw ảnh, cutout, voice, clip hash và export lưu riêng. Tệp cũ được giữ trên đĩa nhưng không hiển thị như kết quả mới. Không tự tải lại/vẽ lại raw ảnh khi tách nền thất bại.

`web/src/motion-preview.ts` dùng Motion Canvas core/2d **3.17.2** thật trong entry riêng `/motion-preview`; preview có play/reset/seek và giọng đọc theo tempo export. `render/motion.mjs` dùng cùng entry, kiểm seek lặp/đổi thứ tự/cold-warm, render đúng `round(seconds*30)` frame rồi pipe PNG vào FFmpeg H264. `media.motion_voice` mux AAC, không vẽ phụ đề hai lần. Caption tiếng Việt do Pillow vẽ, không giao AI vẽ chữ. Bằng chứng mỗi silent clip: `.seek.json`. Worker Node/Chrome/FFmpeg thuộc cây tiến trình tác vụ, hủy theo cơ chế Rust hiện có.

Giới hạn bản đầu: sprite toàn thân di chuyển/xoay/phóng to; **chưa rig khớp, đi bộ, lip-sync, diffusion video hay xác minh vật lí**. Chất lượng/cùng nhân vật giữa các tư thế phụ thuộc asset; tái sử dụng cùng PNG giữ nhất quán diện mạo nhưng không tạo tư thế mới.

Kiểm tra:34 Python tests,62 frontend tests,2 Rust story tests và build frontend/release đã qua. `lab/motion-fixture.py` + `lab/test-motion-browser.mjs` là fixture hình học được ghi rõ, kiểm chỉnh manifest, preview/play/reset, mobile và không gọi model. `lab/test-motion-local.py` là bài thử worker với Qwen/FLUX thật và lời VieNeu local đã cache; không dùng API trả phí. Bằng chứng ở `.lab-runtime/motion-browser/` và các `.seek.json` của clip. Phase1 real-browser regression vẫn đạt60% chìm/48N cân bằng,80N khi chìm hoàn toàn,90% khi đổi mật độ và lực nổi bằng0 khi tắt trọng lực.

## Attribution / giấy phép

Mẫu Motion Canvas đã kiểm chứng: `/phase2?project=motion-local-ship-demo`, phim `film-4099af805b965bdce20f53e0.mp4`,30.000s,H264/AAC1280×720. FLUX vẽ3 asset, VieNeu local dùng lại giọng đã tạo. **Prompt asset và motion đã được biên tập**, không phải bằng chứng Qwen tự lập cảnh đúng: bản đầu lặp layer bị chặn; bản sau all-hold và prompt nền chứa white-canvas cần sửa. Lưu bản trước/sau ở `.lab-runtime/motion-before-editorial.json`, `motion-editorial-note.json`. Chạy `lab/test-motion-local.py --cache-only` chặn mọi hàm gọi model/API, vẫn dựng được MP4 mới từ asset/voice cache. Bằng chứng: `.lab-runtime/motion-local-verification.json`, `.lab-runtime/motion-final/verification.json`, ảnh preview và5 báo cáo seek của silent clip. Browser kiểm cả playback MP4 và whole-sprite bounds với phụ đề dài. Chưa có rig/lip-sync và chưa bảo đảm đúng ngữ nghĩa/vật lí cho mọi đề; giáo viên duyệt kế hoạch/asset trước khi dùng.

iContent là tham chiếu workflow/UI và nơi cài sẵn model/runtime; module Phase2 được viết riêng, không copy module hay key/config iContent. Be Vietnam Pro dùng SIL Open Font License; bản license được giữ cùng font tại `web/public/assets/fonts`. VieNeu/pnnbao-ump và FLUX/Qwen có giấy phép riêng theo phiên bản/model/preset; kiểm tra các giấy phép đó trước khi phân phối hoặc sử dụng thương mại. Không suy từ giấy phép code sang giấy phép mọi giọng/weight.

## Mẫu và bằng chứng hoàn tất

Project `1795813452427-41caa7c5` — Chuyến tàu tăng tốc:5 ảnh FLUX,5 giọng VieNeu,5 clip; phim cuối `film-fea8e8ded39eb9de2afe3890.mp4`,30.000s,H264/AAC1280×720. Tên phim và một lời thoại đã được biên tập để bỏ cách nói mơ hồ về thời gian; không thêm số/đáp án. Mở `/phase2?project=1795813452427-41caa7c5`. Kiểm chứng từ app/cached rerender/playback/mobile: `.lab-runtime/story-final/verification.json`.

16 Python tests,105 Rust tests,62 frontend tests pass. Real Chrome story/config/merge/upload/preview/mobile và Phase1 hydrostatic regression pass; API cancellation dọn worker/FFmpeg tree, media range206/allowlist và owner restart guard pass. Các API media ngoài chỉ được kiểm tra bằng mock HTTP, chưa dùng paid requests. Windows file-sharing lock khi polling đã có bounded I/O-only retry; tệp media chỉ được promote sau validation.
