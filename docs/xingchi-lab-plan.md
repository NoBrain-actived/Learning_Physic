# Isolated Xingchi / Cline experiment

The user explicitly requires preserving the original Physics Studio source and OpenAI configuration. This is an independent Git clone at `D:\physics-studio-xingchi-lab`; never write to `D:\physics-studio-rust` or global Cline/Codex configuration. The lab uses port 3001 and `.env.xingchi`, not the original `.env`.

Approach: use the real Cline CLI with a locally pinned installation and explicit isolated config/data/hooks directories. Do not impersonate Cline by changing a direct HTTP request's User-Agent. Cline will generate only the existing declarative Three.js JSON contract. Deny filesystem/shell/browser/MCP tools; accept only completion. No hidden fallback or automatic paid retry loops. If the provider still rejects genuine Cline, preserve diagnostic evidence and clearly report it.

- [x] Install local Cline CLI; establish isolated provider/settings files using dummy credentials before storing any real key.
- [x] Verify actual Cline can reach Xingchi with the configured key, without printing credentials or changing user-wide settings.
- [x] Add lab-only Three.js provider adapter and launcher. Preserve the old OpenAI HTTP adapter in this clone too.
- [x] Test output parsing, tool denial, limits, redaction and lifecycle; run an actual scene request if the connection succeeds.
- [x] Verify original Git status/HEAD and original `.env`/Codex config hashes still match the baseline. Document exact successes and limitations.

Validation: the minimal live Cline request returned `{"ok":true}`. The first full scene hit the wrapper's log budget because Cline repeats accumulated streaming text; that parser bug is fixed with a regression test. A subsequent full request received no output in 180 seconds and aborted. A final 300-second test is recorded separately; connection success must not be presented as verified end-to-end video generation. The lab uses the CLI-supported minimum retry setting of 1, not invalid 0.

Read-only review findings (inherited CLINE_BIN_PATH and parent-first timeout cleanup) were corrected and re-reviewed. Original source/env/Codex hash verification passed.

Final live attempt also timed out at 300 seconds (`run timed out after 300s`), job `34ef1722-24f3-4b5e-bd83-f44f1588d98c`. No further paid retries were made. End-to-end scene generation remains unverified due to upstream response timeout; the isolated experiment and diagnostics are available for review.
