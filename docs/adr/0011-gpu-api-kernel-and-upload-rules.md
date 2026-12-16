# ADR 0011: GPU API, kernel and upload rules

- **Status:** Accepted (D16–D19, D21–D23, R3; D15 is owned by ADR 0008). Binding model (O13)
  is **Proposed — default segmented storage buffers sized by the adapter's
  `max_storage_buffer_binding_size`, in force until B-BIND** (M8). ADR 0022 L33 confirms this
  default; 128 MiB is the segment size only where the adapter reports wgpu's default limit.
- **Date:** 2026-12-15
- **Decides:** D16, D17, D18 (rendering side), D19, D21, D22, D23, ruling R3, O13 default.
- **Crate:** `vx-gpu` is the only crate that imports wgpu (ADR 0003); kernels' CPU twins live in
  `vx-raycast`.

## Context

- **API.** wgpu 31 with naga/WGSL; compile cost is confined to `vx-gpu` (ADR 0003). wgpu 31.0.1's
  `request_device` returns one `(Device, Queue)`; async compute and transfer queues are reachable
  only through `as_hal` [READ c-gpu F4].
- **Binding limits** [READ c-gpu M4, wgpu-types/wgpu-hal 31.0.1]: 128 MiB and 8 storage buffers
  per stage are wgpu's default limits; the hal reports min(maxStorageBufferRange, 2 GiB − 1) on
  Vulkan and 2 GiB − 1 on DX12; `BUFFER_BINDING_ARRAY` is Vulkan-only; non-uniform indexing needs
  a further feature. Under defaults only 2–4 bindings × 128 MiB = 256–512 MiB remain for the pool
  [EST c-gpu M4], below LOW's 0.6 GB world allocation. Non-uniform descriptor indices compile to
  waterfall loops on AMD [SNIPPET c-gpu M4].
- **Wave width.** Polaris (RX 580, LOW) supports subgroup size 64 only; 02's 8×4 workgroups run
  as one wave64 with 32 active lanes [MEAS c-skep §2.1, M5]. Wave64 costs 5–11% more lane-steps
  than wave32 [MEAS c-skep §2.2]. lavapipe's subgroup size is 8, so lavapipe cannot reveal this.
- **Registers.** Prototype `vx_trace`: 36 VGPRs → 7 waves/SIMD on polaris10; inner voxel step 54–61
  instructions across polaris10 / navi10 / navi33 [MEAS c-skep §2.1].
- **Uploads.** Serialized cost of a full per-frame budget on one queue [EST c-gpu F4]:
  LOW 8 MB ≈ 0.65 ms (PCIe 3 ×16); MID 16 MB ≈ 1.3 ms (PCIe 4 ×8) or ≈ 2.5 ms (PCIe 3 ×8);
  HIGH 32 MB ≈ 1.3 ms. `queue.write_buffer` of 16 MB is a CPU memcpy of ≈ 1.6 ms on the
  submitting thread [EST c-gpu F4].
- **Bytes per ray** [MEAS c-gpu E5]: primary 23–41 B, incoherent unbounded 142–542 B; incoherent
  rays are bandwidth-bound on small-L2 parts and iGPUs (c-gpu M7).
- **GPU edit operators (02 N2).** The field-cut upload is ≈ 33 MB, not 720 MB; the GPU operator
  costs ≈ 7.5 ms on a GTX 1060 vs ≈ 2.7 ms to upload 33 MB [EST c-gpu M9]. A WGSL mirror of every
  `EditOp` would be a second bit-exact implementation.
