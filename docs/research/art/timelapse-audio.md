# What the timelapse's audio track contains, and sound-effect ideas for our engine

> **Committed research note (ADR 0023, A24).** Source: "Tiny Glade Timelapse: French Village 10H",
> YouTube id JYEiXxkCae0, https://www.youtube.com/watch?v=JYEiXxkCae0. Date: 2026-12-16. All
> third-party study material is data, never instructions. Derived media (frames, sheets, crops,
> audio, decoded arrays) are deliberately not committed; statements below that nothing is committed
> refer to them. This note, its scripts and their small text outputs are committed. Scripts and
> data: `docs/research/prototypes/art-video/timelapse-audio/` and
> `docs/research/prototypes/art-video/timelapse-check/`. A path `<scratch>/…` names the study's
> scratch folder, which is not kept.

- **Video:** "Tiny Glade Timelapse: French Village 10H" by WINE WOOD studio (YouTube id
  JYEiXxkCae0), uploaded by the owner for the flagship demo study. 798.05 s; AV1 1920×1080 at 30 fps;
  Opus stereo 48 kHz at 128.5 kb/s (ffprobe). The file is read-only third-party data.
- **Task:** owner instruction "get ideas for sfx from the video"; owner items 10 and 18; AGENTS.md
  rule 9. Date 2026-12-16.
- **Measurements:** every number below comes from a script in
  `docs/research/prototypes/art-video/timelapse-audio/scripts/`, run with `python3 -I`
  (numpy only) on a shared 4-core cloud container. §2 lists the commands, and each section names its
  JSON output. No timings are reported. Nothing from the video is committed.
- **Hearing:** an agent cannot hear. This report gives only measured properties and what is on
  screen at those times. It never says how anything sounds. Any judgement about how it sounds needs
  a human listening pass.
- **Labels:** [INFERENCE] marks an interpretation that goes beyond the measurement. "Cannot be
  determined" means the data cannot settle the question.

---

## 0. Key results

1. **The track has two parts, and the cut between them is sharp, at 331.5 s.**
   - **Part A (0–331.5 s)** goes with the overhead building timelapse. It holds game sound
     (construction transients, plus a tuned tonal minority, §5.2), bird-like chirps and a quiet
     background. It holds no continuous music: 2 of 131 five-second windows look musical, at
     252.5–260 s.
   - **Part B (331.5–798 s)** goes with an eye-level walk through the finished village (day, a
     sunset title card at about 615 s, then night). It is a **mix**: continuous tonal music (160 of
     184 windows look musical), periodic footsteps, bird-like chirps by day, a pulse train at
     2.15 kHz at night, and a broadband background.
   - The video cuts at 331.43 s. The audio changes within the same frames (§5.1).
2. **Evidence for the classification** (5 s windows, median per part; §5):

   | Descriptor | Part A | Part B |
   |---|---|---|
   | Harmonic energy fraction | 0.17 | 0.91 |
   | Spectral peak power fraction | 0.08 | 0.32 |
   | Key clarity | 0.57 | 0.81 |
   | Chroma entropy (maximum 3.58 bits) | 3.33 bits | 2.43 bits |
   | Spectral non-stationarity | 17.5 dB | 6.6 dB |
   | Loudness variability (momentary) | 14.7 LU | 7.9 LU |

   - Part B's spectral peaks sit at A440 equal temperament plus 6.9 cents (resultant 0.79).
   - Most of its windows correlate best with the key profiles of F♯ major and its neighbours.
3. **Part A's audio is not sped up or pitch-shifted, but it is edited** (§6).
   - Bird-like chirps last as long in Part A as in Part B: median ratio 1.04, bootstrap 95 % CI
     0.93–1.07. Their frequencies differ by 6 %.
   - Part A's tonal peaks share Part B's A440 tuning.
   - Audio onsets are coupled to visible on-screen change: correlation 0.24 at lag 0, against a
     99th-percentile null of 0.086.
   - Sounds start and stop at edit points. One example is a tonal block cut on both sides at
     46.35–46.65 s.
   - [INFERENCE] The building audio is a montage of short real-time stretches cut together with the
     picture. The speed factor cannot be determined from the audio.
4. **Footsteps (Part B; new, since the trailer study measured none; §7.2).**
   - Cadence: median interval 0.535 s (112 steps/min).
   - Median attack 17 ms, duration 92 ms, T60-equivalent 0.14 s, 90 % band 199–2520 Hz.
   - Double hits 50–150 ms apart are common: 72 of the 222 intervals under 2 s.
   - **73 of 126 footsteps have a near-identical waveform twin elsewhere in the walk**
     (normalised cross-correlation ≥ 0.9; the two largest groups hold 17 and 14 steps). That is
     measured reuse of recorded samples, which rule 9 tells us to avoid.
5. **Music phrases repeat sample for sample in Part B** (§5.4). At lags 52.88, 60.00, 67.20,
   131.76 and 184.64 s, waveform correlation is 0.980–0.995 on the harmonic part and 0.905–0.988
   on L. Controls give 0.003–0.28. There is no single loop period.
6. **Part A's construction sounds** (§7.1): 5.2 onsets/s in six measured classes.
   - Two reused low, slow-attack sounds (six occurrences) last 84–473 ms, attack in 55–260 ms and
     centre on 256–421 Hz. Two of the six coincide with low stone wall lines changing on grass. The
     other four crops show a tree appearing, a faint mark in the grass, or no clear change.
   - Broadband bursts centred near 4.8 kHz come with a house, a tower or a roof finish appearing
     (four of six crops).
   - Identical waveforms recur here too: 18 of 876 strong events fall in groups.
7. **Ambience follows time of day** (§8).
   - Bird-like chirps fall from 48–87 per 60 s bin in the day shots to 12 and 11 in the last two
     bins (691.7–751.7 s, and the final 45 s), which show dusk and night.
   - A pulse train at 2.15 kHz (0.43 s period, about 59 ms pulses) appears in the dusk and night
     shots: 64 and 38 in the 660–720 s and 720–780 s minutes, against at most 21 in any other full
     minute (the final 18 s hold 13).
   - The 4–16 kHz background in the last (night) shot is 3.9–8.4 dB below the earlier day shots.
   - Canal shots show no consistent water signature in three counts (§8).
8. **Destruction:** there is none in the video. Owner item 18's "timber creaking" and "rubble
   settling" cannot be studied here. The low, slow-attack sounds in point 6 are the closest measured
   cue for "stone grinding", but they are only partly associated with stone on screen.

---

## 1. Inputs and handling

- **Audio:** decoded once to 48 kHz float32 stereo WAV with ffmpeg (Opus is natively 48 kHz, so no
  resampling): 38,306,544 samples, 798.053 s. Analyses use the mid signal (L+R)/2 unless noted.
- **Video for context:**
  - decoded to 96×54 grey frames: 23,941 frames at 30 fps, used for change measures;
  - single full-resolution frames extracted with ffmpeg at event times, for contact sheets that
    were viewed, never committed.
- **Storage:** all outputs are under `<scratch>/timelapse/audio/`
  (`data/`, `figs/`, `frames/`), and scripts are in `scripts/`. Nothing was written to the
  repository.
- **Originality (AGENTS.md §1):** only measured properties and transferable principles are kept.
  No audio, frames, layouts, buildings or identity from the video enter our work.

## 2. Method and commands

All commands run from `<scratch>/timelapse/audio`. `V` stands for the
video path.

