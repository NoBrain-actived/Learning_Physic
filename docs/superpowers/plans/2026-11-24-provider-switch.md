# API / Local Provider Switch Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a secure UI switch that selects cloud API or local Qwen for each physics analysis.

**Architecture:** Rust parses independent cloud and local provider settings and routes an explicit provider field without fallback. The frontend renders provider availability from `/api/status`, persists a valid selection, and sends it with the problem. The local launcher injects only `LOCAL_AI_*`, leaving cloud `.env` settings intact.

**Tech Stack:** Rust/Axum/reqwest/serde, TypeScript/Vitest, HTML/CSS, PowerShell.

**Spec:** `docs/superpowers/specs/2026-11-24-provider-switch-design.md`

## Global Constraints

- Credentials stay server-side and status returns only availability/model metadata.
- API is preferred when available; otherwise Local; no silent runtime fallback.
- Existing `AI_*` cloud configuration remains backward compatible.
- Local mode retains strict JSON Schema and Qwen thinking disabled.
- Provider switch is accessible, responsive, and disabled during requests.

## Review Focus

- A tampered or unavailable provider value receives a clear 4xx response without calling another provider.
- A stale saved Local choice is replaced by API when Local is unavailable.
- Local-only startup selects Local and cloud-only startup selects API.
- Switching while a request is in flight cannot re-label the request result.
- Status payload never contains either credential.

---

### Task 1: Dual-provider Rust routing

**Files:**
- Modify: `src/config.rs`
- Modify: `src/api.rs`
- Modify: `tests/api.rs`
- Modify: `tests/static_files.rs`

**Interfaces:**
- Produces: `AiConfig`, `AppConfig.cloud`, `AppConfig.local`, status `providers/defaultProvider`, and analyze request `provider`.

- [ ] Add failing API tests for dual status, explicit API/local routing, unavailable selection, no fallback, and credential omission.
- [ ] Run `cargo test --test api` and confirm RED for the missing interface.
- [ ] Implement provider configuration parsing and request routing while reusing `HttpAiProvider`.
- [ ] Run `cargo test` and confirm all Rust tests pass.
- [ ] Commit the backend change.

### Task 2: Accessible provider switch

**Files:**
- Create: `web/src/provider.ts`
- Create: `web/src/provider.test.ts`
- Modify: `web/index.html`
- Modify: `web/src/main.ts`
- Modify: `web/src/style.css`

**Interfaces:**
- Consumes: status `providers/defaultProvider`; sends `{problem, provider}`.
- Produces: `chooseProvider(status, saved)` and `analysisPayload(problem, provider)`.

- [ ] Add failing Vitest cases for API preference, valid saved choice, stale choice replacement, no-provider state, and request payload.
- [ ] Run the provider test and confirm RED because the module is missing.
- [ ] Implement provider selection helpers, segmented radio UI, availability copy, persistence, locking, and request payload.
- [ ] Run all frontend tests and production build.
- [ ] Commit the frontend change.

### Task 3: Launcher, documentation, and browser verification

**Files:**
- Modify: `scripts/start.ps1`
- Modify: `.env.example`
- Modify: `README.md`

**Interfaces:**
- Consumes: new `LOCAL_AI_*` environment names.
- Produces: simultaneous cloud `.env` and local Qwen availability in one process.

- [ ] Change the launcher to inject only `LOCAL_AI_*` variables and document both providers.
- [ ] Run PowerShell 5.1/7 validation, full Rust/frontend suites, and production build.
- [ ] Start the combined app and verify switch state, both request payloads, unavailable behavior, mobile layout, and clean console in Chrome.
- [ ] Commit launcher/docs and final fixes.
