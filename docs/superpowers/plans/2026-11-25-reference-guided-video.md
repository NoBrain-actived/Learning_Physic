# Reference-guided video generation

**Goal:** Make the normal AI button produce the approved cargo-ship style with correct data-driven motion.

**Architecture:** DeepSeek first extracts a typed scene plan. Supported straight-line cargo-ship problems use the reviewed SVG artwork and host-calculated motion; other problems proceed to SVG generation with a compact complete reference. The app must identify the template path in its storyboard/warnings rather than imply the model drew the ship. Never silently replace failed AI extraction with the sample numbers. Existing provider selection and credential protection remain in force.

**Tech stack:** Rust/Axum, serde, SVG, GSAP, existing HyperFrames renderer.

- [x] Add failing tests for plan extraction/routing, km/h conversion, varying data, braking/from-rest, invalid quantities and custom fallback.
- [x] Add a bounded planner request and persist its response separately; keep the custom composition response contract.
- [x] Implement parameterized ship composition from the reviewed reference, calculating all labels, easing, questions and time scales on the server. Planner selects custom for unsupported direction/reversal/waves; this semantic routing is still model-dependent.
- [x] Supply compact actual SVG/GSAP reference to custom generation, with the extracted brief and original problem. No unbounded retry loop.
- [x] Run tests/build and exercise the actual app with configured DeepSeek on the user's original problem and a different set of numbers. Render/inspect the real API-generated project, preserving raw plan and output for provenance.
- [x] Document scope and stop the verification server so port 3000 is free.

Prompt-only changes were tried previously and produced graph-dominated scenes. Full autonomous visual repair would add model/API/browser complexity. The selected implementation constrains common scenes while retaining custom generation for other topics. Previous user instruction opts out of further confirmation; implementation proceeds within the existing project.

Validation: 40 Rust tests passed; release built. Live deepseek-v4-pro returned the original 18→36 km/h/100s plan and changed 36→54 km/h/40s plan (128 completion tokens each); generated 750m/500m compositions and rendered both to 16s MP4. Browser assertions verified initial/mid/final positions, labels, bounds and reverse seeking for both. A final live request with 60s/30km/h questions returned 8m/s and 66.67s with original quotations. Read-only review findings about number-unit pairing, invented question quantities and cropped quotations were fixed with regression tests. Custom wood problem completed its two-call generation/render, but visual inspection still found placement/label quality below the approved ship style: custom generation is explicitly not quality-guaranteed.