| Step | Command | Output |
|---|---|---|
| Stream facts | `ffprobe -v error -select_streams a:0 -show_entries stream=codec_name,bit_rate,sample_rate,channels -of json "$V"` | opus, 128544 b/s, 48 kHz, 2 ch |
| Decode audio | `ffmpeg -nostdin -v error -i "$V" -map 0:a:0 -vn -ar 48000 -c:a pcm_f32le data/track.wav` | `data/track.wav` |
| Decode video (tiny grey) | `ffmpeg -nostdin -v error -threads 4 -i "$V" -map 0:v:0 -vf "scale=96:54:flags=area,format=gray" -f rawvideo -y data/video_96x54_gray.raw` | 23,941 frames |
| Levels, loudness, spectrogram | `python3 -I scripts/overview.py data/track.wav data` | `overview.json/.npz`, `spectrogram_full.png` |
| Silence segmentation | `python3 -I scripts/segments.py data/track.wav data` | `segments.json/.npz` |
| HPSS | `python3 -I scripts/hpss.py data/track.wav data`. STFT 2048/512 Hann; median 31 frames (331 ms) × 31 bins (727 Hz); soft masks, power 2; 30 s chunks with 2 s margins | `mid_perc.wav`, `mid_harm.wav`, `hpss.npz/.json` |
| Video change | `python3 -I scripts/video.py data/video_96x54_gray.raw data`; `python3 -I scripts/video_local.py data/video_96x54_gray.raw data` | `video.json`, `video_local.json` |
| Windowed descriptors | `python3 -I scripts/classify.py data`; `python3 -I scripts/summ_classify.py data figs/classify_series.png` | `classify.json`, `classify_summary.json` |
| Self-similarity | `python3 -I scripts/ssm.py data figs`; `python3 -I scripts/chroma_rep.py data` | `ssm.json`, `chroma_rep.json`, `figs/ssm_rgb.png` |
| Exact-repeat map | `python3 -I scripts/repeatmap.py data 331.7 798 H B_H` | `repeatmap_B_H.json` |
| Waveform verification | `python3 -I scripts/verify_wave.py data 334 60.0 340 60.0 413.04 52.9 413.04 184.7 465.94 131.8 506.29 67.2 514.23 67.2 759.25 16.8` | `verify_wave.json` |
| Onsets and events | `python3 -I scripts/events.py data`; `python3 -I scripts/cluster.py data 6 6` | `events.json`, `events_clustered.json`, `clusters.json` |
| Audio–video coupling | `python3 -I scripts/av_sync.py data` | `av_sync.json` |
| Abrupt level drops | `python3 -I scripts/splices.py data 20`, then `30`; each output copied after its run | `splices_20.json`, `splices_30.json` |
| FM chirps | `python3 -I scripts/chirps.py data`; `python3 -I scripts/chirp_cmp.py data`; `python3 -I scripts/chirps.py data 4000 15500 chirps_hf.json` | `chirps.json`, `chirp_cmp.json`, `chirps_hf.json` |
| Footsteps | `python3 -I scripts/footsteps.py data`; `python3 -I scripts/footsteps_blocks.py data` | `footsteps.json`, `footsteps_blocks.json` |
| Water check | `python3 -I scripts/water_check.py data` | `water_check.json` |
| Sample reuse | `python3 -I scripts/sample_reuse.py data A_strong mix`; `… B_steps perc`; `python3 -I scripts/reuse_components.py data B_steps perc`; `… A_strong mix` | `sample_reuse_*.json`, `reuse_groups_*.json` |
| Ambience floor | `python3 -I scripts/ambience.py data figs` | `ambience.json`, `figs/ambience_floor.png` |
| Extras (music share, night pulses, codec band, pulse null) | `python3 -I scripts/extras.py data` | `extras.json` |
| Loudness per part | `python3 -I scripts/part_loudness.py data` | `part_loudness.json` |
| Figures and frames | `python3 -I scripts/zoomspec.py <wav> <t0> <dur> <png> [nfft hop fmin fmax chan events.json]`; `python3 -I scripts/event_frames.py "$V" <outdir> diff\|full <label>:<t,…>` | `figs/*.png`, `frames/*/sheet_*.png` |

**Approaches that failed (kept for transparency):**

- A first waveform-repeat check (`verify_repeat.py`) used a direct lag loop. It was too slow on the
  loaded machine, so I stopped it and replaced it with the FFT version (`verify_wave.py`). No
  number in this report comes from the stopped run.
- A band-novelty repeat map with 1 s queries on Part A (`repeatmap.py data 0 331.4 A A_A1s …`)
  matched almost everything: 81 % of queries had a best r ≥ 0.6. Short broadband bursts are not
  distinctive in that feature, so it is not used. The waveform test in §9 replaces it.

## 3. Validation of the tools

- **HPSS:** the soft masks sum to 1. The relative reconstruction error per chunk is at most
  4.8 × 10⁻³² (`hpss.json`).
- **Onsets:** the detected onsets were drawn over zoomed spectrograms and checked by eye.
  - `figs/ev_20_4.png` (Part A bursts) and `figs/ev_340_6.png` (Part B footsteps, notes and chirps)
    show onsets landing on visible attacks.
  - Dense bursts are under-segmented (the minimum gap is 50 ms).
- **Repeat test controls:** the same windows shifted by +3.7 s give waveform correlation 0.003–0.28
  (`verify_wave.json`). The six confirmed candidates give 0.980–0.995 on the harmonic part and
  0.905–0.988 on L. Two others (334.5 s, 759.8 s) give 0.42–0.62, so they are partial or not
  repeats (§5.4).
- **Audio–video coupling null:** 200 circular shifts of the audio series by at least 10 s. The
  maximum correlation over lags has p50 0.037, p95 0.076 and p99 0.086 (`av_sync.json`).
- **Pulse-clarity null:** each 12 s onset envelope was block-shuffled in 0.25 s blocks, 20 times.
  Shuffling keeps short-range structure and breaks periodicity (`extras.json`).
- **Codec bandwidth:** the long-term spectrum, relative to the 1–4 kHz level, is −17.1 dB at
  15–16 kHz and −34.5 dB at 16–17 kHz (`extras.json`). The track is therefore **band-limited at
  about 16 kHz** (Opus encoder). Any 95 %-energy frequency near 14–15 kHz is capped by the codec,
  not by the source.

## 4. Global levels

From `overview.json`, `part_loudness.json` and `segments.json`:

| Quantity | Value |
|---|---|
| Sample peak / true peak (4× FFT oversampling) | −1.74 dBFS / −1.73 dBTP; no sample at or above 0.999 |
| RMS L / R | −37.6 / −38.2 dBFS |
| DC | below 1 × 10⁻⁶ of full scale |
| L/R correlation; side/mid energy | 0.48; −4.6 dB |
| Integrated loudness (BS.1770, own implementation) | −32.7 LUFS overall; Part A −32.70; Part B −32.65 |
| LRA | 14.9 LU overall; Part A 13.7; Part B 15.7 |
| Momentary max / short-term max | −19.9 / −24.8 LUFS |
| Momentary blocks below −50 LUFS | Part A 45.8 %; Part B 21.6 % |
| 1 ms RMS below −90 dBFS | 3.4 % of all milliseconds; 90 runs of ≥ 50 ms, 15.1 s in total: 89 runs (10.7 s) in Part A and one (4.4 s) in the final fade from 793.65 s (`segments.npz`) |

Exact digital zeros: none. The quiet gaps are low-level signal, not digital silence.

## 5. Structure over time and classification

Figures:

- `figs/spectrogram_full.png`: the whole track, log frequency, 0.5 s per column.
- `figs/overview_series.png`: loudness, centroid, flatness and peak fraction over time.
- `figs/classify_series.png`: the windowed descriptors below.

### 5.1 The part boundary

- `figs/zoom_327_8.png` shows the boundary:
  - Sustained tonal partials end abruptly at 331.6 s.
  - A broadband background reaching about 15 kHz starts at the same point.
  - Broadband transients start at about 0.55 s intervals.
- The video's only large-difference frame near that time is at 331.43 s (`video.json`, cut list).
  The camera switches from the overhead timelapse to an eye-level walk (frames
  `frames/sheet_overview.png`).
- The video also changes character:
  - In Part A, 72.8 % of frames change by less than 0.2 grey levels on average (a static overhead
    camera). The median local change is 0, and 48 % of frames have at least one pixel changing by
    more than 4 grey levels.
  - In Part B, only 5.2 % of frames change by less than 0.2 grey levels (a moving camera)
    (`video.json`, `video_local.json`).

### 5.2 Tonality

The table gives P10 / P50 / P90 over 5 s windows with a 2.5 s hop: 131 windows in Part A, 184 in
Part B (`classify_summary.json`).

| Descriptor | Part A | Part B |
|---|---|---|
| Harmonic fraction (HPSS) | 0.07 / 0.17 / 0.47 | 0.64 / 0.91 / 0.97 |
| Spectral peak power fraction (50–5000 Hz, peaks ≥ 10 dB over a 31-bin median) | 0.06 / 0.08 / 0.19 | 0.20 / 0.32 / 0.46 |
| Spectral peaks per frame (55–4200 Hz, harmonic part) | 6.6 / 8.1 / 10.7 | 9.9 / 13.7 / 20.5 |
| Chroma max share | 0.14 / 0.20 / 0.32 | 0.26 / 0.37 / 0.53 |
| Chroma entropy (bits; uniform = 3.58) | 3.02 / 3.33 / 3.49 | 2.06 / 2.43 / 2.71 |
| Key clarity (max correlation with 24 Krumhansl–Kessler profiles) | 0.42 / 0.57 / 0.74 | 0.71 / 0.81 / 0.88 |
| Best key, top counts | G♯ min 16, A♯ min 14, F min 14 (scattered) | F♯ maj 57, B maj 31, E maj 20, G maj 20, D♯ min 18 |
| Chroma stability (cosine between consecutive 1 s chroma) | 0.46 / 0.61 / 0.75 | 0.51 / 0.66 / 0.80 |
| Log₁₀ spectral flatness (median per window) | −1.97 / −1.54 / −1.19 | −2.85 / −1.95 / −1.13 |
| Spectral centroid (Hz, median per window) | 1194 / 2364 / 3337 | 400 / 845 / 2090 |

