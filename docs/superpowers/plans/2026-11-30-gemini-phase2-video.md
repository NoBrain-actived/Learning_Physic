# Gemini Phase 2 Video Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Gemini Developer API image-to-video support to Phase 2 step 04.

**Architecture:** Extend the existing provider protocol switch rather than replacing the OpenAI adapter. Gemini uses Interactions v1beta, `x-goog-api-key`, and REST video extraction; OpenAI keeps its current `/videos` flow.

**Tech Stack:** Python `requests`, TypeScript UI, Python `unittest`, local fake HTTP server.

**Spec:** `docs/superpowers/specs/2026-11-30-gemini-phase2-video-design.md`

## Global Constraints

- Never expose or overwrite stored keys during tests.
- Never make a paid generation request in tests.
- Never auto-retry a model request.
- Keep Phase 1 and non-video slots unchanged.

## Review Focus

- Gemini header must be `x-goog-api-key`, never Bearer.
- A full `/v1beta/interactions` URL must normalize without duplication.
- Inline MP4 base64 and URI delivery must both be bounded and validated.
- Malformed/missing video output must stop with a sanitized error.
- Existing OpenAI JSON/multipart video behavior must remain green.

---

### Task 1: Gemini authentication and catalog probe

**Files:**
- Modify: `story_worker/test_media_routing.py`
- Modify: `story_worker/models.py`

**Interfaces:**
- Produces: provider-aware `session_for(cfg)` and endpoint normalization used by catalog and generation.

- [ ] Add failing tests for `x-goog-api-key`, no Bearer, and `/v1beta/models`.
- [ ] Run focused tests and observe the authentication failure.
- [ ] Implement the minimal provider-aware session and endpoint logic.
- [ ] Run focused tests to green.

### Task 2: Gemini Interactions video adapter

**Files:**
- Modify: `story_worker/test_adapters.py`
- Modify: `story_worker/models.py`

**Interfaces:**
- Consumes: `session_for(cfg)` and `endpoint(cfg, suffix)` from Task 1.
- Produces: Gemini branch in `api_video(prompt, image, out, cfg, aspect, progress)`.

- [ ] Add a failing local HTTP contract test for image input, response format, and inline MP4 extraction.
- [ ] Run it and observe the request going to the old `/videos` contract.
- [ ] Implement the minimal Interactions branch with bounded base64 decoding and explicit errors.
- [ ] Add and pass a URI/file delivery contract test.
- [ ] Re-run existing OpenAI adapter tests.

### Task 3: Step 04 UI and settings validation

**Files:**
- Modify: `story_worker/core.py`
- Modify: `web/src/story.ts`
- Modify: `README-PHASE2.md`
- Test: `web/src/app-state.test.ts` or a focused story UI test if present.

**Interfaces:**
- Produces: persisted protocol `gemini-interactions` and visible configuration guidance.

- [ ] Add a failing settings validation test for `gemini-interactions`.
- [ ] Add protocol option and provider-specific help/presets without auto-overwriting fields.
- [ ] Update documentation with exact URL, model and paid-tier note.
- [ ] Run Python, frontend and build verification.