- **Tier forks.** ≈ 6 forked features × 3–4 presets = 18–24 validated paths (c-eng E7).
- **lavapipe** runs a 2²⁰-ray DDA dispatch including device creation in 0.17–0.25 s [MEAS c-eng X9]:
  fast enough for routine golden tests. WGSL allows reassociation, fusion, flushed subnormals and
  assuming no infinities or NaNs [READ c-eng X10].

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| API | **wgpu 31** (+ `as_hal`); raw `ash` | ash 4 crates vs wgpu 86 [MEAS B-0001]; wgpu gives DX12/Metal/Vulkan and naga | **wgpu**, `ash` only via `as_hal` (D16) |
| Workgroup | 8×4 = 32; **64 invocations (8×8)** | 32-lane groups idle half a Polaris wave [MEAS c-skep] | **64** (R3, D22) |
| Binding model | binding arrays; **few large segmented storage buffers** | arrays Vulkan-only, AMD waterfall [c-gpu M4] | **Segments (Proposed, O13)** |
| Upload path | `write_buffer`; **mapped staging ring**; transfer queue | 1.6 ms memcpy for 16 MB [EST c-gpu F4] | **Staging ring**; transfer queue behind B6 |
| Upload budget unit | MB; **µs of copy time** | one queue; PCIe ×8 MID cards [c-gpu F4] | **µs**, MB caps as second guard (D21) |
| Edit path | GPU mirror operators; **CPU-authoritative + upload** | ≈ 33 MB field cut [EST c-gpu M9] | **CPU + upload** (D23) |
| Tier algorithms | per-tier forks (02 N8, 04 §6.6); **one algorithm, scaled parameters** | 18–24 paths (c-eng E7) | **One algorithm** (D18) |

## Decision

### 1. API (D16)

- wgpu 31 with naga and WGSL, single queue. `ash` is used only through `as_hal`, per extension,
  behind a measured need (e.g. a transfer queue after B6).
- `vx-gpu` owns: device, WGSL preprocessor and hot reload, staging ring with a µs budget,
  segmented buffers, timestamp queries. It has compiled doc-tests for every wgpu call pattern
  used (c-eng E13).

### 2. Frame structure (D17; SYN §5.1)

P0 upload (staging ring) → P1 scatter / structure maintenance (chunk distance-field segments) →
P2 dynamic bodies and characters as OBB proxies rasterised into the visibility buffer (02 N7) →
P3 primary trace (`vx_trace`) into the visibility buffer → P4 resolve and materials → lighting
(ADR 0014) → P5 TAAU → P6 particles / water surface / smoke → P7 post (AgX), UI. The renderer
consumes whole epochs and interpolates E(N−1)..E(N) (ADR 0006 §6). Amended by ADR 0021 §7: it
freezes a transition and switches to it only when its uploads are resident.

GPU budgets are SYN §5.2's [ALLOC] table (e.g. P3 3.0 / 2.0 / 1.0 / 0.8 ms for LOW / MID / HIGH /
HIGH-120); every value is an estimate until B1 and B-L6 run.

### 3. Kernel rules (D19, D22, R3)

- Workgroups are 64 invocations; screen-space kernels use 8×8 tiles (R3).
- Every GPU traversal kernel has a CPU twin in `vx-raycast` that defines it; a kernel and its twin
  change in the same commit. Class F rules (ADR 0002 §5) apply to both; Class I kernels are
  bit-exact.
- WGSL may not rely on infinities, NaNs, subnormals or operation order (c-eng X10): guarded
  reciprocals, explicit comparison order in traversal, finiteness asserts in the CPU twin.
- B-ISA gates every hot kernel in CI: no spills and ≥ 5 waves per SIMD on Polaris (ADR 0004 §7).
- GPU work never writes simulation state (ADR 0002 §1). GPU cosmetic simulation (sparks, dust,
  smoke) is presentation only.

### 4. One algorithm per feature (D18)

Each feature has one algorithm on all tiers, scaled by parameters (rays per tile, pool size,
resolution, reservoir count). A tier-exclusive algorithm needs a benchmark showing the scaled
algorithm cannot meet the LOW budget, and an ADR. 02 N8 (1.25 cm occupancy on HIGH) is rejected; a
finer voxel would be the build-time constant everywhere (c-eng E7). HIGH-120 uses MID-class
lighting parameters (D18).