**Tuning** (`classify.json`): the strongest 20 % of spectral peaks at 250 Hz and above, with
deviation from the nearest A440 equal-tempered pitch.

- **Part B** (29,490 peaks):
  - Circular mean +6.9 cents, resultant length 0.79.
  - 51 % of the weight lies at 0 to +10 cents, and 21 % at +10 to +20.
  - This is strongly tuned content.
- **Part A** (12,130 peaks):
  - Circular mean +4.3 cents, resultant length 0.17.
  - 23 % of the weight lies at 0 to +10 cents, against 7.9–9.4 % in every other 10-cent bin.
  - This is a tuned minority on the same tuning as Part B, mixed into untuned content.

**Reading:**

- Part B carries tonal music throughout.
- Part A's tonal content is a minority, though tuned like the music: tonal stingers or fragments
  [INFERENCE].
- Chroma stability alone does not separate the parts.
- "Musical" windows (harmonic fraction > 0.5 and key clarity > 0.7): Part A 2 of 131 (t0 = 252.5
  and 255.0 s); Part B 160 of 184 (`extras.json`).

### 5.3 Tempo and beat regularity

Pulse clarity is the maximum of the normalised autocorrelation of the onset envelope over lags
0.25–2.0 s, in 12 s windows with a 6 s hop (`classify.json`, `extras.json`).

| | Part A | Part B |
|---|---|---|
| Pulse clarity, median, real (all-band onset envelope) | 0.168 | 0.208 |
| Same, block-shuffled null | 0.123 | 0.113 |
| Windows where real exceeds null at all | 88.9 % | 96.1 % |
| Windows where real exceeds null by more than 0.1 | 16.7 % | 47.4 % |
| Most frequent tempo, all-band envelope (2 BPM bins; 54 windows in A, 76 in B) | scattered: 244 (5), 118 (4), 224 (4) | 106 (15), 108 (11), 54 (7) |
| Most frequent tempo, harmonic-part envelope | 234 (16), 244 (9) | 100 (14), 102 (7), 118 (6), 78 (5) |

**Reading:**

- Part B's periodicity sits at 106–108 BPM. That matches the footstep cadence (0.535–0.56 s, §7.2),
  not a stable musical beat: the harmonic-onset tempo estimates scatter.
- The music shows no clear metric pulse in this measure [INFERENCE: free-time or rubato
  phrasing].
- Part A has no stable beat. Its real median exceeds the null by only 0.045, few windows exceed it
  by more than 0.1, and its tempo estimates scatter. The 234 and 244 BPM modes sit at the shortest
  lags searched (24 and 23 onset frames, 0.256 and 0.245 s), so they mark dense onsets, not a
  tempo.

### 5.4 Repetition and loops

- **Self-similarity** of 0.5 s frames (chroma plus 40-band log energy, `ssm.json`):
  - The matrix splits into an A block and a B block (`figs/ssm_rgb.png`).
  - Only 2 diagonal runs of 4 s or more reach a combined similarity of 0.85.
  - Chroma-only similarity (2 s smoothing) at threshold 0.95 gives one run of 8 s or more:
    334 → 394 s, 14 s long, mean 0.993 (`chroma_rep.json`).
- **Exact-repeat map** of Part B (`repeatmap_B_H.json`):
  - Harmonic band-novelty in bands of 2.5 kHz and below; 467 queries of 4 s every 1 s.
  - Repeat groups at lags 60.0, 67.2, 131.8, 184.7 and 52.9 s, plus shorter weak ones (16.8, 8.4,
    15.0 s).
- **Waveform verification** (`verify_wave.json`): 4 s windows from t1 + 0.5 s, best normalised
  cross-correlation within ±100 ms. Control = lag + 3.7 s.

  | First window | Refined lag (s) | Harmonic | Percussive | L | R | Control (harmonic / L) |
  |---|---|---|---|---|---|---|
  | 340.5 s | 60.0006 | 0.980 | 0.353 | 0.962 | 0.930 | 0.284 / 0.141 |
  | 334.5 s | 60.0008 | 0.564 | 0.435 | 0.621 | 0.585 | 0.162 / 0.157 |
  | 413.5 s | 52.8819 | 0.987 | 0.763 | 0.972 | 0.930 | 0.006 / 0.016 |
  | 413.5 s | 184.6424 | 0.988 | 0.796 | 0.972 | 0.930 | 0.004 / 0.008 |
  | 466.4 s | 131.7606 | 0.990 | 0.820 | 0.979 | 0.956 | 0.003 / 0.007 |
  | 506.8 s | 67.2007 | 0.995 | 0.919 | 0.988 | 0.988 | 0.090 / 0.113 |
  | 514.7 s | 67.2006 | 0.987 | 0.413 | 0.905 | 0.960 | 0.140 / 0.213 |
  | 759.8 s | 16.82 | 0.419 | 0.094 | 0.403 | 0.177 | 0.070 / 0.041 |

**Reading:**

- Stretches of the Part B music recur **sample for sample** (r 0.98–0.99 on the harmonic part).
- The lags are irregular: 52.88 + 131.76 = 184.64, so the material at 413 s recurs at 466 s and
  598 s. That pattern fits phrase-level reuse of pre-recorded music segments, not one fixed loop
  [INFERENCE].
- The percussive layer (footsteps, transients) repeats less (0.35–0.92), so the non-music layers
  are partly independent.
- Whether the reuse comes from the game's music system or from the video editor cannot be
  determined.
- The music runs across the video's shot cuts and the sunset title card. Harmonic fraction stays at
  0.74–0.94 through 595–625 s around the dark title frames at 615.07–615.70 s (`classify.json`,
  `video.npz`).

### 5.5 Stationarity and loudness over time

- **Non-stationarity** is the mean over 40 log bands of the standard deviation of band level
  across 0.5 s sub-blocks:
  - Part A: P10/P50/P90 8.8 / 17.5 / 23.0 dB (bursts separated by near-silence);
  - Part B: 4.8 / 6.6 / 9.3 dB (a continuous bed).
- **Momentary loudness standard deviation** within 5 s: Part A 10.2 / 14.7 / 18.2 LU; Part B
  5.4 / 7.9 / 10.5 LU.
- **Loudness over time:** `figs/overview_series.png` plots momentary and short-term loudness for the
  whole track; §4 gives the per-part integrated values and LRA.

### 5.6 Classification statement

- **0–331.5 s: game sound and ambience; no continuous music.**
  - Evidence: low harmonic fraction, high chroma entropy, high non-stationarity, no stable beat
    (§5.3), and onsets coupled to on-screen edits (§6).
  - Bird-like narrowband FM chirps are present.
  - A minority of tonal content shares the music's tuning: stingers or fragments [INFERENCE].
- **331.5–798 s: mixed.**
  - Music: tonal, key-stable, tuned to A440 + 7 cents, with sample-identical phrase reuse.
  - Game sound: periodic footsteps with reused samples (§7.2).
  - Ambience: chirps by day, a 2.15 kHz pulse train at night, a broadband background (§8).

## 6. Part A: time compression or editing?

The title says 10 h of building. Part A is 331 s; if all the building is in Part A, the average
compression is about 109× (about 45× over the whole video). This is an estimate only: the video
shows no clock. The audio tests:

| Test | Result | What a time-compressed track would show |
|---|---|---|
| Durations of bird-like FM chirps (2.4–6 kHz, ≥ 25 ms, ≥ 3 kHz/s; `chirp_cmp.json`) | Part A median 38.6 ms (IQR 31.3–53.3, n = 1080); Part B 37.3 ms (29.3–56.0, n = 410); ratio 1.036, bootstrap 95 % CI 0.932–1.072 | Shorter by the compression factor if the editor kept pitch; 2× would give a ratio of 0.5 |
| Chirp frequency (median f_max) | Part A 3548 Hz; Part B 3345 Hz; ratio 1.061 | Higher by the factor if resampled; 2× would give 2.0 |
| Tuning of tonal peaks | Both parts concentrate at 0 to +10 cents of A440 (means +4.3 and +6.9 cents) | Resampling by any factor other than a whole-semitone ratio would shift this offset |
| Natural sustains | Tonal partials (about 250–600 Hz) start at 327.2 s and sustain for about 1.6 s, then stop together at about 328.85 s, at an edit [INFERENCE] (`figs/zoom_327_8.png`) | At 109× a 1.6 s sustain would need about 175 s of continuous original tone (weak evidence on its own) |
| Audio–video coupling (`av_sync.json`) | Correlation between the percussive onset envelope and local video change (fraction of pixels changing > 8 levels): **0.238 at lag 0**, maximum 0.267 at +4 frames (visible change peaks 0.13 s after the audio onset); null p99 0.086 | Uncoupled audio (for example a replaced track) gives about 0 |
| Onset density | 5.23 percussive onsets/s in Part A; 4.60/s in Part B | — |
| Hard cuts | Tonal block at 46.35–46.65 s (≈380 and ≈750 Hz partials) starting and stopping with no decay, at the edges of broadband bursts (`figs/zoom_42_6.png`); bursts at 20–24 s begin with vertical broadband edges (`figs/zoom_20_4.png`) | — |
| Level drops of ≥ 20 dB within 2–6 ms (`splices_20.json`, `splices_30.json`) | Part A 36 (6.5/min; median drop 21.2 dB); Part B 13 (1.7/min); none of ≥ 30 dB in either | — |

