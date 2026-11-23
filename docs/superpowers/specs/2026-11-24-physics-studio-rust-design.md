# Physics Studio Rust Design

## Intent

Build a separate Rust + Three.js MVP that turns a Vietnamese physics problem into a validated, replayable 3D educational scene. Rendering must remain deterministic and nearly free per retry; Blender and Spline are optional asset tools, never runtime requirements.

## Goals

- Run locally from `D:\physics-studio-rust` with one Rust server and a browser.
- Provide a useful demo without an AI key using a clearly labelled sample scene.
- When configured, call an OpenAI-compatible `/chat/completions` endpoint and validate its JSON before the browser receives it.
- Render primitive 3D entities, trails, a ground plane, labels, playback controls, PNG export, and WebM recording.
- Preserve physical motion for static, constant-acceleration, harmonic, and keyframe entities.
- Keep credentials server-side and return honest errors without hidden fallback scenes.

## Non-goals

- General-purpose symbolic physics solving.
- Photorealistic rendering or automatic mesh generation.
- User accounts, persistence, billing, or cloud deployment.
- Running Blender, Spline, or a server-side render farm.

## Architecture

- Rust 2024 with Axum serves `/api/status`, `/api/demo`, `/api/analyze`, and the built frontend.
- Serde models form the contract between AI output, validation, tests, and Three.js.
- The frontend uses TypeScript, Vite, and Three.js. It computes deterministic positions from validated scene data.
- Production serves `web/dist`; development may use the Vite dev server.

## Visual direction

The interface is a digital physics bench: graphite blue surfaces, chalk-white type, cyan measurement lines, and coral state accents. A large live viewport is the memorable element; surrounding controls remain compact and instrument-like. Use system sans-serif for Vietnamese readability and tabular numerals for measurements.

Palette: `#07131F` deep lab, `#0E2233` bench, `#E8F4F8` chalk, `#52D6D3` measurement cyan, `#FF826E` active coral, `#8CA8B7` muted steel.

## Constraints

- No Blender or Spline dependency.
- Bind to `127.0.0.1` by default.
- Accept problems from 15 through 6000 characters.
- Scene duration is 0.5 through 30 seconds and contains 1 through 50 entities.
- Never expose `AI_API_KEY` to the browser or debug payload.
- The demo route is explicit; API failures never substitute the demo.

