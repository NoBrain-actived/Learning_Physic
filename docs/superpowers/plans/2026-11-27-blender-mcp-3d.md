# Blender MCP 3D implementation

User authorizes implementing Blender 5.3 at D:/Blender_5.3 with an explicit 3D checkbox. Prior instruction opts out of repeated questions. Work only in lab; preserve all existing edits and original project/global settings.

Design: keep 2D default and existing validators; opt-in `use3d` selects a 3D contract, three-stage AI pipeline and Blender asset generation through actual MCP stdio tools. Blender uses isolated profile/socket 127.0.0.1:9877 and pinned installed mcp-for-blender 2.3.1. AI supplies bounded declarative geometry, not arbitrary Python. Trusted worker builds geometry via MCP, exports GLB with entity IDs and units; Three.js GLTFLoader displays it and existing time evaluator controls motion. Explicitly support xyz dimensions/rotation, z motion, composite primitive models. No claim of universal fluid/collision physics or production hosting.

1. MCP bridge task: isolated Blender bootstrap/launcher, MCP Python client with status and build CLI, actual initialize/tool calls/export test, no paid AI requests.
2. App task: dimension-aware validated scene contract, explicit API flag/prompt/pipeline selection, artifact serving/caching/project preservation, preflight before paid calls and owned process cleanup.
3. Viewer task: unchecked 3D checkbox, correct payload/cache invalidation, GLB loading and entity bindings/rotation/timeline, late-load cleanup and error handling; retain 2D and recording.
4. Verification: negative/positive 3D validator and API tests, offline AI fixtures through actual Blender MCP, GLB/viewport movement and 2D regression checks, update PROCESS.md and APP-NOTES.md with observed outcomes.

Ruling: 3D Blender assets are built from reviewed declarative geometry via trusted Python over MCP, rather than granting AI unrestricted Blender Python execution. This keeps app physics/entity IDs testable while adding real Blender geometry/export.

Completed: 87 Rust tests, 44 frontend tests, 6 bridge Python tests passed, release/frontend builds passed. Actual Blender5.3.0 MCP initialize/list_tools/execute/export verified. Full app loopback AI fixtures made exactly3calls then used real MCP/GLB/WebGL; 3Dcheckbox, timeline, 2Dreturn, SVGtransfer, and WebM8s verified without paidAI calls. Managed coldstart+CtrlC releases app andBlender ports. Reviewer issues addressed: nonempty absolute profilemarker, pinned wait/treecleanup order, floor XZ bounds, gamma conversion and transactionalGLBloading. Originalsource/env passed baseline; older globalCodex baseline hash differs and was not overwritten. No commits/reset of existing edits.