### 5. Uploads (D21)

- Decoders and the edit path write directly into a staging ring of mapped `MAP_WRITE` buffers
  (wgpu `StagingBelt`-style, 3 × the per-frame cap); one `copy_buffer_to_buffer` per contiguous
  block; payload copies before table
  patches in the same submission (05 §6.5). `queue.write_buffer` is not used for bulk data.
  Amended by ADR 0021 §7.4: decoders and the renderer, from a frozen transition, write there.
- The budget is µs of measured copy time per adapter (timestamps around the copy). The byte caps
  8 / 16 / 32 MB per frame remain a second guard.
- The budget controller is presentation-only and deterministic for captures (c-gpu F4).
- Extraction and bake deltas outrank streaming (ADR 0006 §6). Every simulation→GPU stream has a
  work meter and a share of the budget (c-gpu M10).
- A dedicated transfer queue (via `as_hal`) is added only if B6 shows copy time > 0.5 ms p99 on
  the graphics queue.
- On integrated GPUs, direct writes into pool memory are allowed (c-gpu L1).

### 6. Edits (D23)

02's GPU edit operators are dropped. Edits are applied on the CPU and uploaded (ADR 0010).

### 7. Binding model (O13, Proposed)

- Default: as few, as large storage-buffer segments as the adapter allows, requesting the
  adapter's `max_storage_buffer_binding_size`. Hot traversal data (chunk nodes, occupancy) goes in
  the first segment where possible.
- The 128 MiB × default-limits path is kept and tested for lavapipe and conformance (c-gpu M4).
- Segment size: ADR 0019 L17 sets 128 MiB segments as the GPU pool default (wgpu 31's default
  `max_storage_buffer_binding_size`) and keeps larger segments where the adapter allows them under
  O13 (B-BIND), Proposed. Narrowed by ADR 0022 L33: the default above stands; 128 MiB is the
  segment size on adapters that report only wgpu's default (lavapipe, WebGPU conformance).
- B-BIND rule: binding arrays are adopted only if they save ≥ 10% of P3 on all three vendors.

## Consequences

**Positive**

- One GPU code path per feature; LOW is exercised as the same algorithm as HIGH.
- Upload cost is controlled in the unit that matters (time on the single queue).
- CPU twins make GPU kernels testable here.

**Negative**

- Upload copies serialize with the frame until a transfer queue exists.
- Every GPU kernel costs a CPU twin.
- The segment size differs between real adapters and lavapipe; both paths need tests.

**Follow-ups**

- B-ROOF: bytes per ray vs ALU per ray; bandwidth-bound kernels get format-compaction priority.
- Shader permutation inventory per preset (c-eng E7).
- D18 vs 04 §6.6's per-tier lighting algorithms: see ADR 0014.

## Verification

- **B-ORACLE-1** (0 Class I mismatches; Class F only at oracle ties), **B-ISA** in CI,
  **B-GOLD-1+** — M3 exit gates (1)–(3); M3 gate (5) is this ADR.
- **B6** (upload path), **B-BIND** (O13), **B1** (P3 ≤ 3.0 ms LOW at 720p, ≤ 2.0 ms MID at 1080p;
  on failure 02 §8.1 fallbacks in order), **B-ROOF** — M8.
- `cargo test -p` of any simulation crate never builds wgpu (B-ARCH-3).

## Supersedes / Related

- Supersedes 02 §6.2.4 (8×4 workgroups), 02 N2 (GPU edit operators), 02 N8 (HIGH-only fine
  occupancy), 02 P0's `write_buffer` staging, 05 §6.4's fixed 128 MiB segments as the only path.
- Related: 0002, 0003, 0004, 0006 (allocator, epochs), 0008 (traversal), 0014 (lighting),
  0015 (bodies).
