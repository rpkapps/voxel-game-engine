# Listening set 1: modal impact synthesis prototype (research, not engine output)

**What this is.** Ten short renders from the research prototype described in
`docs/research/08-audio-synthesis.md` §3. Each one strikes a solid with a small sphere. The
vibration modes were computed with voxel finite elements, the radiation per mode with a boundary
element solve, and the contact force with a coupled Hertz model, band-limited by 16× oversampling.
The prototype is Python/numpy. **It is not the engine's audio code**, which does not exist yet.

**How to listen.** Use headphones or good speakers at a moderate fixed volume. Each file was
normalised to −3 dBTP true peak, so **loudness is not comparable between files**; see
`gains_applied_dB.json` for the gain each file received. Format: 48 kHz, mono, 32-bit float WAV.

**What the renders are *not*.** They are dry: no room, no reverb, no distance, no spatialisation,
heard 1 m from the object in free field. Real in-game sounds go through the propagation system in
`docs/research/09-audio-propagation.md`. A dry, anechoic, close-up impact always sounds more
"clinical" than the same impact heard in a room. Judge the *character of the object* (does it
sound like stone, wood, steel, glass?), not the space.

| File | Object | Strike | What to listen for |
|---|---|---|---|
| `01_granite_block_raw_impulse` | granite block 24×12×12 cm | ideal impulse, 2 m/s equivalent | **Deliberately wrong baseline**: a raw impulse excitation, the classic "procedural click". Compare it with 03. |
| `02_granite_block_hertz_v0.5` | same | 11 g sphere, 0.5 m/s, Hertz contact | gentle tap |
| `03_granite_block_hertz_v2` | same | 11 g sphere, 2 m/s | medium knock; should be less harsh than 01 |
| `04_granite_block_hertz_v6` | same | 11 g sphere, 6 m/s | hard hit; brighter, because faster impacts have shorter contact |
| `05_granite_block_hertz_v2_other_point` | same | as 03, different contact point | same object, different strike point: the colour should differ subtly from 03 |
| `06_oak_plank_hertz_stone_v3` | oak plank 80×10×2 cm | 38 g sphere, 3 m/s, two-way coupled contact | wooden knock with a low body resonance (~123 Hz) |
| `06b_oak_plank_..._UNCOUPLED_wrong_energy` | same | same, **uncoupled** contact | **Deliberately wrong**: it puts 110 % of the impact energy into the plank, which is physically impossible. Compare it with 06. |
| `07_steel_bar_hertz_v1.5` | steel bar 40×2×2 cm | 7 g sphere, 1.5 m/s | long metallic ring (~11 s decay) |
| `08_glass_pane_hertz_v1` | glass pane 30×20×1 cm | 5 g sphere, 1 m/s | glassy ring (~2.5 s decay) |
| `09_gravel_pour_on_granite_slab` | granite slab 60×60×6 cm | 243 pebbles of 4–10 mm, 1093 contacts | many-impact pour onto a resonant slab, with pebble-pebble clicks |

**Correction (sizes).** An earlier version of this table gave the granite block, oak plank and
granite slab sizes wrongly: it read voxel counts as centimetres. The sizes above are now correct and
match `docs/research/08-audio-synthesis.md` §1 and §3.

**Known weaknesses the realism critique predicts you may hear**
(`docs/research/critiques/audio-realism.md` §1.1). These renders use *elastic* contact and
*free-hanging* objects, so expect them to sound cleaner and more bell-like than reality:
- Real stone and metal corners dent or crush at these speeds, which adds "crunch" and shortens the
  contact. Elastic contact leaves the crunch out.
- The slab in `09` rings like a free-hanging slab (about 1 s at 452 Hz). A slab built into a floor
  would die away roughly 11x faster.
- Each file is peak-normalised, so you cannot judge how loud a hit is or how loudness changes with
  impact speed.

If you hear exactly these problems, it confirms the critique, and the planned design fixes them.

**Objective checks** (re-verified independently when these files were committed): all files are
48 kHz mono float32; no NaN/Inf; DC offset under 1e-5; every file starts at exactly 0; true peak is
−3 dBTP by construction. The prototype's own per-mode decay times match their targets within 0.2 %
(one mode −6.7 %, in 05). The Hertz renders start 111–133 dB below peak; the raw impulse starts
17.7 dB below. Full numbers: `analysis.jsonl` and `manifest.json`.

**Known limitations.**
- There is no residual/continuum noise layer in the granite renders (`continuum_energy` = 0).
- Absolute loudness is not calibrated against recordings.
- The models for water, fire, wind and explosions are not prototyped yet.

**Feedback wanted.** Write anything you hear: "too pingy", "sounds like a toy", "stone sounds like
ceramic", "glass too long", "gravel sounds like rain". Notes per file number are ideal.
