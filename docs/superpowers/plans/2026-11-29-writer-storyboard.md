# Configurable story director and coherent storyboard

User requests execution, previously opted out of confirmation questions. Apply writing-plans/executing-plans inline. Keep Phase1/.env, original project and existing image/voice/video credentials unchanged.

Goal: independent writer Local/API slot with URL/key/model/protocol/JSON mode/reasoning/token budget and story guidance. Route both script and motion planning through this slot, no automatic retry/fallback or paid tests. Backward compatible settings and old projects.

1. Add tests and writer JSON adapter: Responses streaming and Chat Completions, configurable structured output, redacted errors, truncation guards; settings masking/preservation and one-time backend-only backup.
2. Add optional directed storyboard contract: logline/visual bible/linked shots with purpose/action/motion notes/camera/transition. Require it on new plans, preserve legacy projects, reject broken links/repeated actions. Improve story prompt to dramatic hook/development/change/question rather than reading the exercise. Cache writer identity; explicit rewrite button.
3. Wire director metadata into motion planner and image prompts. Optional full storyboard-frame generation and reference reuse, preserving local/API selection. UI shows/editable storyboard + writer routing and plan source.
4. Extend validated animation data with bounded timed keyframes/opacity/depth, shot camera and entrance transitions; shared pure seek functions and actual Motion Canvas renderer. Keep deterministic export and offline voice. No generated executable code, no automatic anatomical rig/lip-sync claims.
5. Run Python/frontend/build and real-browser mocked provider + actual animation export/seek, regression Phase1. Update docs/deploy if Rust actions change. Review major changes once, no real provider calls until user configures/requests generation.