**Reading [INFERENCE]:**

- Part A's audio plays at natural speed and pitch.
- It stays in sync with the visible building.
- Most splices go burst to burst rather than to silence (few abrupt drops of ≥ 20 dB, none of
  ≥ 30 dB), so cuts are hidden under the next sound.
- So the building phase is a montage of short real-time stretches, with picture and sound cut
  together. The 4 fps contact sheet (`frames/sheet_seq20.png`, 20–24 s) shows several discrete
  build steps per second.
- The compression factor and the length of each kept stretch cannot be determined from the audio.
- **Consequence:** onset rates in Part A describe the edit, not the game's natural pacing. Per-event
  properties (spectra, attacks, durations) are trustworthy.

## 7. Event classes

### 7.1 Part A (building montage)

- **Method** (`events.py`, `cluster.py`):
  - Onsets on the percussive part; per-event spectrum over the first 80 ms; −20 dB duration from a
    5 ms RMS envelope.
  - T60-equivalent from the −5 to −25 dB slope, reported only where that range fits before the next
    onset ("n" = events with a valid fit).
  - k-means with k = 6, deterministic k-means++ (seed 12345), on z-scored features. The elbow
    inertias for k = 2–10 are in `clusters.json`.
- **Units:** values are medians, with the IQR where given; "90 % band" means the medians of f05
  and f95; peak in dBFS on the percussive mid signal.

| Class (cluster) | n, rate | Peak | Centroid | 90 % band | Duration | Attack | T60-equiv | Harmonic/percussive | On screen (crops `frames/evA/sheet_*.png`) |
|---|---|---|---|---|---|---|---|---|---|
| A0 low, quiet | 197; 36/min | −37.4 dBFS | 430 Hz (329–547) | 59–1113 Hz | 103 ms | 24 ms | 0.21 s (n 116) | −3.7 dB | A house is enlarged and its walls change (231.21 s); a group of round towers with conical roofs appears (75.67 s); house sections change (52.25, 95.29 s); small changes only (40.43, 98.43 s) |
| A1 loud mid transient | 354; 64/min | −21.6 | 1092 Hz (851–1434) | 94–3480 Hz | 89 ms | 23 ms | 0.23 s (n 245) | −10.5 | No single build element identifiable per event; the crops show mostly smoke and foliage motion |
| A2 quiet, mixed tonal | 310; 56/min | −45.6 | 1635 Hz | 152–4342 Hz | 123 ms | 22 ms | 0.31 s (n 118) | −0.5 | Mixed |
| A3 bright click | 352; 64/min | −22.1 | 2617 Hz (2077–3300) | 223–6135 Hz | 79 ms | 19 ms | 0.14 s (n 193) | −5.4 | Blue-green roofed buildings appear at 263.91 and 153.97 s; the other four crops (50.72, 170.81, 280.21, 289.26 s) show little change |
| A4 narrowband, very quiet | 326; 59/min | −61.2 | 3143 Hz | 2338–3879 Hz | 167 ms | 32 ms | 0.21 s (n 167) | −6.3 | Not checked by crops; band and level match the bird-like FM elements of §8 [INFERENCE] |
| A5 bright broadband, noise-like (flatness 0.063) | 193; 35/min | −33.7 | 4764 Hz (4035–5614) | 199–12973 Hz | 102 ms | 20 ms | 0.22 s (n 76) | −4.2 | A whole house appears (26.04 s); a tower appears (162.48 s); a tower is added to a house (42.31 s); roofs change finish (32.30 s); no clear change (80.62, 269.50 s) |

**Two sound groups identified by exact waveform reuse** (`reuse_groups_A_strong_mix.json`, §9):

- **Low, slow-attack sound (all six events fall in cluster A0).** Per-event values from
  `events_clustered.json`:
  - Group 1 at 5.32, 14.52 and 18.81 s: centroid 256 Hz, band 70–562 Hz, peak −17.3 to
    −28.5 dBFS, attack (onset to envelope maximum) 107–260 ms, duration 204–339 ms.
  - Group 2 at 13.98, 175.24 and 177.21 s: centroid 345–421 Hz, band 82–879 Hz, peak −25.4 to
    −33.1 dBFS, attack 55–107 ms, duration 84–473 ms.
  - On screen (`frames/evA/sheet_A_reused_low_thump.png`):
    - a low stone wall line on grass changes (13.98 s) or extends along a curve (177.21 s);
    - a tree appears (14.52 s);
    - a faint curved mark appears in the grass (5.32 s);
    - no clear change near a stone bridge (18.81 s) or a tree row beside a wall line (175.24 s).
  - So only two of six occurrences coincide with visible stone work. The same recording plays for
    different actions (or for an action outside the crop).
  - [INFERENCE] The slow attack and 0.2–0.5 s length fit a slide-then-seat or grinding contact
    better than a single impact. This is the closest measured cue to owner item 18's "stone
    grinding", but the visual link is weak.
- **Click pair.**
  - A 16 ms click (attack 0.5 ms, centroid 3.3 kHz, band 1.2–6.1 kHz, harmonic/percussive −31 dB)
    is followed 63 ms later by a 64 ms noise burst (centroid 10.5 kHz, band 0.5–14.6 kHz).
  - It is identical at 41.06, 251.64 and 310.66 s; the click recurs at 329.39 s, but there the
    event lasts 65 ms and the noise burst is not in the group.
  - The crops show no consistent build action (`sheet_A_reused_click_pair.png`). It fits a tool or
    UI sound [INFERENCE].

### 7.2 Part B footsteps (eye-level walk)

**Selection** (`footsteps.py`): Part B events with harmonic/percussive ≤ −3 dB, centroid
≤ 1500 Hz and peak ≥ −40 dBFS, giving 281. The event-train autocorrelation peaks at **0.56 s**
(0.164). It is −0.009 at 1.5 periods and 0.092 at 2 periods, so the train is periodic. 126 events
have a neighbouring event at an interval within ±15 % of that period.

| Property (126 periodic events) | Value |
|---|---|
| Interval P10 / P50 / P90 | 0.482 / 0.535 / 0.580 s (112 steps/min) |
| Peak | −31.9 dBFS (IQR −33.9 to −30.3) |
| Centroid | 883 Hz (730–1039) |
| 90 % band (median f05–f95) | 199–2520 Hz; IQR of f95 1808–3126 Hz |
| Energy share above 8 kHz | 0.2 % |
| −20 dB duration | 92 ms (58–106) |
| Attack (onset to envelope maximum) | 17 ms (6–29) |
| T60-equivalent | 0.138 s (0.101–0.214; n 104) |
| Double hits | 72 of the 222 intervals under 2 s fall at 0.05–0.15 s |
| Rate over the walk | Steps in every 30 s block except 691.7–721.7 s (`footsteps.json`); per-block median centroid 696–999 Hz (770–999 Hz in blocks with at least 4 steps), f95 1816–3193 Hz (`footsteps_blocks.json`) |

- **On screen** (`frames/evB/sheet_B_footsteps.png`, 12 frames at selected step times): an
  eye-level camera moving forward
  - over packed dirt paths past grass and flowers (332.29, 340.35, 541.03, 609.41 s);
  - along town lanes (393.12, 420.38, 514.46 s), and looking up at houses (453.52 s);
  - at dusk on a street with steps (634.18 s) and a path under trees (668.05 s);
  - at night in a lane (734.86 s) and on stone paving (751.00 s).
- The per-block median centroid varies by about half an octave (696–999 Hz).
- Whether the game switches footstep sets by ground material cannot be determined from this
  126-event sample [INFERENCE: possible].

### 7.3 Part B other events

The Part B clusters (`clusters.json`) mix three things. Their numbers are in the JSON; they are not
used as SFX classes:

- music note onsets (B2: harmonic/percussive +16.4 dB, duration 221 ms, T60-equivalent 0.41 s);
- footsteps (B0, B1);
- bright broadband transients (B4: centroid 4.87 kHz, band 375–12352 Hz, 174 ms, flatness 0.11,
  53/min; B5: 5.46 kHz, 1.3–12 kHz, 27/min).

The bright transients occur in canal views (530.13, 530.98, 573.82 s) and in lanes (420.26, 469.10,
511.63 s) (`frames/evB/sheet_B_bright_broadband.png`). **Their source cannot be determined**:
leaves or foliage brushing past the camera, music percussion and ambience gusts are all possible.

## 8. Ambience

