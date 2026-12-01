# Dynamic SimulationSpec and token-conscious provenance gates

User approved component-based dynamic simulation; prioritize low token usage and reject fabricated data. Absolute semantic non-hallucination cannot be guaranteed; implement deterministic numeric/unit/source gates, approved physics components and visible assumptions/unsupported cases. No paid model calls for development. Do not alter .env/model/key/effort settings, original project/global settings or existing unrelated edits.

Design: optional top-level `simulation` v1 alongside existing scene. Three.js renders either 2D or Blender3D, same Rapier3D WASM runtime (2D axis locks). Existing timelines stay compatible. Opt-in interactive generation appends a compact contract within current3slot calls; no fourth call. Component graphs can combine novel mechanical setups; no per-problem templates. Unknown physics returns no simulation and no misleading controls.

Schema agreed between tasks:
```
{version:1,engine:"rapier3d",quantities:[{id,label,value,unit,source:{kind:"given",quote}|{kind:"assumption",reason}}],
 gravity?:{magnitude:"quantity-id"},
 bodies:[{entityId,type:"dynamic"|"fixed",mass?:"qid",friction?:"qid",restitution?:"qid",damping?:"qid",initialVelocity?:{x?:"qid",y?:"qid",z?:"qid"},interactive?:boolean,collider?:"auto"|"box"|"sphere"|"cylinder"|"none"}],
 forces?:[{id,body,direction:{x,y,z},magnitude:"qid"}],
 joints?:[{id,kind:"rope"|"spring"|"spherical"|"revolute",a,b,anchorA:{x,y,z},anchorB:{x,y,z},length?:"qid",stiffness?:"qid",damping?:"qid",axis?:{x,y,z}}],assumptions?:[string]}
```
Units canonical kg,m,s,m/s,m/s2,N,N/m,kg/s,1,rad (runtime damping1/s). Given quotes must occur in original problem and contain matching numeric value+compatible unit, SI conversions computed locally; specific rest/zero phrases allowed. Assumptions require explicit reason and teacher acknowledgment; geometry/anchors and interpretation remain reviewable numerical-model assumptions. No expression eval, arbitrary code or arbitrary parameter paths. Positive finite limits/ref/unit checks; unsupported models rejected. Model review cannot bypass local validation.

Task1 focused worker owns frontend runtime/types/tests and pinned Rapier dependency only: world/component graph, local parameter bindings, gravity toggle, dynamic-body hold/move/release, seek/reset/replay, state/measurement readback, numerical safety/disposal. Root owns Rust schema/provenance guard and integration/prompt/token logic/UI/raycasting/renderer. Do not overlap files or revert others.

Task2 root backend: schema validation, fact citations, imports/cache integration, compact prompt appendix, per-stage optional output budgets with sensible existing-safe defaults and usage metadata; no auto paid retries or silent physics fallbacks.

Task3 root viewer: optional interaction checkbox, generated controls, provenance/assumption consent, original-state reset, experimental-state label, picked-body drag with camera suppression, timeline replay and model transforms, useful no-AI component demos of more than one graph. No HTTP or MCP calls for manipulating parameters/bodies.

Task4 tests and review: fake API anti-fabrication/unknown component/units mismatch, numeric known behavior (gravity off preserves velocity, springs/rope constraints), browser pick/hold/release/reset/no-network, legacy2D/Blender/video regressions. Update PROCESS/APP-NOTES with observed limits. Keep port3001 free after verification.
