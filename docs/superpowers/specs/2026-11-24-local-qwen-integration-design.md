# Local Qwen Integration Design

## Intent

Run Physics Studio without paid AI by reusing the strongest general-purpose model already installed with iContent: `Qwen3-4B-Q4_K_M.gguf`. The integration must require no model copy, bind only to localhost, and start from the normal project script.

## Chosen approach

`scripts/start.ps1` launches iContent's bundled `llama-server.exe` on `127.0.0.1:11435`, waits for `/health`, sets the Rust process to use its OpenAI-compatible API, then builds and runs Physics Studio on port 3000. A `finally` block stops only the llama process created by the script.

Rust sends the existing scene contract as a strict JSON Schema and disables Qwen thinking. This mode is controlled by configuration so other OpenAI-compatible providers retain the existing `json_object` request.

## Constraints

- iContent root defaults to `D:\Youtube\Tools\iContent-0.6.1\iContent` and may be overridden with `ICONTENT_ROOT`.
- Model and server paths must be validated before starting.
- llama-server binds only to `127.0.0.1:11435`, uses context 8192 and one slot.
- Local credentials are the non-secret placeholder `local`; the existing ignored `.env` is not overwritten.
- Startup failure must stop with an actionable Vietnamese error.
- Cloud-provider behavior and the demo mode must continue to work.

## Alternatives considered

- Rust-managed lazy process: saves VRAM while idle but adds Windows process lifecycle complexity and a cold start on the first request.
- Calling iContent Python per request: uses its helper directly but reloads the model, depends on iContent's virtual environment, and is slower and more fragile.

## Validation

Automated tests verify the strict request body, schema fields, and non-strict fallback. A real end-to-end request must start the bundled Qwen model and return a Rust-validated physics scene.