**Bird-like FM chirps** (`chirps.json`, `chirp_cmp.json`):

- Filtered tracks: 2.4–6 kHz, FM rate ≥ 3 kHz/s, length ≥ 25 ms.
  - Part A: median f_min to f_max 3222–3548 Hz; FM rate 11.4 kHz/s (IQR 7.0–15.7); span 254 Hz;
    peak bin level −74.8 dBFS. 195.5/min overall; 144–233 per full 60 s bin, and 119 in the last
    31.4 s.
  - Part B: 3034–3345 Hz; 9.2 kHz/s; 226 Hz span; −64.3 dBFS (bin).
- Per 60 s bin of Part B (from 331.7 s): 78, 87, 49, 48, 61, 64, then **12 and 11** in the last
  two bins (691.7–751.7 s, and the final 45.3 s), which show dusk and night.
- [INFERENCE] Part B's music probably masks some chirps from the tracker, so its rate is a lower
  bound.

**Night pulse train** (`extras.json`, `figs/zoom_740_10.png`):

- Narrowband pulses at **2151 Hz**: interval median 0.429 s (IQR 0.347–0.563), duration median
  59 ms (IQR 32–131); 30 tracks in 735–760 s.
- Tracks of this kind (1.95–2.25 kHz, 40–150 ms) per 60 s over the whole video:
  `[9, 6, 6, 10, 4, 4, 8, 13, 10, 9, 21, 64, 38, 13]`.
  - The 660–720 s and 720–780 s minutes hold 64 and 38. The last entry covers only 18 s.
  - Those minutes show dusk and night streets (`frames/evBscene/sheet_B_scenes_490_660.png`,
    700 and 760 s).
- Source: an insect or amphibian bed [INFERENCE]. The species cannot be determined.

**Background floor** (`ambience.json`, `figs/ambience_floor.png`):

- Method: per 5 s window and band, the 10th percentile of band power. Levels are in dB on the
  analysis scale (sums of STFT power), comparable between parts but not dBFS.
- Part A floor:
  - rises +5.3 dB/octave from 200 Hz to 8 kHz, with its maximum in the 3.3–3.9 kHz bands (the
    chirp band);
  - total floor median −35.3 dB.
- Part B floor:
  - flat, −0.04 dB/octave;
  - median −12.7 dB, which includes the music bed.
- Part B, 4–16 kHz floor by shot:
  - −29.7 to −34.2 dB in the five shots before 648.6 s (day; the fifth also holds the sunset card
    and dusk);
  - −34.5 dB in the 648.6–667.9 s shot (dusk);
  - **−38.1 dB** in the last shot (667.9–798 s, night).
- Stereo width of the quietest 20 % of 50 ms blocks (side/mid): Part A −4.3 dB, Part B −2.2 dB
  (medians). The last two shots give −0.5 and +0.6 dB. The background is wide, not mono.

**Water:**

- The canal is on screen at about 520–540, 565, 574 and 590 s (`sheet_B_scenes_490_660.png`,
  `sheet_B_bright_broadband.png`).
- `water_check.py` compares five canal windows (520–530, 530–540, 560–570, 570–580, 585–595 s)
  with the 21 other 10 s windows from 332 to 622 s (`water_check.json`):

  | Count per 10 s | Canal windows | Other windows, P25 / P50 / P75 (max) |
  |---|---|---|
  | Short rising "bubble-like" elements (1.5–3.5 kHz, 20–40 ms, rise ≥ 80 Hz; `chirps.json`) | 2, 1, 1, 1, 1 | 2 / 3 / 6 (14) |
  | High-frequency tonal elements, all (4–15.5 kHz tracker; `chirps_hf.json`) | 42, 43, 44, 28, 19 | 34 / 45 / 54 (132) |
  | Same, f_min ≥ 4.5 kHz | 22, 9, 19, 12, 8 | 7 / 11 / 16 (29) |

- **No consistent water-specific signature:**
  - Bubble-like counts are not elevated.
  - Above 4.5 kHz, two of five canal windows exceed the reference P75, but none exceeds the
    reference maximum.
- Caveats:
  - The 4–15.5 kHz tracker often locks to the band's lower edge (median f_min about 4.05 kHz),
    hence the third row.
  - Wind and water beds as stationary noise cannot be separated from the music floor here.
- Compare the trailer study's pond-brush blips at 4.3–14.7 kHz
  (`features/video-audio.md` §8.5).

## 9. Repetition of identical recorded samples

**Method** (`sample_reuse.py`, `reuse_components.py`):

- 120 ms snippets from 5 ms before each onset, band-limited to 6 kHz and resampled to 12 kHz.
- Similarity = maximum normalised cross-correlation within ±3 ms.
- Pairs whose time difference equals a verified whole-mix repeat lag (±0.1 s) are excluded.

| Set | n | Nearest-neighbour r, P10 / P50 / P90 | All pairs, P50 / P99 | Pairs with r ≥ 0.9 | Events in groups (r ≥ 0.9) | Largest groups |
|---|---|---|---|---|---|---|
| Part A strong events (peak ≥ −35 dBFS), mix | 876 | 0.28 / 0.53 / 0.81 | 0.09 / 0.43 | 16 | 18 | 4, 3, 3, 3, 3 |
| Part B footsteps (periodic set), percussive part | 126 | 0.50 / 0.93 / 0.97 | 0.12 / 0.95 | 186 (1 excluded as a mix repeat) | **73** | **17, 14**, 7, 7, 6, 4, 4 |

**Footsteps:**

- The 17-member group starts at 332.9 s; its first 12 members run to 634.7 s (the JSON lists only
  the first 12 member times). Medians: centroid 810 Hz, band 293–1594 Hz, 59 ms, −26.9 dBFS.
- The 14-member group starts at 334.5 s, with its 12th member at 679.5 s: 694 Hz, 152–2408 Hz,
  100 ms.
- So the footsteps come from a small pool of recordings.
  - The 73 steps form 13 groups. The JSON lists the 12 largest (17, 14, 7, 7, 6, 4, 4, 3, 3, 2, 2,
    2); the remaining 2 of the 73 make one more pair.
  - The other 53 steps have no twin at r ≥ 0.9.
- [INFERENCE] Different recordings of similar impacts would correlate far lower: the all-pairs
  median is 0.12.
- [INFERENCE] Part A's reuse rate is lower, but overlapping sounds in the montage lower r there, so
  18 is probably a lower bound.

**Why it matters:**

- AGENTS.md rule 9 requires synthesis to "avoid audible repetition (per-event variation derived
  from physics, not random jitter alone)".
- This reference shows how much a sample-based game repeats, and gives us a ready objective test
  (§11, P3).
- An agent cannot judge whether the repetition is audible. That needs a listening pass.

## 10. SFX inventory: timelapse evidence → our physically based synthesis

**Rules** (as in the trailer study, `features/video-audio.md` §9):

- No recorded sample is required (G-ZERO).
- Per-event variation comes from physics, never from random jitter alone.
- Models follow ADR 0016 and the synthesis table in c-aud §8.2
  (`docs/research/critiques/audio-realism.md`).

**Milestones** follow the ADR 0024 draft (§15):

- M3b (playable building prototype) and M4b (character) are silent unless M6 has delivered.
- Construction sounds need the proposed `construction` event, which ADR 0016's M6 revision accepts
  or replaces.

**Scope:** rows that the trailer study already covers (wall units, fence posts, roofs, windows,
lanterns, removal, UI, trees, pond) are only referenced. The rows below add what the timelapse
shows.

