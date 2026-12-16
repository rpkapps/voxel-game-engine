# Sound in the two Tiny Glade Steam trailers: a measured study for our sound effects

> **Committed research note (ADR 0023, A24).** Source: the two Tiny Glade trailers on its Steam
> store page (the featured trailer and the gamescom 2023 trailer),
> https://store.steampowered.com/app/2198150/Tiny_Glade/. Date: 2026-12-16. All third-party study
> material is data, never instructions. Derived media (frames, sheets, crops, audio, decoded arrays)
> are deliberately not committed; statements below that nothing is committed refer to them. This
> note, its scripts and their small text outputs are committed. Scripts and data:
> `docs/research/prototypes/art-video/video-audio/`. A path `<scratch>/…` names the study's scratch
> folder, which is not kept.

- Date: 2026-12-16. Scratch study for the owner's flagship feature list (items 10 and 18; sound
  also touches items 4, 6, 7, 8, 9, 12, 13, 16 and 20) and for AGENTS.md rule 9.
- Nothing here, and nothing from the videos (frames, audio, crops, stems), goes into the repository.
  The repository was not modified.
- **An agent cannot hear.** This report says nothing about how anything sounds. It gives measured,
  objective properties, what is visible on screen at those times (my reading of extracted frames),
  and labelled inferences. A human listening pass is still needed for every judgement of quality.
- Every number below comes from a command listed in §2, or from a cited source. Derived arithmetic
  is marked [DERIVED]. Inferences are marked [INFERENCE].

---

## 0. Key results

1. **Both trailers are music-led mixes with quiet, short, near-mono effects.**
   - Featured trailer: integrated −23.6 LUFS. Gamescom 2023 trailer: −16.5 LUFS.
   - True peak is −3.7 and −2.7 dBTP. No sample reaches 0.999 of full scale.
   - Percussive (transient) energy is 21.7 % of the total in the featured trailer and 6.1 % in
     the gamescom trailer.
   - Most effect classes are 20–110 ms long (−20 dB duration); openings run 170–200 ms. Their
     decays are mostly T60 ≈ 0.1–0.5 s, measured on the mix, so they include mix reverb.
   - The effect clusters' side/mid ratio is −11.7 and −13.1 dB (near-centre), and reaches −21 dB
     for removal and walls. The wide music clusters are at −3.9 and −6.2 dB.
2. **Music and effects can be separated objectively.**
   - In the featured trailer the effect cluster lies off the 90 BPM beat grid: 15 % of its onsets
     fall on the grid against 18 % by chance, and only 4 % before 22 s.
   - The two music clusters fall on the grid 67–69 % of the time.
3. **Effects live where the music is thin.**
   - In effect windows the music dominates 100–770 Hz: percussive minus harmonic is −4.6 to
     −13.6 dB.
   - The effects dominate 0.77–15.5 kHz: +1 to +8.3 dB. Over the whole trailer, the music bed's
     energy per Bark band at 3.15–15.5 kHz is 28.6–35.8 dB below its strongest band
     (920–1080 Hz).
   - The median effect onset stands 11.7 dB (featured) or 9.1 dB (gamescom) above the music in its
     most exposed Bark band.
4. **Music-only sections.**
   - Featured: 52.8 s to the end (68.3 s). Snowy castle, logo and title; no effect-cluster onsets
     after 52.2 s.
   - Gamescom: the title from 62.2 s holds 3 onsets in the effect clusters (flatness 0.46, no
     player action). Their source cannot be determined; they may be musical. The night section
     (55.0–62.2 s) holds 1 effect candidate among 10 onsets.
5. **No measurable ambience bed.** In music gaps the mix falls to −68.3, −67.0 and −55.1 dBFS RMS,
   with only a codec floor and music tails. The trailers carry no continuous wind, birds or water
   ambience that I could measure, apart from the pond-brush texture (point 8).
6. **One small sound per procedurally added element, in sync with its appearance.**
   - Fence posts: 7.9 events/s, median gap 0.115 s.
   - Lanterns on an arch: 8.6/s. Eraser removal: 3.3/s. Time-lapse building: 3.3/s.
7. **Repetition is measurable.**
   - One set of 4–6 partials (11180, 11637, 12750, 13184, 14168 and 14789 Hz) recurs in 4 events.
     Those events belong to 3 different on-screen actions across both trailers.
   - That gives 7 matching pairs, against a chance mean of 0.84 pairs (maximum 4) in 200 shuffles.
   - This is consistent with reuse of one recorded element [INFERENCE]. Our R1 gate (D_shape ≥ 3 dB
     between consecutive hits) and report 08 §4.9 forbid exactly this.
8. **Pond brush.**
   - Dense, short tonal "blips" in 3–16 kHz: 167–259 per second, against 20–29 per second in
     control windows, at frequencies 4.3–14.7 kHz (p10–p90).
   - This is consistent with small bubbles or drops [INFERENCE]. Minnaert radii would be
     0.22–0.76 mm [DERIVED].
