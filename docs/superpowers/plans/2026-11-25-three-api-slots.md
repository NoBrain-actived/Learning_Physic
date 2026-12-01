# Three-stage API pipeline

User-approved scope: independent analysis, generation and review credentials/model/base URL; old active environment backed up and fresh empty slots supplied. Remain in isolated lab; never change original project/global config.

Design: `.env` becomes lab source, `AI_PIPELINE_ENABLED=true`. Three named slots `ANALYZE`, `GENERATE`, `REVIEW` each have BASE_URL, MODEL, API_KEY, API_MODE, REASONING_EFFORT and TIMEOUT_SECONDS. Supported modes Responses, Chat Completions and actual Cline Responses for Xingchi. No legacy credential fallback. Existing legacy paths remain available when pipeline disabled. Shared typed pipeline serves both Three.js and SVG contracts: analyze to compact JSON, generate contract-specific project, review physics/code with optional complete replacement. Validate output locally before returning/rendering. Review calls once, no paid repair loops. Persist stage artifacts/metadata without keys.

1. Back up active `.env.xingchi` byte-for-byte (and `.env` if present); ignore private backups. Create fresh `.env` and tracked example.
2. Add slot parser/configuration status and HTTP transports with bounded responses and credential reflection protection. Local mock tests verify distinct URLs/models/keys, ordered calls, no calls with missing config, stage-specific failures and review replacement validation.
3. Adapt isolated Cline worker to select a named slot, preserve stage-specific effort and correct credentials. Use existing serialization to avoid profile races; no secrets in process arguments or diagnostics.
4. Connect both Three.js and SVG to shared pipeline and expose nonsecret slot readiness in `/api/status`; preserve legacy behavior behind explicit disabled flag.
5. Update launcher to load new environment without importing backups. Show missing slots in UI, document restart and protocols. Run Rust/Node/frontend tests, build, verify original checksums; start lab with empty slots (unconfigured, zero paid calls).

Completed. Verification: 50 Rust tests, 9 Node tests, 20 frontend tests passed; release and frontend builds passed. Loopback-only full app test exercised Three.js and SVG with six ordered requests to three independently authenticated mock providers. Real Cline CLI offline capture verified a 65k-character workspace context reaches the local test endpoint. Live port3001 checks confirmed all nine requested fields blank, API disabled, both generate endpoints reject missing config before any calls, and both UIs display missing slot names. Original source/env/Codex checksums and backup/source equality verified. No live paid API calls were made for this change because user will supply keys.

Code review addressed long Cline inputs via isolated workspace AGENTS.md (all tools still disabled), cleanup of private credential envelopes on every exit, and transport-specific effort validation. Active launcher is start-pipeline.ps1; old launcher forwards when .env exists.