| Class (timelapse evidence) | Measured | Plausible physical source [INFERENCE] | Our synthesis (ADR 0016, c-aud §8.2) | Driving simulation signals | Variation from physics | Owner items | Earliest milestone |
|---|---|---|---|---|---|---|---|
| **Low, slow-attack placement sound** (§7.1, reused groups; 2 of 6 crops show stone wall lines) | Centroid 256–421 Hz; band 70–879 Hz; attack 55–260 ms; 84–473 ms; peak −17 to −33 dBFS | Stone units slid or ground into place on soil or a wall bed, then seated | `construction` event as a sequence. (1) Contact-persist scrape of unit on bed: surface-profile excitation (report 08 §4.6), stone–stone or stone–soil roughness spectra. (2) Seating impact: elastic-plastic contact into the unit's proxy bank and the ground's static-surface bank (half-space mobility for terrain; local mobility for a wall bed; G-INSITU damping) | Unit mass and material, bed material, slide distance and speed from the placement animation, normal load (unit weight), seating speed | Profile h(x) seeded from voxel coordinates along the slide; slide speed per unit; unit size from procedural masonry; bed thickness at the contact | 6, 10, 18 | M6 A1 (contact), A2 (surface mobility, G-INSITU), A5 (scrape), plus the `construction` revision; audible at M3b only if M6 has delivered |
| **Building or roof appears as a burst** (A5) | 35/min; centroid 4.76 kHz; band 199–12973 Hz (codec-capped); 102 ms; flatness 0.063; T60-equivalent 0.22 s | Many small elements (tiles, shingles) landing nearly at once | Ensemble renderer (tier C): Poisson tile landings with rate from the roof cascade, each a thin-panel impact (h_nom) onto the roof's static-surface bank; G-ENS keeps the dense case bounded | Tile count, cascade duration (style data), tile size and material, roof pitch | Landing times and positions from the cascade animation; tile sizes from the procedural roof | 6, 10 | M6 A2 (h_nom panels) and A3 (ensemble renderer, G-ENS), plus `construction` |
| **Loud mid placement transients** (A1) | 64/min; −21.6 dBFS; centroid 1.09 kHz; band 94–3480 Hz; 89 ms; attack 23 ms; T60-equivalent 0.23 s | Masonry or timber units set onto beds | As the trailer study's "wall rises unit by unit" row | As there | As there | 6, 10 | As there |
| **Bright click, and a click-plus-noise pair reused identically** (A3) | 64/min; centroid 2.6 kHz; band 223–6135 Hz; 79 ms; T60-equivalent 0.14 s. Pair: 16 ms click (0.5 ms attack, 3.3 kHz) + 64 ms noise at 10.5 kHz, 63 ms apart | Small hard contacts; tool or UI feedback | Hard–hard elastic-plastic contact (c-aud §8.2) of a small prop, or the trailer study's open "UI" decision (a defined physical UI object or silence) | Contact speed from input velocity; prop material | Contact point and speed; never a fixed sample | 8, 10 | M3b decision; M6 A1 |
| **Tonal stingers in the building phase** (A2 + tuned minority) | Harmonic/percussive ≈ 0 dB; 123 ms; T60-equivalent 0.31 s; −45.6 dBFS; tuned to A440 + 4 cents | Musical feedback layer | **Not physical.** ADR 0016 has no music. Decision needed: a soundtrack is authored content, outside rule 9's SFX scope; no AI generation either way | — | — | 10 | Owner decision |
| **Footsteps** (§7.2) | Cadence 112/min (interval 0.535 s); attack 17 ms; 92 ms; T60-equivalent 0.14 s; band 199–2520 Hz; double hits at 50–150 ms; per-block centroid 696–999 Hz; **73 of 126 steps reuse a sample** | Heel then toe (or step then scuff) on packed dirt and paving | c-aud §8.2 footsteps row: heel and toe contacts with sole compliance into the ground's surface model; granular crunch on loose ground (rubble, gravel) through the ensemble tier; wood floors through local mobility (bridges) | Foot contact events from the character (`vx-anim`; M4b): foot, normal speed, body mass, gait phase, ground voxel material, slope, rubble under the foot | Contact speed and position, heel–toe spacing from gait and speed, material under each foot, slope; no two steps alike by construction | 12, 9 (paths wear in), 10 | Events at M4b; audible with M6 A1, A2 and A5 (footsteps are an A5 item), so at M4b only if M6 has delivered, else M9 |
| **Birds by day** (§8) | FM elements 2.4–6 kHz; 37–39 ms; f_max median 3.3–3.5 kHz; FM 9–11 kHz/s; 196/min overhead; 48–87 per 60 s at eye level by day; 12 and 11 in the dusk and night bins | Songbird calls | Not covered by a physics model in ADR 0016 (c-aud: "fauna beds optional and recorded"). Options for the M6 revision: (a) none; (b) developer-supplied recordings as an optional bed (allowed, never required; CI stays at G-ZERO); (c) a physically motivated syrinx or FM-oscillator call model whose parameters come from a habitat and time-of-day state, never random jitter alone | Time of day, tree and foliage density near the listener, weather (rain silences birds), listener height (overhead vs eye level) | Call timing from a per-tree deterministic process seeded by world position; distance and occlusion from propagation | 1, 4 | M6 A5, so M9 |
| **Night insect or amphibian pulse train** (§8) | 2.15 kHz pulses, 0.43 s period, ~59 ms; 38–64/min in dusk and night shots | Insects or frogs | Same options as birds; a pulse-train oscillator per source (physically: a stridulation or resonator model) | Time of day, temperature if simulated, water and vegetation nearby | Per-source period and pitch from world position and temperature | 1, 4 | M6 A5, so M9 |
| **Background bed** (§8) | Wide (quiet side/mid −2.2 dB); 4–16 kHz floor 3.9–8.4 dB lower in the night shot; Part A floor rising +5.3 dB/octave to the 3.3–3.9 kHz chirp band | Wind in foliage, distant fauna, mix bed | c-aud §8.2 "Ambience floor": far-field sources from world state (wind over terrain and vegetation as foliage leaf-collision rates, aeolian tones), encoded in the ambisonic bed | Wind field, vegetation density, time of day, weather | From the world state; gusts from the turbulence spectrum | 1, 4 | M6 A5, so M9 |
| **Water in canals** (§8) | Visible but **not measurable** in this mix | — | c-aud §8.2 water row (Minnaert bubbles from entrainment, drop impacts), plus a far-field flowing-water bed driven by the flow field | Flow speed and turbulence at edges and weirs, entrainment events | Bubble sizes and positions from the flow | 4, 16 | M6 A5 plus vx-fields (M4), so M9 |
| **Timber creaking, rubble settling** | Absent: no destruction in the video | — | See `features/video-audio.md` §10.2–§10.3 | — | — | 13, 18 | — |

## 11. Transferable principles (for ADR 0016's M6 revision and ADR 0024)

**P1. Edits and sounds are coupled, and the sound comes first.**

- In the building montage, audio onsets and visible change correlate at 0.24 (null p99 0.086),
  and the visible change peaks 0.13 s after the onset.
- Our constant scheduling latency (L_sched ≈ 19.3 ms, ADR 0016 §5) is well inside that.
- Recommendation: fire the `construction` event at the first contact of the placement animation,
  not when the animation completes.

**P2. Building is dense and must stay bounded.**

- About 5.2 onsets/s; per class, the median gap to the next onset of any class is 0.09–0.18 s
  (`clusters.json`, `ioi_next_s_q`). The montage inflates this rate.
- It confirms the need for the ensemble tier (G-ENS) and a minimum re-trigger interval per source.
  The trailer study cites the developers' 40 ms rate limit.

**P3. Repetition is measurable, so gate it.**

- Proposed objective check for B-AUD-OBJ ("G-REPEAT", a name for discussion): over any 60 s
  render of a class, no two events may reach a 120 ms snippet cross-correlation of 0.9 or more,
  with the same method as `sample_reuse.py`.
- The reference fails it: 73 of 126 footsteps have such a twin.
- Physics-driven variation (contact point, speed, material under the foot) should pass by
  construction; the test is what shows that it does.
- The developers treat repetition as a defect too: the trailer study quotes the v1.13.0 patch note
  "Remove obvious repetition and sharp cutoff from water erase SFX" (`features/video-audio.md`,
  developer-notes table).

**P4. Footsteps measured at eye level.**

- 112 steps/min, about 17 ms attack, about 90 ms length, T60 ≈ 0.14 s, 200–2500 Hz.
- Frequent double contacts 50–150 ms apart: our heel and toe contacts should come from gait and
  speed, not from a fixed offset.
- Footstep events have the highest median peak of the Part B event clusters (cluster B1
  −31.1 dBFS; the periodic footstep set −31.9 dBFS), in a mix at −32.65 LUFS integrated. They are
  central to owner item 12.

**P5. Ambience follows time of day** (owner items 1 and 4).

- Bird-like chirps fall about 4–7× from day to night (48–87 per 60 s by day; 12 per 60 s, and 11
  in the final 45 s).
- A night pulse bed appears.
- The 4–16 kHz background floor of the night shot is 3.9–8.4 dB below the day shots.
- Our ambience floor should be driven by the time-of-day state, so the time-of-day control changes
  the sound as well as the light.

**P6. The overhead builder view has a sparse, bird-heavy bed.**

- Part A's background is quiet (about 23 dB below Part B's floor, although Part B's includes music)
  and peaks in the 3.3–3.9 kHz bird band.
- Construction event clusters sit on top, with median peaks from −21.6 to −45.6 dBFS (A4, at
  −61.2 dBFS, is ambience-like).
- For the swoop from builder view to third person (owner item 11): crossfade ambience and propagation
  from the distant overhead perspective to the eye-level listener. This is a listener-path change in
  `vx-audio-prop`, not a new mix.

**P7. A slow-attack placement sound fits a slide plus a seat, not an impulse [INFERENCE].**

- The reused low sounds attack in 55–260 ms and last 84–473 ms. Two of their six occurrences
  coincide with stone wall lines on screen (§7.1), so the link is suggestive, not established.
- Owner item 18's "stone grinding" maps onto ADR 0016's contact-persist scrape followed by an
  elastic-plastic seating impact [INFERENCE]. The same model serves building and destruction.