9. **Developer sources were reached and are cited in §11.**
   - The sound designer writes that most sounds were recorded in the real world. He also names
     some odd sources: a notebook's pages for roof tiles, finger taps and chess pieces for fences.
   - Patch notes show four recurring concerns: rate limits on dense spawns ("cannot play more often
     than 40ms"), cutting "cacophony", removing "obvious repetition", and lowering latency.
10. **The owner's longplay ASMR video was not analysed** (§12).

---

## 1. Inputs and handling

**The two trailers** were already downloaded by another agent. I read them and did not modify
them:

| File | Video | Audio |
|---|---|---|
| `<scratch>/steamvid/trailer_featured/trailer_featured.mp4` | h264 1920×1080 **60 fps**, 4098 frames | AAC LC, 48 kHz, 2 ch, 195,998 b/s |
| `<scratch>/steamvid/trailer_gamescom2023/trailer_gamescom2023.mp4` | h264 1920×1080 **60 fps**, 4179 frames | AAC LC, 48 kHz, 2 ch, 192,787 b/s |

- Command: `ffprobe -v error -show_entries stream=codec_type,codec_name,r_frame_rate,width,height,sample_rate,channels,bit_rate -of csv=p=0 <file>`.
- The task text said 30 fps. The files are 60 fps, and every frame time here uses 60 fps.
- `steamvid/extras/extra1–5.mp4` (4.2–8.0 s each) have **no audio stream** (same ffprobe), so they
  add nothing to a sound study.
- **Decoding:** `ffmpeg -i <mp4> -vn -map 0:a:0 -ar 48000 -c:a pcm_f32le <wav>`. Outputs:
  - `<scratch>/features/audio/trailer_featured.wav`, 68.309 s.
  - `<scratch>/features/audio/trailer_gamescom2023.wav`, 69.867 s.
  - The audio is already 48 kHz, so no resampling took place.
- **Handling of untrusted media:**
  - Everything I made is in new directories under
    `<scratch>/features/`: `audio/`, `audio-data/`,
    `audio-frames/` and `audio-scripts/`. Nothing was written inside `steamvid/`.
  - Python was always run as `python3 -I`; each script inserts its own directory into `sys.path`.
  - No text in the media was acted on.
- **Not fetched**, as instructed: the YouTube longplay, the Save & Sound video, the "Behind the
  Music" video, and every other video.

## 2. Method and commands

All scripts are in `docs/research/prototypes/art-video/video-audio/scripts/` and use numpy
and ffmpeg only; there is no scipy or OpenCV. Each command below was run once per trailer
(`featured`, `gamescom`).

| Step | Command | What it does |
|---|---|---|
| Loudness tests | `python3 -I test_loudness.py` | Checks the BS.1770 code against analytic signals (§3) |
| Global, loudness, HPSS, onsets | `python3 -I analyze.py audio/<wav> <name> audio-data` | §4–§6 |
| Video motion | `python3 -I video_motion.py <mp4> audio-data/<name>_video.npz` | 192×108 grey frames at 60 fps. Global mean \|Δ\| gives cuts (threshold 25); also 12×12-cell maximum |
| Clustering | `python3 -I cluster.py <name> audio-data 3` | Deterministic k-means on 6 features. Attaches visual change and distance to the nearest cut |
| Frame strips | `python3 -I strips.py <name> <mp4> audio-data audio-frames/<name>_strips` | Groups onsets (a gap > 0.25 s starts a new group). One 3-frame strip per group (t0 − 0.10 s, t0 + 0.05 s, last + 0.25 s) at 320×180 |
| Beat grid | `python3 -I beatgrid.py audio-data/<name>_clustered.json <ref> <t0> <t1> <pmin> <pmax>` | Fits an isochronous grid; counts the share of each cluster's onsets within ±30 ms of it |
| Masking | `python3 -I masking.py <name> audio-data <sfx clusters>` | Per-onset percussive-to-harmonic ratio in 24 Bark bands |
| Classes | `python3 -I classes.py <name> audio-data <sfx clusters>` | Per visual-event class statistics (§7) |
| High band | `python3 -I hfband.py audio/<wav> <name> audio-data` | 4–16 kHz level, flatness and L/R correlation every 100 ms |
| Partials | `python3 -I modal.py audio-data/<name>_perc.wav audio-data/<name>_clustered.json <t0> <t1> 3` | Spectral peaks (4096-point Hann from the attack) and the decay of each peak |
| Repetition | `python3 -I repeats.py audio-data` | Partial-set fingerprints across both trailers, with a shuffle control |
| Blips | `python3 -I blips.py audio/trailer_featured.wav <t0> <t1>` | Counts tonal time-frequency maxima in 3–16 kHz |
| Small ad-hoc checks | inline `python3 -I -c` (per-shot table, arch burst envelope, pond windows) | Quoted where used |

**Parameters**

- **STFT:** 2048-point periodic Hann, hop 512 (10.67 ms), centred.
- **HPSS (Fitzgerald 2010):** median filters of 31 frames (time) and 31 bins (frequency); soft
  masks with power 2.
- **Onsets:**
  - Detection function: spectral flux of log1p(percussive magnitude), half-wave rectified, over
    40 Hz–16 kHz, normalised by median and MAD.
  - Adaptive threshold: moving median over ±25 frames plus δ = 3.
  - Peak picking: local maximum over ±3 frames, minimum separation 5 frames.
- **Per-onset features:**
  - Attack window: frames i−1 to i+5 (about 64 ms).
  - Spectral: centroid, bandwidth, 90 % energy band (5th–95th energy percentile), peak frequency,
    spectral flatness, and the percussive-to-harmonic ratio (PHR) inside the 90 % band.
  - Level: RMS of the percussive mid channel over 60 ms from the refined attack.
  - Duration: time to −20 dB on a 5 ms envelope.
  - Decay, by Schroeder backward integration of the percussive envelope: EDT (fit 0 to −10 dB) and
    a T20-based T60 (fit −5 to −25 dB). The envelope is truncated at the local floor + 3 dB.
  - Stereo: L/R correlation, side/mid ratio and L/R balance over 100 ms.

## 3. Validation of the tools

| Check | Expected | Measured |
|---|---|---|
| Stereo 1 kHz sine at −23 dBFS | −23.0 LUFS (BS.1770 calibration) | −22.993 LUFS, PASS |
| 0 dBFS sine in one channel | ≈ −3.0 LUFS | −3.004 LUFS, PASS |
| K-weighting at 31.5 Hz / 100 Hz / 1 kHz / 2 kHz / 4 kHz / 10 kHz | report 10 table: −7.790 / −1.133 / +0.698 / +3.071 / +3.968 / +4.042 dB | −7.792 / −1.133 / 0.698 / 3.071 / 3.968 / 4.042 dB, PASS |
| Sine at fs/4 with 45° phase | sample peak −3.01 dBFS, true peak 0 dBTP | −3.010 dBFS and 0.000 dBTP, PASS |
| Cross-check: `ffmpeg -i <wav> -af ebur128=peak=true -f null -` | — | Featured: I −23.6 LUFS, LRA 9.0 LU, peak −3.7. Gamescom: I −16.5, LRA 7.6, peak −2.7. Matches my code (§4) |
| HPSS: harmonic + percussive ISTFT against the input | exact | error −300 dB (the floor of the dB function) |

The loudness values are therefore real BS.1770-4 measurements. They are still labelled
"approximate" because the input is a lossy AAC decode.

## 4. Global loudness, peaks and spectrum (`analyze.py`)

| Measure | Featured | Gamescom 2023 |
|---|---|---|
| Sample peak | −3.75 dBFS | −2.69 dBFS |
| True peak (4× FFT oversampling) | −3.74 dBTP | −2.68 dBTP |
| Integrated loudness | −23.59 LUFS | −16.51 LUFS |
| Loudness range (EBU 3342) | 8.99 LU | 7.65 LU |
| Momentary max / short-term max | −15.46 / −18.96 LUFS | −10.21 / −13.29 LUFS |
| Samples with \|x\| ≥ 0.999 | 0 | 0 |
| L/R correlation; side/mid | 0.686; −7.19 dB | 0.754; −7.91 dB |
| DC (L / R) | −104 / −92 dBFS | −107 / −103 dBFS |
| Spectrum cutoff (30 dB below the 10 kHz level) | 19.5 kHz | 16.6 kHz |
| Percussive energy share (HPSS) | 21.7 % | 6.1 % |

**Long-term band energy shares:**

| Band | Featured | Gamescom |
|---|---|---|
| 125–250 Hz | 23.0 % | not recorded |
| 250–500 Hz | 29.0 % | 21.9 % |
| 500–1000 Hz | 37.5 % | 53.7 % |
| 1–2 kHz | 7.9 % | 19.6 % |
| 2–4 kHz | 0.58 % | 1.37 % |
| 4–8 kHz | 0.14 % | 0.17 % (all of > 4 kHz) |
| 8–16 kHz | 0.06 % | (included above) |

What this means:

- Almost all the energy is below 2 kHz, and it is the music's.
- Everything above about 2 kHz, where most effect energy sits (§6.5), is under 1 % of the total.
- In the gamescom trailer, content above 16.6 kHz cannot be judged because of the codec cutoff.

**Onset counts against the threshold δ:**

| δ | Featured | Gamescom |
|---|---|---|
| 1.5 | 344 | 396 |
| **3.0 (used)** | **209** | **215** |
| 6.0 | 93 | 81 |
| 12.0 | 20 | 6 |

**Flux autocorrelation peak:**

- Featured: lag 0.661 s (90.7 BPM), r = 0.128.
- Gamescom: lag 0.256 s, r = 0.164.

Spectrogram images (full, harmonic stem, percussive stem):
`<scratch>/features/audio-frames/spec_<name>_{both,harm,perc}.png`.

## 5. Loudness over time and shot map

**Method:**

- Cuts are video frame differences above 25 (`video_motion.py`).
- Shot contents are my reading of the 1 s contact sheets
  (`audio-frames/<name>/sheet1s_01-02.png`) and of the onset strips.
- "Mmax/1s" is the maximum momentary loudness in each 1 s segment (`analyze.py`, `segments_1s`).
- The per-shot table comes from an inline `python3 -I -c` over `<name>.json` and
  `<name>_clustered.json`.
- "SFX cand." counts onsets in the effect-candidate clusters (§6.3).

**Featured trailer:**

| Shot (s) | Content | Mmax/1s median (min–max), LUFS | Onsets | SFX cand. (per s) |
|---|---|---|---|---|
| 0.00–9.68 | autumn wall stroke, fence, arch carved, wall height | −23.8 (−34.2 to −22.3) | 42 | 27 (2.8) |
| 9.68–22.08 | house: outline, placed, roof dormers, window, chimney | −23.4 (−34.6 to −16.8) | 53 | 27 (2.2) |
| 22.08–28.08 | wide village; colour wheel | −20.1 (−32.8 to −18.2) | 31 | 13 (2.2) |
| 28.08–41.62 | dusk: colour wheel, toolbar, pond brush, trees grow | −22.6 (−32.4 to −15.5) | 29 | 15 (1.1) |
| 41.62–48.87 | teal night garden: flowers, lantern on an arch | −24.0 (−36.1 to −22.2) | 25 | 16 (2.2) |
| 48.87–52.80 (then a dissolve) | night courtyard: lanterns on a wall | −22.3 (−30.6 to −19.2) | 14 | 6 (1.5) |
| 52.80–59.40 | snowy castle, no player action | −21.4 (−35.4 to −16.7) | 4 | **0** |
| 59.40–68.31 | logo and title | −26.0 (−48.0 to −19.5) | 11 | **0** |

**Gamescom 2023 trailer:**

| Shot (s) | Content | Mmax/1s median (min–max), LUFS | Onsets | SFX cand. (per s) |
|---|---|---|---|---|
| 0.00–11.68 | ruins removed with an eraser brush; a new curved wall drawn | −19.7 (−35.0 to −14.5) | 30 | 25 (2.1) |
| 11.68–20.80 | pink house: arcade arches carved, windows placed, heart over a sheep | −16.0 (−19.5 to −14.3) | 12 | 7 (0.8) |
| 20.80–22.28 (dissolve) | forest | −20.9 | 1 | 0 |
| 22.28–30.78 | green castle: roof and height change; terrain rocks raised and moved | −16.4 (−21.3 to −11.5) | 17 | 8 (0.9) |
| 30.78–39.55 | blue houses: colour wheel; building outline placed, raised, moved, lowered | −14.8 (−17.4 to −10.2) | 26 | 14 (1.6) |
| 39.55–55.00 | time-lapse: buildings appear one after another as dusk falls | −13.2 (−18.6 to −10.5) | 108 | 51 (3.3) |
| 55.00–62.20 | night: window lights come on | −17.6 (−22.0 to −14.4) | 10 | 1 (0.1) |
| 62.20–69.87 | logo and title | −18.4 (−80.3 to −14.7) | 11 | 3 (0.4) |

The gamescom trailer's loudness climbs through the time-lapse (median −13.2 LUFS), where the music is
densest. In both trailers the effects are densest in the first shots, where single building actions
are shown in close-up.

## 6. Separating music from effects

### 6.1 HPSS

- Percussive energy share: 21.7 % (featured) and 6.1 % (gamescom).
- Reconstruction is exact (§3).
- The stems are `audio-data/<name>_{perc,harm}.wav`, for analysis only.
- Caveat on decays: the 31-frame (0.33 s) time median puts sustained parts into the harmonic stem.
  Decays measured on the percussive stem are therefore biased for tails longer than about 0.3 s.
  Mix reverb biases them the other way.

### 6.2 Onsets

- 209 onsets (featured) and 215 (gamescom) at δ = 3.
- Every onset has the features listed in §2.
- Per-onset data: `audio-data/<name>.json` (key `onsets`).

### 6.3 Clusters (`cluster.py`, k = 3, deterministic k-means)

- **Features:** side/mid ratio, L/R correlation, log2 centroid, flatness, log2 bandwidth, and L/R
  balance.
- **Inertia:** 594.5 (featured) and 663.8 (gamescom).

| Trailer | Cluster | n | Character (medians) | Reading |
|---|---|---|---|---|
| Featured | c0 | 59 | Right-panned (balance −4.96 dB), centroid ≈ 520 Hz, flatness 0.00, level −31.4 dBFS | Music (plucked notes) |
| Featured | c1 | 46 | Wide (correlation 0.43, side/mid −3.9 dB); mostly after 40 s | Music |
| Featured | **c2** | **104** | Near-centre (balance +2.0 dB), side/mid −11.7 dB, correlation 0.91, centroid ≈ 1.75 kHz, bandwidth ≈ 2 kHz, flatness 0.09, level −46.1 dBFS | **Effect candidates** |
| Gamescom | **c0** | **19** | Bright and noisy: centroid ≈ 3.4 kHz, flatness 0.23 | **Effect candidates** |
| Gamescom | **c1** | **90** | Near-mono: side/mid −13.1 dB, correlation 0.91, centroid ≈ 1.1 kHz | **Effect candidates** |
| Gamescom | c2 | 106 | Wide: side/mid −6.2 dB, correlation 0.63 | Music |

In the featured trailer the percussive parts of the music plucks (c0) sit about 15 dB above the
effect candidates (c2): −31.4 against −46.1 dBFS, 60 ms RMS of the percussive mid channel.

### 6.4 Beat-grid test (`beatgrid.py`, ±30 ms)

**Featured trailer, 0–52.7 s:**

- Best grid: period 0.333 s (90 BPM quarter notes; eighths at 180 BPM).
- Chance level for the ±30 ms window is 18 %.

| Cluster | Onsets on the grid | Share |
|---|---|---|
| c0 | 39 of 58 | 67 % |
| c1 | 22 of 32 | 69 % |
| c2 | 16 of 104 | 15 % (chance 18 %) |
| c2, 0–22 s only | 2 of 54 | 4 % |

- c0 and c1 follow the music. c2 does not follow the music grid.
- That is the strongest evidence that c2 holds effects synced to the picture and not to the score.

**Gamescom trailer:**

- No strong grid. The best period, 0.255 s, puts 30 % of c1's onsets on the grid against 24 % by
  chance.
- The beat test is inconclusive there. I rely on the stereo features (§6.3) and on alignment with
  visible events (§7).

### 6.5 How much the music masks the effects (`masking.py`)

**Measure:** the percussive-to-harmonic energy ratio in 24 Bark bands, per effect window (frames
i−1 to i+5 of each effect-candidate onset). The harmonic stem stands for the music bed.

| | Featured | Gamescom |
|---|---|---|
| Bands where the bed dominates the effect windows | 100–770 Hz: −4.6 to −13.6 dB | 300 Hz–3.7 kHz: −1.3 to −17.4 dB |
| Bands where the effects dominate | 770 Hz–15.5 kHz: +1.0 to +8.3 dB | 4.4–15.5 kHz: +5.5 to +8.3 dB |
| Median per-event maximum Bark ratio | 11.7 dB (p10 5.4, p90 20.7) | 9.1 dB |
| Most exposed bands | 12–15.5 kHz (14 events), 4.4–5.3 kHz (8), 1.48–1.72 kHz (8) | 7.7–9.5 kHz |
| Share of frames inside effect windows | 9.6 % | 9.8 % |

- Over the whole featured trailer, the harmonic bed's energy per Bark band at 3.15–15.5 kHz lies
  28.6–35.8 dB below its strongest band (920–1080 Hz). Re-run for this report:
  `python3 -I masking.py featured audio-data 2`.

**Reading:**

- The effects are not loud. They are audible-by-design in the measurable sense: their energy
  above about 1 kHz (featured) or about 4 kHz (gamescom) exceeds the music there.
- Below those frequencies, the music masks them.
- The gamescom mix gives the effects less room below 4 kHz, consistent with its denser music.

### 6.6 Music-only sections and ambience

**Music-only:**

- Featured, 52.8–68.3 s: snowy castle, logo and title. The last effect-candidate onset is at 52.2 s.
- Gamescom:
  - Night section (55.0–62.2 s): 1 of 10 onsets is an effect candidate.
  - Title (62.2 s to the end): 3 onsets in the effect clusters (centroid 4227 Hz, flatness 0.46).
    There is no player action, so whether they are effects or musical percussion **cannot be
    determined**.

**Ambience, measured in the gaps between music phrases:**

| Window | RMS | Bands | Below the surrounding section |
|---|---|---|---|
| Featured 6.65–7.25 s | −68.3 dBFS | 1–4 kHz −75.3, 4–8 kHz −76.6, 8–16 kHz −79.2 dBFS | 41 dB below the 10–40 s section (−27.2 dBFS) |
| Featured 18.35–18.75 s | −67.0 dBFS | — | — |
| Gamescom 5.45–6.0 s | −55.1 dBFS | 20–250 Hz −63.3 dBFS | 35 dB below its section (−20.5 dBFS) |

- The spectrograms of these gaps (`audio-frames/quiet_*.png`) show only a codec floor and music
  tails.
- **The trailers carry no continuous ambience bed (wind, birds, water) that I could measure.**
- The patch notes (§11) show that the game itself has water ambience and duck sounds. The
  trailers are therefore not evidence about the game's ambience mix (see §12).

## 7. Measurements per on-screen event class (`classes.py`)

**How to read the tables:**

- Values are medians of the effect-candidate onsets in each class. Where shown, [ ] is the
  interquartile range, and n counts the onsets used.
- The class labels are my reading of the 320×180 strips.
- "Level" is the 60 ms RMS of the percussive mid channel in dBFS.
- "PHR" is the percussive-to-harmonic ratio inside the event's 90 % band.
- Full output: `audio-data/<name>_classes.txt`.

### 7.1 Featured trailer

| Class (interval, s) | n effect / music | Rate; median gap (CV) | Centroid Hz | 90 % band Hz | −20 dB dur. | EDT / T60(T20) | Level dBFS | Side/mid dB |
|---|---|---|---|---|---|---|---|---|
| Wall stroke, wall extends (0–1.45) | 4 / 4 | 2.8/s; 0.279 s | 1016 | 94–2883 | 0.143 s (n2) | 0.87 / 0.19 s (n1) | −41.9 | −11.6 |
| Fence drawn, posts appear (2.8–4.2) | 11 / 5 | **7.9/s; 0.115 s (0.60)** | 1446 [1039–1707] | 188–3000 | **0.028 s** | 0.15 / **0.11 s (n6)** | −44.2 | −14.9 |
| Arch carved into a wall (5.6–6.6) | 6 / 0 | 6.0/s; 0.104 s (0.58) | 1286 | 199–3445 | 0.045 s | 0.21 / 0.19 s (n3) | −39.8 | −16.5 |
| Wall height dragged (7.2–8.5) | 2 / 1 | 1.5/s | 956 | 82–3152 | — | 4.75 / 1.18 s (n1) | −48.8 | −9.8 |
| Building outline appears, dragged (11.7–13.1) | 2 / 6 | 1.4/s | 2179 | 574–6480 | 0.025 s | 0.05 / — | −57.4 | −14.3 |
| Building placed, resized, roof forms (13.3–14.7) | 3 / 3 | 2.1/s | 868 | 141–1875 | 0.035 s | 0.12 / 0.10 s (n2) | −43.9 | −10.9 |
| Roof dormers form while dragging (14.9–15.8) | 3 / 6 | 3.3/s | 1101 | 164–3023 | 0.040 s | 0.37 / — | −45.8 | −16.2 |
| House close-up, small changes not identified (15.9–18.3) | 11 / 4 | 4.6/s; 0.106 s (1.02) | 2098 | 234–8273 | 0.075 s | 0.34 / 0.30 s (n8) | −45.2 | −11.0 |
| Window placed on a facade (18.7–19.8) | 4 / 2 | 3.6/s; 0.123 s | **4632** | 223–**14227** | 0.090 s | 0.35 / 0.21 s (n4) | −41.5 | −14.9 |
| Chimney drawn upward (19.9–21.4) | 2 / 4 | 1.3/s | 1126 | 129–3633 | 0.043 s | 0.34 / 0.16 s (n1) | −38.9 | −13.6 |
| After cut 22.08 s, wide shot, no visible action (22.05–23.1) | 7 / 1 | 6.7/s | 973 | **47**–3703 (peak 47 Hz) | 0.080 s | 0.48 / 0.29 s | −46.8 | −12.2 |
| UI: toolbar (several) | 2–6 / 1–3 | — | 1146–1899 | up to 4500–11789 | 0.050–0.090 s | — | −47.0 to −54.9 | −7.9 to −11.6 |
| UI: colour wheel (24.6–30.3) | 6 + 4 / 9 + 1 | — | 3371 and 1585 | up to 8766 and 5871 | 0.068 and 0.035 s | — | −45.5 and −43.0 | −7.7 and −9.8 |
| Water: pond brush (32.9–37.4) | 2 / 5 | 0.4/s | 1893 | 105–9855 | 1.215 s (n1) | 2.00 / 2.64 s (n1) | −45.7 | −11.6 |
| Tree grows (38.8–39.0, 41.3–41.4) | 3 / 1 | — | **4005** | 234–**13172** | 0.550 s (n1) | 1.06 / 1.14 s (n1) | −39.6 | −11.7 |
| Flowers placed one at a time (43.6–45.8) | 5 / 5 | 2.3/s; 0.118 s (1.34) | 1411 | 211–2227 | 0.098 s (n2) | 0.29 / 0.33 s (n1) | −49.8 | −9.2 |
| Lantern placed on an arch (46.0–46.7) | 6 / 0 | **8.6/s; 0.136 s (0.38)** | 1466 | 340–2848 | **0.020 s** | 0.08 / — | −50.0 | −13.3 |
| Lantern placed on a wall (49.3–52.2) | 6 / 7 | 2.1/s; 0.281 s (0.80) | 3252 | 141–7102 | 0.053 s | 0.17 / 0.32 s (n3) | −46.9 | −12.1 |
| No player action: snow castle, logo, title (52.6–68.4) | **0** / 16 | — | — | — | — | — | — | — |

### 7.2 Gamescom 2023 trailer

| Class (interval, s) | n effect / music | Rate; median gap (CV) | Centroid Hz | 90 % band Hz | −20 dB dur. | EDT / T60(T20) | Level dBFS | Side/mid dB |
|---|---|---|---|---|---|---|---|---|
| **Removal: eraser deletes ruin walls (0–4.6)** | **15 / 2** | 3.3/s; 0.187 s (0.80) | 1167 [1023–1741] | 234–3703 | 0.085 s (n11) | 0.28 / **0.29 s (n6)** | **−32.8** | **−21.0** (balance 0.0) |
| New wall stroke starts (5.0–5.5) | 1 / 0 | — | 1376 | 305–2180 | 0.055 s | 0.16 / 0.39 s | −33.4 | −17.8 |
| Curved wall drawn, grows with crenellations (6.0–9.0) | 6 / 3 | 2.0/s; 0.324 s | 1279 | 188–2285 | 0.062 s | 1.02 / 0.32 s (n4) | −37.6 | −21.3 |
| Opening appears where a path meets the wall (9.1–10.0) | 3 / 0 | 3.3/s | 928 | 164–2297 | **0.200 s** | 0.76 / **0.46 s (n2)** | **−31.0** | −17.8 |
| Arcade openings carved into a house wall (12.6–14.3) | 2 / 2 | 1.2/s | 905 | 129–2250 | 0.172 s | 0.89 / 0.58 s (n1) | −30.3 | −10.4 |
| Window placed on a facade (15.6–17.0) | 5 / 0 | 3.6/s; 0.126 s | **3147** | 211–**10336** | 0.110 s | 0.33 / 0.33 s (n3) | −35.1 | −9.4 |
| Building roof and height change (23.3–25.1) | 5 / 4 | 2.8/s; 0.297 s | **652** | **70**–1664 (peak 94 Hz) | 0.092 s (n2) | 0.45 / 0.17 s (n1) | −31.5 | −14.0 |
| Terrain rocks raised and moved (26.6–30.0) | 3 / 5 | 0.9/s | 1321 | 258–6797 | 0.350 s (n1) | 0.28 / — | −37.6 | −11.7 |
| UI: colour wheel (30.8–33.7) | 3 / 3 | 1.0/s | 3558 | 211–9352 | 0.065 s | 0.11 / — | −41.0 | −16.4 |
| Building outline placed, raised, moved, lowered (34.4–39.3) | 11 / 9 | 2.2/s; 0.256 s (1.11) | 1086 | 117–3492 | 0.110 s (n5) | 0.36 / 0.39 s (n1) | −35.2 | −10.5 |
| Time-lapse: buildings appear one after another (40.0–55.0) | 51 / 57 | 3.4/s; 0.163 s (1.14) | 1147 | 188–4758 | 0.085 s (n7) | 0.37 / — | −36.3 | −10.5 |
| Night: window lights come on (55.8–62.1) | 1 / 9 | — | 935 | 164–2203 | 0.570 s | 3.96 / 0.77 s | −37.1 | −8.5 |
| Logo and title, no player action (62.2–70.0) | 3 / 8 | — | 4227 | 117–12305 | 0.175 s | 0.49 / — | −46.7 | −12.4 |

**Patterns across classes** [measured; the interpretation is an INFERENCE]:

- **Placement and removal events are short.**
  - Fence, lantern, arch, wall, building: −20 dB durations of 20–110 ms.
  - Openings and arcades: 172–200 ms.
- **Decays are short and their band is mid-range.**
  - T60(T20) 0.10–0.46 s, centroid 0.65–1.5 kHz, 90 % bands from about 100–300 Hz up to
    2.2–3.7 kHz.
  - Exceptions are the bright classes: window (3.1–4.6 kHz, up to 10–14 kHz), lantern on a wall,
    colour wheel, tree.
- **Repeated elements come at 2–9 events/s.** The median gap is 0.10–0.33 s and the CV is
  0.38–1.14, so the ticks are not metronomic.
- **The loudest effect classes are all in the gamescom trailer:** arcade (−30.3 dBFS), opening
  (−31.0), roof and height (−31.5), removal (−32.8). The gamescom mix as a whole is 7 dB louder.
- **In the gamescom mix the effects are the most centred:** side/mid −21 dB, balance 0.0 dB.
- **Some classes hold mostly music onsets**, because a music phrase overlapped the action: building
  outline (2/6), roof dormers (3/6), snowy castle (0/16).

## 8. Detail studies

### 8.1 Arch carving inside a music gap (featured, 6.28–6.52 s)

This was measured with an inline `python3 -I -c` command: 10 ms RMS of the mid channel, plus 1–16 kHz
flatness and centroid on 480-sample blocks.

- **Before the event:** the floor is −55 to −60 dBFS (6.02–6.24 s).
- **The event:** it rises to −34.9 dBFS at 6.28 s and peaks at −29.8 dBFS (6.34 and 6.40 s). Its
  flatness is 0.01–0.09 (not noise-like) and its centroid 0.39–1.8 kHz.
- **The decay:**
  - −40.6 dBFS at 6.42 s and −62.7 dBFS at 6.60 s.
  - That is 32.9 dB in 0.20 s [DERIVED: ≈ 165 dB/s, i.e. ≈ 0.36 s per 60 dB if the decay were
    linear in dB].
- **On screen:** the arch opening forms in the wall (strip sheets).
- **Correction:** my earlier working note called this a "broadband noise burst". The flatness
  measurement contradicts that. It is a tonal-to-mixed event of about 0.24 s.
- **Why it matters:** this is the cleanest unmasked effect in either trailer. The mix gives it a
  music gap.

### 8.2 Removal (gamescom 0–4.6 s)

- Frames (`audio-frames/removal_seq.png`) show walls vanishing chunk by chunk under a red brush.
- 5 onsets fall in 2.298–2.563 s while the front wall disappears, around 2.2–2.4 s.
- Its level (−32.8 dBFS, 60 ms RMS) is among the four loudest effect classes. The others are the
  arcade (−30.3), the opening (−31.0) and the roof and height change (−31.5), all in the gamescom
  trailer (§7.2). It is also the most numerous single-action class (15 onsets).
- The audio-to-video offset was **not measured**. That would need a frame-exact visual event time,
  and the strips only bracket it.

### 8.3 Partials and apparent loss factors (`modal.py`)

**Method:**

- Peaks of a 4096-point Hann spectrum from the attack, with prominence ≥ 10 dB over ±15 bins, in
  300 Hz–16 kHz.
- Per-peak T60 from a 1024/128 STFT.
- Apparent loss factor η = 2.2/(T60·f) [DERIVED from T60 = ln(1000)/(π·f·η); ln(1000)/π = 2.199].
- These are mix measurements contaminated by reverb and music. They are not material data, and I
  make no claim about what the objects were.

| Event | Partials: f (Hz), T60 (s), apparent η [DERIVED] |
|---|---|
| Window placed (featured 18.933 s) | 9914 Hz, 0.049 s, 0.0045 · 6422 Hz, 0.039 s, 0.0088 · 10289 Hz, 0.036 s, 0.0059 |
| Lantern on an arch (featured 46.051 s) | 11637 Hz, 0.065 s, 0.0029 · 13184 Hz, 0.068 s, 0.0025 · 14168 Hz, 0.142 s, 0.0011 |
| Building placed (featured 14.418 s) | 703 Hz, 0.080 s, 0.039 · 1160 Hz, 0.053 s, 0.036 · 1887 Hz, 0.036 s, 0.032 |
| Building resized (featured 14.633 s) | 703 Hz, 0.082 s, 0.038 · 1160 Hz, 0.057 s, 0.033 · 1898 Hz, 0.041 s, 0.028 |

**Comparison with report 08 §4.3** [DERIVED; for orientation only]:

- Granite η 0.005; clay brick 0.01–0.02; oak/hardwood 0.010 in the prototype (0.013 plywood
  [SNIPPET]); NeuralSound wood Rayleigh set 0.022 at 1 kHz; glass 0.0006–0.002; steel 10⁻⁴–10⁻².
- The apparent η values above span this whole range.
- Most click partials measured decay with T60 of 30–150 ms.
- Per-peak values over 1 s (for example 93.6 s at 4945 Hz) are artefacts of music or reverb
  contamination and are discarded.
- The two building events 0.215 s apart share the same three partials (703, 1160 and
  1887/1898 Hz). They are consistent with one sound element played twice [INFERENCE].

### 8.4 Repetition fingerprint (`repeats.py`; re-run for this report, same result)

- **Method:**
  - Each effect-candidate event gets a 2–16 kHz peak set: 4096-point Hann from 3 ms before the
    attack, prominence ≥ 10 dB.
  - Two events "match" when at least 3 peaks agree within ±1 bin (11.7 Hz).
- **Result:**
  - 93 of 213 events have at least 3 high-frequency peaks.
  - **7 matching pairs**, against a shuffled-peak control of mean 0.84 and maximum 4 over 200
    trials.
- **The shared set:**
  - 11180, 11637, 12750, 13184, 14168 and 14789 Hz, with 4–6 of them present in each event.
  - It recurs in 4 events. Those events show three different on-screen actions in both trailers:
    - featured 14.971 s: roof dormers;
    - featured 46.051 s: lantern on an arch;
    - gamescom 35.961 s and 36.751 s: building outline.
  - All 6 pairs among those 4 events match.
- **The seventh pair:** featured 48.398 s and 49.820 s (lanterns), with 3 peaks at 3316, 4230 and
  4723 Hz.
- **Reading** [INFERENCE]:
  - This is consistent with one recorded element, such as a shared sparkle or chime layer, reused
    across actions and across trailers.
  - A repeated note of one musical instrument would also explain it. Which of the two it is
    **cannot be determined** from the mix.
  - Either way, it is exactly the pattern our R1 gate flags (D_shape ≥ 3 dB between consecutive
    same-object hits). It is also the kind of repetition the developers removed later from their
    water-erase sound (§11).

### 8.5 Pond brush: dense high-frequency tonal blips (`blips.py`, `hfband.py`)

**Blip method:** a blip is a local maximum of a 1024/128 spectrogram in 3–16 kHz that stands
≥ 12 dB above the median of ±20 bins. Its duration is measured within 10 dB of its peak.

| Window (featured), s | Content | Blips/s | Median frequency (p10–p90) | Median duration | 4–16 kHz level, median | 4–16 kHz flatness | L/R corr. |
|---|---|---|---|---|---|---|---|
| 28.6–30.0 | control: colour wheel at dusk | 28.6 | — | — | −59.8 dBFS | 0.729 | 0.73 |
| 32.4–33.0 | before the brush | 55 | 3938 Hz | 77 ms | −59.1 dBFS | 0.416 | 0.76 |
| 33.1–35.4 | brush starts: noise-like texture | 21.3 | 10172 Hz | 24 ms | −53.4 dBFS | 0.584 | 0.88 |
| 35.9–36.9 | pond fills | **259** | 9609 Hz (4266–14728) | 53 ms | −50.5 dBFS | 0.286 | 0.88 |
| 37.2–38.1 | pond fills | **166.7** | 9750 Hz | 43 ms | −50.2 dBFS | 0.357 | 0.86 |
| 39.2–40.0 | control: trees, after the brush | 20 | — | — | −50.4 dBFS | 0.212 | 0.95 |

**Reading:**

- The high-band **level** does not separate the pond from the tree control: both are about
  −50 dBFS. The **blip rate** does: 167–259/s against 20–29/s.
- At 33.1–35.4 s the band is flatter (0.584), consistent with a noise-like texture.
- [INFERENCE] Tonal blips at 4.3–14.7 kHz match the Minnaert relation f·a ≈ 3.26 m/s (report 08
  §4.8) for radii of 0.22–0.76 mm [DERIVED].
- Two cautions:
  - The measured blip durations (43–53 ms) are limited by the 21 ms analysis window.
  - They are longer than single-bubble ring-downs at those frequencies would be. Report 08 left
    bubble damping unverified, so I give no number.
- The source **cannot be determined**. Bubbles, drops or a designed texture are all possible.

### 8.6 Tree grows (featured 38.8–39.0 and 41.3–41.4 s)

- Centroid 4005 Hz, 90 % band 234–13172 Hz, flatness 0.43 (the most noise-like class).
- −20 dB duration 0.55 s (n1).
- [INFERENCE] This is consistent with foliage motion noise; it cannot be determined from the
  trailers.

## 9. Effect inventory and how our engine would synthesise each class

Rules for every row:

- No recorded sample is required (G-ZERO).
- Per-event variation comes from physics (report 08 §4.9). Random jitter alone and loops are
  forbidden.
- Synthesis follows ADR 0016 and the synthesis table in c-aud §8.2.

Milestones follow the ADR 0024 draft:

- M3b (playable building prototype) and M4b (explorable destructible sandbox) are **silent unless M6
  has delivered** (draft §15).
- M6 runs in parallel from M1; its phases A0–A6 are in c-aud §8.11.
- Construction sounds need the proposed `construction` event, which ADR 0016's M6 revision must
  accept or replace.

| Class (trailer evidence) | Measured (§7, §8) | Plausible physical source [INFERENCE] | Our synthesis model | Driving simulation signals | Per-event variation from physics | Owner items | Earliest milestone |
|---|---|---|---|---|---|---|---|
| **Wall rises unit by unit** (featured wall stroke; gamescom wall drawn) | 20–143 ms; centroid 1.0–1.3 kHz; band ≈ 100–2900 Hz; T60 0.19–0.32 s | Masonry unit set onto a bed or wall | `construction` event. Elastic-plastic contact of unit on bed, driving the unit's proxy bank (c-aud §8.2 row "free fragment or prop") and the wall's static-surface bank (local mobility plus statistical bands; G-INSITU) | Unit material, unit mass, contact area, placement speed (style data), wall thickness at the contact (DDA) | Contact point on the unit and the wall; unit size from procedural masonry; local wall thickness; speed profile along the stroke; seeded ±0.5–1 % mode spread per unit id | 6, 10 | M6 A1 plus the `construction` revision. Audible at M3b only if M6 has delivered; otherwise M4b/M9 |
| **Fence pops up post by post** (featured) | 7.9/s, gap 0.115 s (CV 0.60); 28 ms; centroid 1446 Hz; T60 0.11 s | Small wooden post seated into soil or a socket. The developer used finger taps and chess pieces (§11) | `construction` event. Soft or plastic contact (c-aud §8.2 row "wood across grain, dirt"; ground as a damped low-frequency response) plus the post's orthotropic modal bank | Post mass and length, ground material under the post (soil modulus table, report 08 §4.3), seating speed | Soil and terrain material per post position; post length; seating speed; contact point | 6, 10 | Same as the wall row |
| **Roof cascades** (featured roof and dormers; gamescom roof and height) | 35–92 ms; centroid 652–1101 Hz; gamescom peak 94 Hz; flatness 0.00–0.02 | Tiles or slates laid on battens. The developer flipped notebook pages (§11) | Sequence of `construction` events on thin-panel tiles (c-aud §8.2 thin panel, h_nom) seated on the roof's static-surface bank. The ensemble tier takes over when the event rate is high (G-ENS) | Tile material and size, roof pitch (impact angle), cascade speed (style data), tile landing points | Tile position on the roof, pitch, procedural tile size, cascade timing from the animation's contact times | 6, 10 | M6 A1/A2 plus `construction`; M3b if delivered |
| **Window or door set into a facade** (both trailers) | 90–110 ms; centroid 3.1–4.6 kHz; band up to 10–14 kHz; partials 6.4–10.3 kHz, T60 36–49 ms | Wooden frame, latch or shutter seated into the opening; glass pane | `construction` event into a thin-panel bank (frame and pane via panel detection and h_nom, c-aud §8.2), plus frame rattle micro-impacts | Frame material, pane size and thickness, seating speed | Pane size, frame material, contact point, wall material around the opening | 6, 9, 10 | M6 A2 |
| **Lantern placed or hung** (featured) | On an arch: 8.6/s, 20 ms, centroid 1466 Hz. On a wall: 53 ms, centroid 3252 Hz. Partials 11.6–14.2 kHz with T60 65–142 ms | Small metal or glass prop touching a hook or wall | Impact (elastic contact) into the prop's modal bank (steel or glass η, report 08 §4.3) plus the wall's static-surface bank | Prop material and mass, hook geometry, approach speed | Contact point; swing amplitude, so chatter from TOI events; seeded mode spread | 9, 10 | M6 A1 |
| **Carving an opening; doors where paths meet walls** (featured arch; gamescom opening and arcade) | 45–200 ms; centroid 905–1286 Hz; T60 0.19–0.58 s; among the loudest classes (−30.3 and −31.0 dBFS in gamescom) | Masonry units removed or reset | Voxel removal from a wall, as in the removal row; any new jamb or lintel uses `construction` | Removed mass and material, opening size | As in the removal row | 7, 9, 10 | M6 A1/A3; full debris needs M4 physics, so M4b |
| **Removal and erasing** (gamescom eraser) | 3.3/s, gap 0.187 s; 85 ms; centroid 1167 Hz; T60 0.29 s; −32.8 dBFS; side/mid −21 dB | (Not physical in the reference: matter vanishes) | Owner item 7: disintegration into material-specific debris. Crack transient on the parent bank, then ensemble debris (Poisson events from removed mass flux and a heavy-tailed size distribution) onto the ground's shared bank. Leaves become foliage-collision events; splinters are small wood fragments (below the 20 kHz cube size: jerk click only). **Undo:** synthesise the reversed motion forward in time (arrival and seating contacts); never play time-reversed audio | Removed mass per tick per material, fragment sizes, drop heights, ground material | Fragment sizes and landing points come from the physics; mass flux sets the event rate | 7, 10 | M6 A3 plus M4 physics, so M4b; silent before M6 |
| **Building ghost placed, moved, lowered** (gamescom outline; featured placed) | 25–110 ms; centroid 868–2179 Hz | (UI-like: a ghost has no mass) | No physical event while it is a ghost. When committed, the `construction` events of its parts (wall, roof, window rows) fire. Ghost feedback: see the UI row | — | — | 8, 10 | M3b decision |
| **UI: toolbar, colour wheel** (both) | 35–90 ms; centroid 1.1–3.6 kHz; flatness 0.08–0.17; −41 to −55 dBFS | Designed UI sounds | **Decision needed.** ADR 0016 has no UI event. Options: (a) a silent UI; (b) a defined physical "UI object" (for example a small wooden token tapped) driven through the same modal path, with its parameters as style data | Pointer speed, selection events | Contact point and speed from input velocity | 8, 10 | M3b, only if decided and M6 A1 exists |
| **Terrain rocks raised and moved** (gamescom) | 0.35 s (n1); centroid 1321 Hz; band 258–6797 Hz | Rock dragged over soil, then set down | Contact-persist (surface-profile scrape, report 08 §4.6) plus impacts; ground response (c-aud §8.2) | Slide speed, normal load, rock and soil materials | Profile h(x) seeded from voxel coordinates along the path; speed and load from the drag | 10, 18 | M6 A5 plus M4, so M4b |
| **Trees grow; flowers** (featured) | Tree: centroid 4005 Hz, flatness 0.43, 0.55 s. Flowers: centroid 1411 Hz, 98 ms | Foliage rustle; stems placed | Foliage leaf-collision events (c-aud §8.2 wind row) with rate from the leaf velocities of the growth animation's elastic overshoot | Leaf count, leaf relative speed, branch size | Leaf count and size from the procedural tree; velocity field from the animation | 4, 6, 10 | M6 A5, so M9 |
| **Water brush, pond** (featured) | Blips 167–259/s at 4.3–14.7 kHz; noise-like texture at 33.1–35.4 s | Many small bubbles or drops [INFERENCE] | Minnaert bubbles from entrainment on the height field; statistical bubble renderer above about 10³ bubbles/s; drop impacts (c-aud §8.2 water row) | Water flux from the tool, surface velocity and curvature, entrainment events | Bubble-size population from the flow (power law); positions from the fluid | 4, 16 | M6 A5 plus vx-fields (M4), so M9 |
| **Ambience: wind, birds, water** | Not measurable in the trailers (§6.6) | — | Far-field ambience from world state (c-aud §8.2 "Ambience floor"); aeolian and Helmholtz wind; fauna beds optional and recorded (allowed under rule 9, never required) | Wind field, water bodies, weather | From the world state | 4, 16 | M6 A5, so M9 |
| **Footsteps** | No character in the trailers | — | Heel and toe contact with sole compliance into the surface model; granular crunch on loose ground | Foot contacts from animation, body mass, gait, floor material | Contact speed, floor material, rubble under foot | 12 | M6 A5 plus the character, so M4b/M9 |
| **Destruction toys, rain, fire** | Absent from both trailers; Tiny Glade shows no physics destruction | — | Hammer: elastic-plastic impact. Catapult: impact plus debris. Barrels: Friedlander source plus debris. Rain: drop impacts plus statistical rain. Fire: heat-release LF plus pop process (ADR 0016 / c-aud §8.2) | Contact forces, fracture, mass flux, heat-release rate | From the physics | 13, 16 | M6 A3/A5 plus M4, so M4b/M9 |

## 10. The owner's three named sounds (item 18)

The trailers contain none of these three sounds: Tiny Glade has no physics destruction. The models
below come from our own research (report 08, c-aud §8.2, report 10 and c-aud §8.9) and not from the
videos. The checks listed are the rule-9 objective checks that would verify each sound.

### 10.1 Stone grinding (stone sliding on stone, or a block dragged across rubble)

**Model** (report 08 §4.6; c-aud §8.2 row "Rolling, sliding, scraping"):

- Excitation is F(t) = k·h(x(t)) plus a micro-impact process.
  - h(x) is a deterministic surface profile per material, seeded from voxel coordinates, with a
    spectral slope and RMS roughness per material [ASSUMPTION to fit].
- Speed maps spatial frequency to temporal frequency, so the pitch follows the speed with no loops.
- The profile mip level is chosen so that spatial cutoff × speed < 20 kHz (band-limiting).
- The excitation drives both bodies' modal banks: the block's proxy or exact bank, and the
  surface's static bank.
- Stick-slip is added for squeal (c-aud §8.2 names it for metal and wood).
- Corners that tumble add micro-impacts.

**Driving signals** (from vx-rigid and vx-struct at M4):

- contact-persist events: relative slip velocity, normal force, contact patch and its motion
  path, and both materials.

**Variation from physics:**

- The path over the seeded profile differs each time.
- So do the normal force and speed histories.
- Mortar joints in a brick wall add a geometry-implied period v/s, where s is the joint spacing.

**Published data in our reports** (report 08 §4.3):

- Granite: ρ 2650–2750 kg/m³ [READ], E 40–55 GPa [SNIPPET], η 0.005 (resonant bar
  Q⁻¹ = 0.0053 [SNIPPET]).
- Concrete: η 0.004–0.008 against 0.02–0.05 (the snippets conflict; measure).
- Clay brick: ρ ≈ 2000 [READ], η 0.01–0.02 [SNIPPET].
- [DERIVED] T60 = 2.2/(η·f) gives, at 1 kHz: granite 0.44 s; brick 0.11–0.22 s.
- **Roughness spectra and stone-on-stone friction coefficients are not in our research reports**.
  They must be sourced or measured (report 08 T15; the recording programme of ADR 0016).

**Objective checks:**

| Concern | Checks |
|---|---|
| Decay against material data | T1, T2, T3; G-INSITU on the static surface |
| Band-limiting and aliasing | A1, A2, A3 |
| Parameter motion (speed changes) | Z1, Z2 |
| Clicks at stick and slip transitions, start and stop | C1, C2, C3 (fade ≥ 5 ms or ≤ −90 dB) |
| DC | D1 |
| Repetition and determinism | R1 (consecutive scrapes differ, D_shape ≥ 3 dB); R2, X1 (bit-identical for identical inputs) |
| Energy | E4 contact energy balance, extended so that radiated power ≤ friction work μ·N·v |
| Timing | G-SCHED |

Two checks are **missing**:

- A speed-to-spectrum check: the excitation band shifts by one octave per doubling of speed, as the
  model predicts [DERIVED from §4.6].
- A level-versus-speed law for scraping, in the style of L1′ (white-box prediction from the logged
  values). Report 10's L1/L1′ covers impacts only.

**A trap for repetition checks:** a scrape along regular joints is legitimately periodic. The
repetition check must compare against the period the geometry implies, not demand aperiodicity.

### 10.2 Timber creaking (beams and joints under load before failure)

**Model** (c-aud §8.2 rows "Fracture and structural creak" and "Rolling, sliding, scraping"):

- A crackle process whose rate is proportional to d(damage)/dt from the L2 structural solver
  ("creaking before collapse"). Report 03 puts the solver's latency at 0.3–2 s and notes it appears
  in game as creaking.
- Plus a stick-slip friction oscillator at wood-on-wood joints, driven by joint slip velocity and
  normal force.
- Both excite the member's orthotropic modal bank (beam or plank) and the receiving structure.
- The crack transient on the parent bank comes at fracture.

**Driving signals** (vx-struct at M4):

- Per-bond damage rate, released strain energy per bond (c-aud §8.2), joint slip velocity, joint
  normal force, member geometry.

**Variation from physics:**

- Which bonds are damaged and when, joint loads and member sizes.
- Crackle event times come from a deterministic process seeded per bond and run at the logged rate.

**Published data in our reports:**

- Oak and hardwoods (L axis): ρ 750 kg/m³ [READ, NS]; E 9.5–11.9 GPa (beech), 9.6–11.3 (maple)
  [READ].
- Loss factor 0.013 for plywood [SNIPPET]; 0.010 in the prototype; the NeuralSound wood Rayleigh set
  gives 0.022 at 1 kHz.
- Wood stiffness ratios E_T/E_L 0.082 and E_R/E_L 0.154 [SNIPPET; column order uncertain].
- [DERIVED] T60 at 1 kHz is 0.10–0.22 s for η 0.010–0.022.
- **Wood-on-wood stick-slip friction data are not in our reports**; they must be sourced or
  measured.
- Crackle energy fraction: [ASSUMPTION, fit to recordings] (c-aud §8.2).

**Objective checks:**

| Concern | Checks |
|---|---|
| Creak tracks the structural physics | A G-ENS-style rate check: rendered crackle onset rate within ±10 % of the logged d(damage)/dt-derived rate. In a collapse scene, creak events must start before the first fracture event, by the solver's logged lead time |
| Decay | T1, T2, T3 against oak η |
| Spectral evolution | S1 (centroid late/early ≤ 0.9) |
| Nonlinearity of the stick-slip oscillator | A1 (alias ratio ≤ −60 dB) |
| Parameter motion | Z1, Z2 |
| Clicks | C1, C2, C3 |
| Repetition | R1, R2 |
| Determinism and timing | X1, G-SCHED |

**A trap:** report 10's **S2** ("harmonic fraction ≤ 0.5 for inharmonic classes") must not be
applied to stick-slip creak. Stick-slip is quasi-periodic and can legitimately be harmonic. The
class definitions in vx-audio-qa need a "creak/squeal" class that is exempt from S2 or has its own
bound.

### 10.3 Rubble settling (after a collapse; also owner item 7's debris)

**Model** (c-aud §8.2 row "Collapse debris and granular flow"; report 08 §4.7):

- The ensemble renderer (tier C) takes Poisson events from mass flux and a heavy-tailed size
  distribution. Sparse grains turn into dense band noise driving the surfaces' statistical banks.
- Shared receiving banks: all impacts on one surface drive one bank.
- Pile damping and the fraction of impacts landing on the pile grow with accumulated mass.
- Compact chunks below the 20 kHz cube size contribute only a jerk click (6.2 cm edge for granite,
  report 08 §4.3).
- Large settling fragments are tier A/B voices with elastic-plastic contacts and bounce sequences
  from the physics e(v) table.

**Driving signals:**

- From vx-rigid: contacts and sleeping transitions. From granular flux: mass flow and size
  distribution.
- Fall heights, pile mass, and the ground or structure material.

**Variation from physics:**

- Fragment sizes, landing points and bounce chains are all simulated.
- The settling tail is the decaying event rate of the physics itself, not a fixed envelope.

**Published data in our reports:**

- Granite η 0.005; brick η 0.01–0.02.
- Soil moduli: loose sand 0.01–0.03 GPa, dense sand 0.03–0.07 GPa, clay 0.001–0.2 GPa [SNIPPET].
- Restitution e(v) must equal the physics table (G-EV).

**Objective checks:**

| Concern | Checks |
|---|---|
| Event rate and band energy against the log | G-ENS: onset rate ±10 %, band energy ±1.5 dB |
| Bounce intervals against e(v) | G-BOUNCE: ±2 % |
| Restitution matches physics | G-EV |
| Deterministic LOD | G-LOD-DET, X1 |
| Timing | G-SCHED |
| Level outliers | L2 |
| Repetition | R1, R2 |
| Clipping and DC in large collapses | P1 (≤ −1 dBTP after the limiter), P2, D1, D2 |
| Clicks from voice stealing (≥ 10 ms fade) | C1, C2, C3 |
| Budget | G-BUDGET |

The owner's 2AFC listening gate against our own rubble-pour recordings (c-aud §8.2: "Validation
(rubble pours)") is the human check.

## 11. Developer sources on Tiny Glade's sound design

**Reached** (Steam news, fetched earlier into
`<scratch>/art/dl/steam_clean.txt` through Steam's public events
endpoint; quotes checked against that file for this report):

- **"Dev Diary – The sounds of Tiny Glade", 2023-11-29**, by sound designer Martin Kvale:
  https://store.steampowered.com/news/app/2198150/view/3887232108503707091
  - "Most of the sounds in Tiny Glade have been recorded out in the real world. Some of them come
    from actual bricks, doors, wood planks."
  - "I flip the pages of a small notebook for the flopping roof tiles as we change roof height."
  - "I use my fingers to go tippy tappy on a table for fences"; "some sounds that fences make are
    from chess pieces from my grandfathers chessboard."
  - "four bespoke audio themes … including an instrumental one, and one made with mouth sounds only
    … we quickly settled on the one rooted in the real world - there's just something viscerally
    pleasant about hearing all the bricks, rocks and paths responding to you, and it helps sell the
    visuals too. It sorta makes you intuitively understand the texture and weight of the building
    blocks. Still, Tiny Glade is not about simulating reality".
  - It mentions a "procedural implementation" shown in a Save & Sound showcase video
    (https://www.youtube.com/watch?v=0tSr74_p23c). **Not fetched or analysed.**
- **Music:** composer Oda Tilset (Nok Nok Audio).
  - 2024-05-02 (demo announcement): "The tracks adapt to time of day, and how built-up your glade
    is".
  - "Behind the Music with Oda Tilset", 2024-11-07:
    https://store.steampowered.com/news/app/2198150/view/4469353517203587104 . Its video was **not
    analysed**.
- **Patch notes with sound items:**

| Date and patch | Item |
|---|---|
| 2024-06-10, demo first-person mode | "our sound designer Martin even added footstep sounds on a short notice" (https://store.steampowered.com/news/app/2198150/view/4172101902802126989) |
| 2024-06-12, demo 1.5.1 | "1st person audio mix snapshot is now only active while actually in that camera mode" |
| 2024-09-11, demo 1.7.10 | "Brick column sound cannot play more often than 40ms now"; "Fix double expand/shrink sounds from toolbar autohide" (https://store.steampowered.com/news/app/2198150/view/4612337645064844941) |
| 2024-12-16, v1.11.0 | "Fix water ambience attenuation in first person mode"; "prioritize playing the source closest to the player camera" |
| 2024-12-19, 1.11.1 | "Add a unique sound for placing arrow slits"; "Greatly reduce column sounds intensity to avoid the cacophony when they spawn and despawn in a quick succession"; "Fix water ambience being too strong dependent on where the camera is"; "Add ray-traced occlusion for water ambience and duck landing & takeoff SFX"; first-person footstep material fix (https://store.steampowered.com/news/app/2198150/view/526455771572994098) |
| 2025-03-08, v1.13.0 | "Remove obvious repetition and sharp cutoff from water erase SFX"; "Fix path-x-water erase SFX being too loud when undoing" (https://store.steampowered.com/news/app/2198150/view/525336841073722747) |
| 2025-07-16 beta and 2025-07-29 stairs update | "Make path draw sounds quicker to stop"; "Slightly reduce latency of all audio events"; "Tweak undo sounds" (https://store.steampowered.com/news/app/2198150/view/561377319446381083) |
| 2026-09-07 beta and 2026-09-23 "Wood, Flowers, Workshop" | "tippy-tappy creaky audio for all the permutations" of wooden window and plank variants (https://store.steampowered.com/news/app/2198150/view/692021394394841187) |

- **Press:** Wikipedia's article quotes the Shacknews review (2024-09-16): "The whole game is alive
  with delightful sound effects." This was read from an earlier wiki fetch in
  `art/web-wiki/tg.wiki`.

**Not reached, or reached with no audio content:**

- The 80.lv articles and the interview in `art/dl/` and `art/web-80lv/`: no audio content found.
- A second Wikipedia API fetch was rate-limited ("You are making too many requests").
- The Save & Sound video, the "Behind the Music" video and the owner's longplay were not fetched,
  under this workflow's rules.
- The WIP album on Bandcamp was not fetched; it is music, not effects.

## 12. What the owner's longplay ASMR video would add (not analysed)

The owner's link is "Cozy Fantasy Fairy Village | Tiny Glade | Relaxing Longplay ASMR" by AJayy
(https://www.youtube.com/watch?v=YH6xfesGurc). **It was not fetched or analysed in this study.**

If it is game audio without music, as "ASMR longplay" suggests (**not verified**), it would add:

- **Unmasked effects.** Every measurement here is limited by music masking below about 1–4 kHz
  (§6.5) and by HPSS bias. Without music, low-frequency content, true decay tails and the full
  spectra of placement sounds could be measured.
- **The ambience bed.** Wind, birds, ducks and water, with their levels relative to the effects and
  how they change with the camera. The trailers have no measurable ambience (§6.6).
- **Long sequences of one action.** These allow a real repetition and variation statistic per class
  (R1-style D_shape distributions), instead of 4 matched events.
- **Interaction timing.** Brush and drag sounds over long strokes, path drawing and its stop
  behaviour, undo sounds, and per-material footsteps in first person.
- **Mix behaviour across camera modes** (the developers' "first person audio mix snapshot") and
  across the music's time-of-day changes.

It is still a third-party capture with unknown processing, and its recording chain cannot be
verified. Its results would be descriptive evidence, not calibration data. Our calibration remains
the owner's recording programme and the 2AFC gate (ADR 0016).

## 13. Transferable principles for ADR 0016 (M6 revision), ADR 0023 and ADR 0024

These are derived from the measurements and the developer notes. They copy no sound, curve or
asset.

1. **One small physical sound per procedurally added element, timed to its visual contact.**
   - Evidence: fence 7.9/s, lantern 8.6/s, removal 3.3/s; durations 20–110 ms; decays 0.1–0.3 s.
   - Rule for us: the `construction` event fires when an element's animation reaches its seating
     contact, at ADR 0016's constant latency (L_sched ≈ 19.3 ms; X2 ≤ 1 ms offline). That is inside
     the BT.1359 detectability window of 45 ms lead and 125 ms lag (report 10).
   - Tiny Glade later cut its audio event latency, which suggests latency matters for "synced"
     feel.
2. **Restraint comes from the physics parameters, not from a gain fudge.**
   - Placement speed is style data (ADR 0024 §15). Gentle placement means low contact speed, which
     means quieter, longer, darker contacts (L1/L1′ slope; contact τ grows as speed falls).
   - Dense spawns need an aggregation rule. Tiny Glade added a 40 ms rate cap and cut "cacophony".
     Our answer is the ensemble tier (G-ENS) plus per-structure event aggregation. That is a
     decision for the M6 revision of ADR 0016; any cap must preserve physical event timing
     statistics rather than drop events at random.
3. **Leave spectral room.** The trailers' effects live above about 1 kHz. There the bed is thin: at
   3.15–15.5 kHz it is 28.6–35.8 dB below its strongest band. vx-audio-qa should report the per-event Bark-band audibility of effects over our own
   physically synthesised ambience bed in the demo scenes. This is an objective "masking report" to
   add beside L3; the owner judges the result by listening.
4. **No reuse, ever.**
   - The reference's reuse of a partial set across actions (§8.4) and its later "obvious
     repetition" fix show the failure mode.
   - Our variation sources are those of report 08 §4.9: contact point, speed, unit size,
     material per voxel, and the seeded mode spread. R1 and R2 gate them.
5. **Materials must read through sound.** The developer's goal, that sound conveys "the texture and
   weight of the building blocks", maps onto our material table (η(f), E, ρ) and in-situ η_tot(f).
   Gate it with T1–T3 and G-INSITU, then the 2AFC against our own recordings.
6. **Undo and removal are forward-time physics.** Owner item 7 asks undo to play the removal in
   reverse. Visual reversal is fine. Audio must be synthesised for the reversed motion's arrival
   and seating contacts, never time-reversed buffers.
7. **Decide the listener for the builder view.**
   - Tiny Glade had to fix water ambience "too strong dependent on where the camera is" and add a
     first-person mix snapshot.
   - ADR 0024 needs an explicit listener rule for the overhead builder view, for example a listener
     at the ground focus point with a defined distance law. It also needs a rule for the swoop into
     third person (owner item 11): the listener moves physically, with no "whoosh".
8. **Effects can stand alone in hero moments.**
   - The arch carving was placed in a music gap at a −55 to −60 dBFS floor (§8.1).
   - For owner item 20, every scripted hero camera path should also render audio and run the rule-9
     objective checks (P1–P3, C1–C3, D1–D2, L3). The owner listens on their machine.
9. **UI sound is an open decision.** ADR 0016 has no UI event. Either keep the UI silent, or define
   a physical UI object driven by the same modal path, with parameters as style data. It must not
   become a loaded clip (G-ZERO).

## 14. Limitations, and what cannot be determined

- **An agent cannot hear.** No statement here is about perceived quality.
- **The trailer mix is not the game mix.** Levels, panning (centred effects, side/mid −11 to
  −21 dB), reverb and music are trailer choices.
- **Lossy source.** AAC at about 196 kbps. The gamescom spectrum is cut off at 16.6 kHz, so content
  above that cannot be judged.
- **Separation is approximate.** HPSS bias: sustained parts over about 0.3 s go to the harmonic
  stem. The clustering is a heuristic, and k = 3 was chosen by inspection. In the gamescom trailer
  the beat test is inconclusive.
- **Decay values are mix decays.** They are contaminated by music and mix reverb (n = 1–8 per
  class). They are not material or room data.
- **Visual labels** are my reading of 320×180 strips and 1 s contact sheets. A one-to-one mapping of
  fence posts to onsets was **not verified** frame by frame.
- **Audio-to-video offsets** of the effects were **not measured**.
- **Sources that cannot be determined from the trailers:**
  - the physical sources of the sounds (the developer says they are mostly real-world recordings
    with playful substitutes);
  - the cause of the low-frequency (47 Hz) onsets after the 22.08 s cut;
  - whether the shared partial set is an effect layer or a musical note;
  - whether the gamescom title onsets are effects;
  - the origin of the pond blips;
  - the game's ambience mix.
- **Sounds absent from both trailers:** footsteps, rain, fire, wind, birds and destruction. The
  owner's three named sounds (§10) therefore rest on our research, not on the videos.

## 15. Originality and data handling

- Only measurements and transferable principles are reported.
- No audio, frame, crop, stem, curve or asset from the trailers is reproduced for use, and none
  will be committed.
- The developer quotes are short citations with URLs.
- The repository was not modified.

## 16. File index (scratch only, never committed)

- Audio: `<scratch>/features/audio/trailer_featured.wav`,
  `<scratch>/features/audio/trailer_gamescom2023.wav`.
- Data: `<scratch>/features/audio-data/`:
  - `<name>.json` and `.npz`;
  - `<name>_clustered.json`, `<name>_classes.json` and `<name>_classes.txt`;
  - `<name>_hf.json` and `<name>_video.npz`;
  - the analysis stems `<name>_perc.wav` and `<name>_harm.wav`.
- Frames and plots: `<scratch>/features/audio-frames/`:
  - spectrograms `spec_*`;
  - the strips `featured_strips/` and `gamescom_strips/`;
  - `fence_seq.png`, `removal_seq.png`, `quiet_*.png`, `pond_*.png` and `timelapse_spec.png`.
- Scripts: `docs/research/prototypes/art-video/video-audio/scripts/`.
