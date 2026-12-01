# Local assets + Motion Canvas Phase2

> Execute inline with superpowers:executing-plans and motion-stack. User approved implementation; no extra confirmation. Preserve original project, iContent source/models/config, Phase1 and .env/media credentials.

Goal: a selectable Phase2 Motion Canvas renderer with local AI separated assets, narrated 30s MP4, editable validated scene specification and preview. Reuse cached assets/audio when only motion changes.

Architecture: keep existing Rust job owner and Python workers. Add a small declarative motion manifest (assets + per-scene layers/normalized keyframes), validated on backend and browser. Local Qwen plans assets once from the already-reviewed story; this is cached and separate from story/voice. FLUX draws background/object/character files; foreground assets get CPU segmentation into RGBA, with transparent-output checks. Scene edits are data, never generated JS/TS. Use actual pinned Motion Canvas core/2d3.17.2 in a separate lazy preview entry; browser preview and Node frame renderer share the same deterministic scene implementation. FFmpeg muxes voice/MP4; montage unchanged.

Scope: independent sprite movement/rotation/scale/camera composition, no automatic anatomical rig/lip-sync or claim of verified physical dynamics. Phase1 remains the solver/interactive environment. Motion Canvas deliberately renders locally and does not route to the user's incompatible OpenAI Videos slot. Asset provider defaults local, optional configured image API only when explicitly chosen. No paid calls in tests.

Steps:
1. Pin packages and prove a tiny real Motion Canvas canvas can render/seek, with frame repeat/order checks.
2. Add motion schema, tests, Qwen planner and local cutout assets; separate caches for generation/cutout/motion/audio. Download a small segmentation weight only into lab-owned model cache, verify hash, never alter iContent environment.
3. Add managed Node render worker using existing Chrome/FFmpeg, exact frame count, bounded input, local assets only; match preview and export. Job cancellation kills descendants.
4. Add renderer/asset-provider selection, manifest editing, assets thumbnails/generate buttons, Motion Canvas preview/play/reset/seek and export integration; preserve existing story UI.
5. Verify Python contracts, builds, real-browser determinism, local asset + voice + actual MP4 from app and Phase1 regression. Update project docs, publish managed3001, record limitations and evidence.
