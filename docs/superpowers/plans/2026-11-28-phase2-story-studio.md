# Phase 2 — Story Studio implementation plan

> **For agentic workers:** Use superpowers:executing-plans for inline execution. Preserve Phase 1 and do not modify iContent or the original project.

**Goal:** Turn a teacher's problem into an editable Vietnamese character-led story, local storyboard/voice/30-second motion video, and a clip montage editor.

**Architecture:** Existing Rust/Axum owns cancellable Python worker trees. Workers use iContent's installed Python environment and model weights read-only, with independent logs, processes and outputs. A separate settings file holds three optional external API slots; Phase 1 .env is untouched. Vanilla TypeScript shares a warm dark sidebar shell inspired by iContent.

**Tech Stack:** Rust, Axum, Python, llama.cpp/Qwen3, stable-diffusion.cpp/FLUX Klein, VieNeu, FFmpeg, TypeScript/Vite.

**Spec:** User request 2026-11-28. Local video means narrated moving storyboards (the actual iContent implementation), not an invented local video diffusion engine. External adapters have explicit wire protocols. Script output is a fictional teaching scenario, not a verified physics simulation; teacher reviews wording. Preserve source givens verbatim and reject new numerical assertions. Never execute model-generated code.

## Tasks and validation

1. Add independent worker contracts and tests: safe IDs, strict storyboard schema, source quote checks, numerical guard, settings masking, edit ranges, duration and cache invalidation.
2. Implement local writer/image/TTS and external image/audio/video adapters, persistent project assets and cancellable stage jobs. Validate installed assets and run actual local inference.
3. Implement FFmpeg still motion, narrated clips, trim/speed/volume, fitting and montage transitions. Test with real generated fixtures and ffprobe.
4. Add Rust job, cancel, upload, media routes with same-origin write protection, safe paths, bounded bodies, no secret logging. Test and build.
5. Add sidebar skin preserving Phase 1 IDs, Phase 2 storyboard editor, model settings, clip selection/edit/preview/merge. Build and browser-check both phases.
6. Run a complete local example, record evidence and update project MD files with architecture, limitations and commands. No paid calls during development.

## Ledger

- 2026-11-28: Read iContent localai.py, tts.py, story.py, videogen.py, montage.py and merge UI. Confirmed FLUX/Qwen weights, CLI engines, VieNeu package and cached VieNeu v3 Turbo. Native video generation in iContent is cloud-only; local story renderer uses FFmpeg. Reuse model files and Python environment without importing iContent's process managers or config.
- Ruling: Implement matching montage capabilities with original code rather than copying iContent modules wholesale. This keeps ownership/lifecycle separate and avoids undocumented dependencies.
- Ruling: Execute inline without additional agent reviews to honor the user's token-saving preference. Do not commit unrelated/pre-existing changes.
- Ruling: One bounded read-only final review is required by requesting-code-review for this major feature. Dispatched with only Phase2 paths and no history; no parallel implementation or repeated reviews.
- Final review found stale dependent images on reference edits and partial downloads being mistaken for cache. Fixed both; two behavioral regression tests pass. Full Python suite now12 tests; Rust105 and frontend62 pass. Real Chrome story/config/merge/upload/mobile and Phase1 pass; owned-tree cancel, media allowlist, source guard and restarted-job handling pass on3001.
- Local measurement: GTX1650 4GB needs maxVRAM1.5. TE on CPU with tiled VAE on GPU succeeded; reference scene768×432 took185s versus342s with VAE CPU. Preserve completed stage files across owned QA restarts. No external paid requests.
- Completed: real local full story and final app-generated film30.000s,H264/AAC1280×720,project1795813452427-41caa7c5. Final app/browser verification and unchanged image mtimes pass. Editorial correction to title/one timing line recorded, not represented as unreviewed perfect AI output. Added independent-frame default/optional first-frame reference and immediate cache invalidation on switching, without calling writer. Windows sharing lock regression reproduced and fixed with bounded local rename retry; interrupted warm cache runs preserve current clips/export.16 Python,105 Rust,62 frontend tests pass. Release/frontend published on3001; .env unchanged. QA projects archived separately.
