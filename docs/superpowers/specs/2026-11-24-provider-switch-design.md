# API / Local Provider Switch Design

## Intent

Let the user choose a strong cloud API or the free local Qwen model for each analysis without restarting Physics Studio. API keys remain server-side, and a failed selected provider never silently falls back to the other provider.

## Chosen approach

Rust owns two independent provider configurations. Existing `AI_*` variables remain the cloud configuration; new `LOCAL_AI_*` variables describe llama.cpp. `POST /api/analyze` accepts `{ problem, provider: "api" | "local" }`, validates that the selected provider exists, and calls only that provider. `/api/status` exposes availability and model names but no credentials.

The composer gets a compact two-option segmented switch above the problem input: `API · mạnh và nhanh` and `Local · miễn phí`. API is the default when available, otherwise Local. The browser remembers a valid choice, disables unavailable choices with a reason, and locks the switch during an active request.

## Constraints

- Never send cloud credentials to the browser or logs.
- Preserve the existing cloud `.env` format and generic `json_object` behavior.
- Local Qwen keeps strict schema, disabled thinking, non-secret placeholder handling, and localhost-only CORS.
- No automatic fallback after a provider failure.
- The demo endpoint remains provider-independent.
- The control must be keyboard accessible and responsive.

## Alternatives considered

- Two Physics Studio processes on separate ports: simpler backend but the switch requires navigation/reload and duplicates application state.
- Browser-direct provider calls: rejected because cloud keys would be exposed and Rust scene validation bypassed.
