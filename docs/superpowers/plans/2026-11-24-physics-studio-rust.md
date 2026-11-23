# Physics Studio Rust Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create a runnable Rust + Three.js MVP for validated, deterministic 3D physics illustrations.

**Architecture:** Axum owns configuration, AI calls, validation, and static delivery. A Vite/TypeScript frontend owns Three.js rendering, playback, and browser-side exports using the same scene contract.

**Tech Stack:** Rust 2024, Axum, Tokio, Reqwest, Serde, Tower HTTP, TypeScript, Vite, Three.js, Vitest.

**Spec:** `docs/superpowers/specs/2026-11-24-physics-studio-rust-design.md`

## Global Constraints

- New standalone repository at `D:\physics-studio-rust`; do not modify `D:\web_cus`.
- No Blender or Spline runtime dependency.
- Localhost-only default and server-side credentials.
- Honest errors with no implicit demo fallback.
- Vietnamese learner-facing copy and responsive keyboard-accessible UI.

## Review Focus

- Malformed or oversized AI responses must fail without leaking credentials.
- Duplicate IDs and invalid motion data must be rejected.
- Ground contact must freeze both vertical and horizontal ballistic motion.
- Editing the problem while a request is active must prevent stale results from rendering.
- Video recording must restore the prior playback state after stop or failure.

---

### Task 1: Scene contract and deterministic physics

**Files:**
- Create: `Cargo.toml`, `src/lib.rs`, `src/scene.rs`
- Test: inline Rust unit tests in `src/scene.rs`

**Interfaces:**
- Produces: `ValidatedResponse`, `Scene`, `Entity`, `Motion`, `validate_response(Value)`, `position_at(&Entity, f64, Option<f64>)`.

- [ ] Write tests for valid demo parsing, duplicate IDs, duration/entity bounds, ballistic impact, harmonic motion, and keyframe interpolation.
- [ ] Run `cargo test scene` and confirm failure because the contract is missing.
- [ ] Implement the minimal Serde contract, validation, and position functions.
- [ ] Run `cargo test scene` and the complete `cargo test` suite.
- [ ] Commit the task.

### Task 2: HTTP API and AI boundary

**Files:**
- Create: `src/config.rs`, `src/api.rs`, `src/main.rs`, `tests/api.rs`, `.env.example`

**Interfaces:**
- Consumes: validated scene contract from Task 1.
- Produces: Axum router with `/api/status`, `/api/demo`, `/api/analyze`, `AppConfig`, and injectable provider transport.

- [ ] Write integration tests for status, demo, short input, missing configuration, valid provider JSON, invalid provider JSON, timeout/error behavior, and credential redaction.
- [ ] Run `cargo test --test api` and confirm the routes fail before implementation.
- [ ] Implement config, provider boundary, routes, timeout, and error responses.
- [ ] Run `cargo test --test api` and the complete `cargo test` suite.
- [ ] Commit the task.

### Task 3: Three.js scene runtime

**Files:**
- Create: `web/package.json`, `web/tsconfig.json`, `web/vite.config.ts`, `web/src/types.ts`, `web/src/physics.ts`, `web/src/physics.test.ts`, `web/src/renderer.ts`

**Interfaces:**
- Consumes: JSON contract from Task 1.
- Produces: `positionAt`, `contactTime`, and `PhysicsRenderer`.

- [ ] Write Vitest cases matching Rust ballistic, harmonic, static, and keyframe behavior.
- [ ] Run `npm test` and confirm failure before implementation.
- [ ] Implement deterministic physics and primitive Three.js rendering with labels, trails, lights, ground, and resize handling.
- [ ] Run `npm test` and `npm run build`.
- [ ] Commit the task.

### Task 4: Product interface and export workflow

**Files:**
- Create: `web/index.html`, `web/src/main.ts`, `web/src/style.css`, `web/src/app-state.ts`, `web/src/app-state.test.ts`

**Interfaces:**
- Consumes: API routes and `PhysicsRenderer`.
- Produces: responsive Vietnamese UI, request cancellation, playback, PNG export, and WebM recording.

- [ ] Write state tests proving stale requests cannot replace newer input and invalid edits clear the active scene.
- [ ] Run `npm test` and confirm failure before state implementation.
- [ ] Implement the UI and exports using the approved visual direction.
- [ ] Run `npm test`, `npm run build`, and accessibility-oriented manual browser checks.
- [ ] Commit the task.

### Task 5: Static integration and operator documentation

**Files:**
- Modify: `src/main.rs`, `Cargo.toml`
- Create: `README.md`, `.gitignore`

**Interfaces:**
- Consumes: `web/dist` from Task 4.
- Produces: one-command local production server and setup instructions.

- [ ] Write an HTTP integration test proving `/` and hashed frontend assets are served without exposing `.env`.
- [ ] Run the test and confirm it fails before static integration.
- [ ] Add static fallback service and documentation.
- [ ] Run formatting, Rust tests, frontend tests/build, production startup, and browser smoke verification.
- [ ] Commit the task.

