# Local Qwen Integration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Start iContent's Qwen3 4B locally with Physics Studio and make Rust request a schema-valid Three.js scene.

**Architecture:** A PowerShell launcher owns a localhost-only llama.cpp child process and injects local provider settings into Rust. The HTTP provider selects strict JSON Schema requests only when configured, preserving generic OpenAI-compatible behavior.

**Tech Stack:** Rust/Axum/reqwest, PowerShell 7, llama.cpp OpenAI-compatible API, Qwen3 4B GGUF.

**Spec:** `docs/superpowers/specs/2026-11-24-local-qwen-integration-design.md`

## Global Constraints

- Bind llama.cpp only to `127.0.0.1:11435` with context 8192 and one slot.
- Reuse the model in iContent; never copy or modify it.
- Do not overwrite the user's ignored `.env` or expose its existing key.
- Stop only the llama process created by the launcher.
- Preserve cloud-provider and demo behavior.

## Review Focus

- Missing iContent binary or model produces an actionable error before Rust starts.
- Port 11435 already occupied is detected rather than killing an unrelated process.
- llama health timeout cleans up the child process.
- Strict mode sends the complete schema and disables thinking.
- Non-strict mode retains `json_object` for other providers.

---

### Task 1: Strict local scene contract

**Files:**
- Modify: `src/config.rs`
- Modify: `src/api.rs`
- Modify: `tests/api.rs`

**Interfaces:**
- Produces: `AppConfig.strict_json_schema: bool` and a provider request body using `json_schema` when true.

- [ ] Add failing transport tests asserting strict mode includes `response_format.type=json_schema`, the required scene fields, `chat_template_kwargs.enable_thinking=false`, and non-strict mode remains `json_object`.
- [ ] Run `cargo test --test api` and confirm the new assertions fail.
- [ ] Add `AI_STRICT_JSON_SCHEMA` parsing and a single reusable scene-schema builder in `src/api.rs`.
- [ ] Run `cargo test --test api` and confirm all API tests pass.
- [ ] Commit the Rust contract change.

### Task 2: Managed local launcher and documentation

**Files:**
- Modify: `scripts/start.ps1`
- Modify: `.env.example`
- Modify: `README.md`

**Interfaces:**
- Consumes: iContent root from `ICONTENT_ROOT` or the approved default.
- Produces: one-command startup with Qwen at `http://127.0.0.1:11435/v1` and Rust at `http://127.0.0.1:3000`.

- [ ] Implement path/port checks, hidden llama-server launch, condition-based `/health` wait, local environment injection, and `finally` cleanup.
- [ ] Verify the missing-path and occupied-port failure messages without starting Rust.
- [ ] Run the launcher against the installed Qwen model and submit a real falling-body problem through `/api/analyze`.
- [ ] Run `cargo fmt --check`, `cargo test`, `npm --prefix web test -- --run`, and `npm --prefix web run build`.
- [ ] Document local defaults, cold-start expectations, GPU usage, `ICONTENT_ROOT`, and cloud override.
- [ ] Commit the launcher and documentation.
