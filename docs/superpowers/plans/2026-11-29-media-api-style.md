# Media API routing and visual system prompt

Goal: fix Phase2 HTTP400 routing and let the teacher control the visual style, preserving Phase1/.env and current API credentials.

Evidence: stored image and video slots both use gpt-6.2-astra at api.openai.com/v1. A read-only GET /models succeeds and contains this ID and GPT Image models, but no Sora IDs. Existing code incorrectly passes the mainline model to /images/generations and /videos and discards provider error details. OpenAI docs explicitly show gpt-6.2-astra with Responses image_generation tools. Video requires a video model; no implicit fallback or paid retry.

Implementation: image Auto/Images/Responses protocols, explicit underlying image-tool model and quality, video JSON/multipart protocol choices, actionable redacted errors and a read-only model check. Keep configured key/model/URL; do not silently switch video to Local. Add per-project visual system prompt defaulting to the user's exact hand-drawn comic direction. Remove forced paper-cut from writer/renderer, pass direction to local writing and visual generation, invalidate image/video cache on style edits but preserve voice. Allow style editing without re-running writer. Tests use mock HTTP and local fixtures, no paid generation during development.

Validation: failing regression tests → fixes → Python suite, frontend build, actual browser style persistence/invalidation and model check, release backend restart on3001 if route allowlist changes. Update PROCESS/README with limitations and evidence. No full model inference needed for request-body/caching fixes.

Completed:22 Python tests, targeted Rust story tests2, frontend build and real Chrome style default/save/reload/reset, voice preservation, three-slot model checks and mobile pass. Managed3001 restarted with check_models allowlist. Test_worker now uses temporary config rather than live keys: an initial RED run against the legacy invalid model returned400/no media; isolated tests do not call external providers.

One explicitly announced live low-quality image smoke test confirmed the repaired path: configured gpt-6.2-astra via Responses + gpt-image-1-mini,1024×1024 PNG,1496655bytes,23.82s,one attempt. Native video not generated; wrong GPT video model remains user-configured, with actionable preflight instead of silent Local fallback. No real project/config/Phase1 .env was modified. Art/style evidence and browser results under .lab-runtime/style-api-qa; owned fixture archived.