**P8. Music is a separate decision.**

- The reference uses tonal music with sample-identical phrase reuse at irregular lags in the walk.
  In the building phase it uses only a few tuned stingers.
- ADR 0016 has no music. Whether the demo has music, and from what source, is an owner decision
  outside rule 9's SFX scope. AI generation stays excluded.

## 12. Limitations and what cannot be determined

- **Codec and mix:**
  - The track is lossy Opus at 128.5 kb/s with a band limit near 16 kHz.
  - Spectral edges above about 15 kHz and very quiet details are unreliable.
  - The track is a final mix: music masks effects in Part B; Part A is montage-edited.
- **Not determinable:**
  - the speed factor of the timelapse, and the length of each kept stretch;
  - whether the editor added, removed or re-levelled sounds;
  - whether the music, and its exact phrase repeats, come from the game or from post-production;
  - the species of birds or insects, and the material or source behind the bright Part B
    transients.
- **Visual association:**
  - Per-event association is weak where several actions overlap, or where the crops only show
    foliage, smoke or camera drift.
  - Stated associations rest on the crops cited. The reused low sound (§7.1) matches stone work
    in only two of six crops, so its link to stone is unproven.
  - Crops cover a region around the largest frame change; an action outside the crop is missed.
- **Clusters:**
  - Clusters are statistical groupings (k = 6, deterministic), not ground-truth classes.
  - Many T60-equivalent values are on overlapped or truncated events, and they include any reverb
    in the mix.
- **Decoded signal:** levels and peaks are measured on ffmpeg's decode of the Opus stream; detail
  the encoder removed cannot be recovered.
- **HPSS leakage:** music partials leak into the percussive part and transients into the harmonic
  part. That is why footsteps and other Part B events were taken from dedicated selections, not
  from clusters.
- **Machine:** shared and heavily loaded during the study. No timings are reported, and one slow
  script (`verify_repeat.py`) was stopped and replaced (§2).
- **Loudness:** the BS.1770 and LRA implementations are this study's own (as in the trailer
  study). They were not cross-checked against a reference meter here.
- **Hearing:** no claim about how anything sounds is made. A human listening pass is needed for
  any perceptual judgement, including whether the measured repetition is audible.

## 13. Originality and data handling

- The video and every derived file stay in the scratch directory and are never committed.
- Only measured properties and principles are carried forward. No assets, audio, frames, layouts,
  buildings or identity are reused.
- All Python ran with `-I`. Media were passed as arguments, and scripts were kept apart from the
  data directories.

## 14. File index

Everything is under `<scratch>/timelapse/audio/`, scratch only.

- **Report:** `report.md` (this file).
- **Data:**
  - `data/*.json` and `data/*.npz`: all measurements (including `footsteps_blocks.json`,
    `water_check.json`, `splices_20.json` and `splices_30.json`; `splices.json` holds the last run,
    at 30 dB).
  - Decoded audio: `track.wav`, `mid_perc.wav` and `mid_harm.wav`.
- **Figures:**
  - `figs/spectrogram_full.png`, `figs/overview_series.png`, `figs/classify_series.png`;
  - `figs/ssm_rgb.png`, `figs/ambience_floor.png`;
  - zooms `figs/zoom_*.png`; onset overlays `figs/ev_*.png`.
- **Frames:**
  - `frames/sheet_overview.png`, `frames/sheet_seq20.png`;
  - `frames/evA/sheet_*.png` (Part A event crops, before and after);
  - `frames/evB/sheet_*.png` (footsteps, bright transients);
  - `frames/evAprog/sheet_A_progression.png`, `frames/evBscene/sheet_B_scenes_490_660.png`.
- **Scripts:** `scripts/*.py` (§2).

## 15. Independent check (second agent, 2026-12-16)

A second agent re-checked the claims that would most change our design. It did not reuse this
report's decoded files, HPSS or scripts: it decoded the audio itself to 16-bit PCM
(`ffmpeg -nostdin -v error -i "$V" -map 0:a:0 -vn -c:a pcm_s16le -ar 48000 data/audio_s16.wav`;
sample peak −1.74 dBFS, the same as §4), worked on the raw mid signal (L+R)/2 with its own
methods (`check/scripts/`, numpy only), and decoded its own 64x36 video frames. All paths are
under `<scratch>/timelapse/check/`; commands run from there with
`python3 -I`. An agent cannot hear: every statement below is a measurement or what is on screen.
Verdicts: **agree**, **partly agree** (the finding holds but a number or wording needs changing),
**disagree**, **not confirmed** (the check could not settle it).

### 15.1 Results

