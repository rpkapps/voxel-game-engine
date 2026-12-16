# Hand-made glTF test files

Written for `vx-fixtures`' glTF reader tests (`src/gltf.rs`, `src/lit.rs`); ours, no third-party
content. The `.gltf` files are written by hand; `make_bins.py` (standard library Python) writes
the `.bin` buffers and documents their layout.

| file | content |
|---|---|
| `triangle.gltf` | one triangle, no indices, node translation (1, 2, 3), material 0 `stone` |
| `cube.gltf` | unit cube, interleaved POSITION + NORMAL (`byteStride` 24), sides with u16 indices (material 0), top and bottom with u32 indices (material 1); node 0 (matrix: scale 2, translation (10, 0, 0)) with child node 1 (TRS: translation (0, 1, 0), 90° about +Y) holding the mesh, and root node 2 holding it again |
| `quad_u8.gltf` | a 1 × 2 quad of two triangles with u8 indices, no material, node scale (1, 2, 1), no `scene` property (scene 0 is used) |
| `transforms.gltf` | default scene 1; root node 0 with a general affine `matrix` (every entry non-zero) and two children: node 1 (TRS: translation, rotation by the quaternion (1, 2, 3, 4) / √30, scale (1.5, 0.25, 2)) holding the mesh, and node 2 (scale (−1, 1, 1)) with child node 3 (translation, 45° about +Z) holding it again; the mesh has a primitive with POSITION at `byteStride` 16 and accessor `byteOffset` 4, u16 indices and material 0, and one without indices with material 1; non-dyadic coordinates (`tests/gltf_crosscheck.rs`) |