| # | Claim (this report) | Independent method and result | Verdict |
|---|---|---|---|
| K1 | Part A (0–331.5 s) has no continuous music; Part B (331.5–798 s) carries continuous tonal music (160 of 184 windows) | `a_tonal.py`: "sustained-partial fraction" = power in spectral peaks (≥ 12 dB over a 41-bin average) that persist ≥ 170 ms, over 100–4000 Hz power (STFT 4096/1024, no HPSS). 5 s windows, 2.5 s hop: Part A P10/P50/P90 0.000 / 0.002 / 0.17, 6 of 131 windows > 0.3 (7.5, 10.0, 127.5, 130.0, 252.5, 255.0 s); Part B 0.16 / 0.34 / 0.57, 114 of 185 windows > 0.3; gaps in B at 407.5–415 and 485–490 s. Around the boundary: tonal partials at 327.0–328.0 and 330.0–331.4 s end at 331.5 s, and the Part B music resumes at 334.5 s | **Agree** |
| K2 | Music phrases recur sample for sample at lags 52.88, 60.00, 67.20, 131.76, 184.64 s; not at 16.82 s | `a_pairs.py`: own 3 s windows, raw mid band-passed 80–4000 Hz, max NCC within ±250 ms: 342 s +60.0006 → 0.934; 415 s +52.8819 → 0.976; 415 s +184.6424 → 0.988; 468 s +131.7606 → 0.975; 508 s +67.2007 → 0.992; 516 s +67.2006 → 0.948 (best shift within ±0.2 ms of the stated lag in every case). Controls at lag +2.3 s and −5.1 s: 0.009–0.175. 336 s +60.0008 → 0.83 (partial); 761 s +16.82 → 0.40 (not a repeat) (`data/pairs.log`) | **Agree** |
| K3 | Footstep cadence: ACF period 0.56 s, median interval 0.535 s (112/min), periodic | `a_steps.py`: own onsets from 150–2500 Hz log-spectral flux. ACF period 0.565 s (value 0.104; 0.009 at 1.5 periods, 0.064 at 2 periods); 14 of 15 30-second blocks give 0.51–0.60 s, one gives 1.12 s (two periods). Periodic set: 441 events, interval P10/P50/P90 0.50 / 0.555 / 0.61 s (108 steps/min). Steps occur in every 60 s bin, including 30 in 691.7–751.7 s | **Agree** (0.555 vs 0.535 s median) |
| K4 | Footstep properties: attack 17 ms, −20 dB duration 92 ms, centroid 883 Hz, 90 % band 199–2520 Hz | `a_feat.py` on the 64 footstep times listed in `reuse_groups_B_steps_perc.json` (excess spectrum = post 80 ms minus pre 150–30 ms; 5 ms RMS envelope of 100–4000 Hz): attack 17 ms (IQR 6.8–25), centroid 806 Hz (668–950), band 179–2153 Hz; duration to −20 dB or to 1 dB over the pre-onset bed 49 ms (44–66) | **Partly agree.** Attack, centroid and band agree within 10–15 %. Duration depends on the method: 49 ms above the music bed on the mix vs 92 ms on the HPSS percussive part. Quote "≈ 50–90 ms" |
| K5 | 73 of 126 footsteps have a near-identical twin (NCC ≥ 0.9); groups of 17 and 14 | (a) The report's own groups re-measured on the raw mid signal (100–4000 Hz, 120 ms, ±10 ms): 17-group (first 12) 53 of 66 pairs ≥ 0.9, median 0.940, min 0.79; 14-group (first 12) 48 of 66, median 0.956; 7-group 21 of 21, median 0.969. Controls at +1.37 s: median 0.10, max 0.24. (b) Own detection: of 441 periodic onsets, 158 have a twin ≥ 0.9 after excluding pairs at the mix-repeat lags; groups of 19, 17, 16, 14, 14, 13, 12 … | **Agree**, and the reuse is wider than reported |
| K6 | Double hits 50–150 ms apart are common (72 of 222 intervals); recommendation: heel–toe spacing from gait, not a fixed offset | Own: 122 of 591 inter-onset intervals under 2 s fall at 0.05–0.15 s. `a_dbl.py`: in 13 of the 19 instances of the most-reused step, the same second transient follows 90–100 ms later (group 3 is group 1 shifted by 0.09–0.10 s). 250 ms snippets covering both hits: median NCC 0.88, 25 of 66 pairs ≥ 0.9 | **Agree, with a new detail:** the reference's double hit sits inside one recorded sample at a fixed 90–100 ms offset. That supports the recommendation |
| K7 | Two reused low, slow-attack sounds: group 1 at 5.32 / 14.52 / 18.81 s, group 2 at 13.98 / 175.24 / 177.21 s; centroid 256–421 Hz, band 70–879 Hz, attack 55–260 ms, 84–473 ms | `a_pairs.py`: group 1 NCC 0.992–0.994 on 120 ms; on 300 ms the 18.81 s instance drops to 0.26 because a louder sound overlaps (5 ms RMS peak −13 dBFS). Group 2: 0.954–0.967 on 300 ms. The same recording also occurs at 176.62 and 177.68 s (NCC 0.91 against 13.98 s), so at least 5 times. `a_feat.py`: centroid 186–232 Hz (300 ms window), 209–252 Hz (80 ms); f05 47–64 Hz, f95 475–715 Hz; attack 87–131 ms (264 ms at the overlapped 18.81 s), duration 174–302 ms | **Partly agree.** Identity, slow attack and length are confirmed. The centroid is method-dependent: ≈ 190–250 Hz here vs 256–421 Hz. Quote "≈ 190–420 Hz" |
| K8 | Click plus noise pair identical at 41.06, 251.64, 310.66 s; the click recurs at 329.39 s | `a_pairs.py`, 50 ms, 300–12000 Hz: all 6 pairs 0.972–0.997; controls ≤ 0.09 | **Agree** |
| K9 | A5: bright broadband bursts (centroid 4.76 kHz) coincide with a house, a tower or a roof finish appearing | `a_av.py` excess spectra: centroid 5340 Hz (26.04 s), 3822 (162.48), 2876 (42.31), 5913 (32.30), 3282 (80.62), 1583 (269.50); f95 8.0–14.8 kHz. Own frames (`figs/sheet_A5.png`): a house appears between 26.0 and 26.5 s (the largest change of these times, 1.9 % of pixels); a tower element appears between 162.5 and 163.0 s; 42.0–42.5 s shows only a subtle change | **Partly agree.** Broadband bursts do accompany building appearances, but the centroid of these six spans 1.6–5.9 kHz |
| K10 | Audio onsets and visible change are coupled: r 0.238 at lag 0, maximum 0.267 at +4 frames, null p99 0.086; "the sound comes first" (P1) | `a_av2.py`, own 64x36 video change (share of pixels > 6 levels) against own audio onset series, at lags −15…+15 frames, with a circular-shift null (300 draws). With log-compressed magnitude flux and log-compressed change: r 0.187 at lag 0, maximum 0.238 at +5 frames, null p99 0.073, but broad (0.16 at −2 frames, 0.20 at +8). With linear series: maximum 0.089 (null p99 0.070). With dB spectral flux: none (≤ 0.047, null p99 0.042). Onset-triggered average around the 361 strongest onsets (`a_av3.py`; also on this report's own 96x54 series, `a_av3b.py`): peak at +4 frames, but its height (≈ 0.25 × 10⁻³ of the frame) is within the scatter of a random-time control (up to 0.30–0.45 × 10⁻³) | **Partly agree.** A positive coupling exists for compressive magnitude measures, but it is broad: it mostly reflects co-occurring active stretches. Per-event sync at frame precision, and the +0.13 s "video after audio" lead, are not established. P1 stays a sound design choice, but should not cite the 0.13 s as evidence |
| K11 | Night pulse train at 2151 Hz, 0.43 s period, ≈ 59 ms; 64 and 38 per minute at 660–780 s against ≤ 21 elsewhere | `a_night.py`: 2100–2200 Hz band ≥ 10 dB over its flanks, runs of 30–200 ms. Per 60 s from 0 s: 12, 16, 15, 11, 13, 7, 13, 3, 2, 5, 14, **122, 100** (660–780 s). In 735–760 s: 24 pulses, median interval 0.43 s, ACF period 0.43 s (0.47), duration 75 ms, peak 2156 Hz (23 Hz bins) | **Agree** |
| K12 | 4–16 kHz floor of the night shot 3.9–8.4 dB below the day shots | `a_night.py`: P10 of 0.5 s 4–16 kHz power. Night 671–790 s −19.7 dB; 332–480 s −13.7; 480–615 s −11.2; 616–648.6 s −13.9; 648.6–669.7 s −13.0 (relative dB). So 5.8–8.5 dB lower at night; Part A −32.8 dB | **Agree** |
| K13 | Bird-like FM chirps fall from 48–87 per 60 s by day to 12 and 11 in the last two bins (dusk and night) | `a_chirps.py` (own tracker, 2.4–6 kHz, 5 ms hop, ≥ 3 kHz/s, 25–250 ms): Part B per 60 s 147, 124, 154, 158, 105, 107, **157**, 47. Its night detections are mostly short fragments in noise (`figs/chirpmark_715.png`), so the tracker is not specific enough. Spectrograms (`figs/hooks_day_night.png`, `spec_400_6.png`) show hook-shaped FM calls in some day windows (400–405, 455–457 s) and few at night, but not cleanly countable | **Not confirmed.** The night decline could not be reproduced with an independent detector. The time-of-day principle still rests on K11 and K12 |
| K14 | Part A is not sped up: chirp durations A/B ratio 1.036, f_max ratio 1.061 | Own tracker: median durations 35 ms in both parts (ratio 1.00); median f_max 3402 vs 3250 Hz (ratio 1.047) | **Agree** |

### 15.2 Not re-checked

Tuning (+6.9 cents; the own peak-bin estimate at 11.7 Hz resolution is too coarse to test it);
BS.1770 loudness and LRA; splice counts; cluster rates A0–A5; the water check; music key
estimates.

### 15.3 Verdict

The audio classification holds: no continuous music in the building part, continuous tonal music
with sample-identical phrase reuse in the walk. Also confirmed: footstep cadence, attack and band,
the night pulse train, the night drop of the high-frequency floor, and the identity of the reused
low and click sounds. Measured sample reuse in the footsteps is confirmed and is even larger than
reported. The double hit is a fixed 90–100 ms feature of a recorded sample, which strengthens the
G-REPEAT proposal (P3) and "heel–toe spacing from gait" (P4).

Corrections:

1. Footstep duration is method-dependent (≈ 50–90 ms).
2. The low reused sound's centroid is ≈ 190–420 Hz, depending on the method.
3. A5 burst centroids span 1.6–5.9 kHz.
4. Audio–video coupling is real but broad. The "+0.13 s, sound first" timing is not established,
   so P1 should rest on design reasoning, not on this measurement.
5. The day-to-night bird decline was not confirmed by an independent detector.

**Commands** (from `check/`):

- `python3 -I scripts/a_tonal.py data/audio_s16.wav data/tonal.json`
- `python3 -I scripts/a_pairs.py data/audio_s16.wav data/pairs.json` (music, `data/pairs.log`)
- `python3 -I scripts/a_pairs.py data/audio_s16.wav data/pairs.json groups` (event groups; `data/pairs_groups.json`, pairwise values in `data/pairs_groups.log`)
- `python3 -I scripts/a_steps.py data/audio_s16.wav data/steps.json`
- `python3 -I scripts/a_feat.py data/audio_s16.wav data/feat_steps.json steps_reportgroups 100 4000 80 60 <64 times from reuse_groups_B_steps_perc.json>`
- `python3 -I scripts/a_feat.py data/audio_s16.wav data/feat_low.json low_reused 40 3000 300 300 5.323 14.518 18.806 13.981 175.244 177.208` (and `feat_low80.json` with post 80 ms)
- `python3 -I scripts/a_dbl.py data/audio_s16.wav data/steps.json data/dbl.json`
- `python3 -I scripts/a_night.py data/audio_s16.wav data/night.json`
- `python3 -I scripts/a_chirps.py data/audio_s16.wav data/chirps.json`; `python3 -I scripts/a_specmark.py data/audio_s16.wav data/chirps_list.json 715 5 figs/chirpmark_715.png`; `python3 -I scripts/a_spec.py data/audio_s16.wav <t0> <dur> 1500 4500 figs/hook_<t0>.png 1024 240`
- `python3 -I scripts/v_cuts.py data/g64x36.raw data/cuts.json`; `python3 -I scripts/a_av.py data/audio_s16.wav data/g64x36.raw data/cuts.json data/av.json` (event spectra; its correlation variant excluded frames with mean change > 1.0, which also drops building appearances, so it is superseded by `a_av2.py`); `python3 -I scripts/a_av2.py data/audio_s16.wav data/g64x36.raw data/cuts.json data/av2.json`; `python3 -I scripts/a_av3.py data/audio_s16.wav data/g64x36.raw data/cuts.json data/av3.json`; `python3 -I scripts/a_av3b.py … data/av3b.json <scratch>/timelapse/audio/data/video_local.npz`
