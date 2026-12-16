//! **PROVISIONAL** tier presets of [`LodPolicy`] (ADR 0020 §12: "Tier presets are provisional
//! until the M8 ADR"). Nothing in M1 depends on these values; the M8 ADR decides them.
//!
//! Every value carries its source, or is marked *placeholder*:
//!
//! | Field | LOW | MID | HIGH | Source |
//! |---|---|---|---|---|
//! | `internal_res` | 2560 × 1440 | 2560 × 1440 | 2560 × 1440 | height: 01/05's convention θ = 60°/1440 on every tier (05 §4.1; ADR 0007 Context); width: placeholder (enters no formula) |
//! | `vfov` | 60° | 60° | 60° | 05 §4.1 (θ = 60°/1440); ADR 0020 §12's test values |
//! | `q` | 2 | 1 | 0.5 | ADR 0007 Context; 05 §4.6 tier table |
//! | `window_shape` | Full | Full | Full | ADR 0020 §12 (M1 freezes `Full`; 05 §4.6's annular option is rejected in M1) |
//! | `hysteresis_chunks` | 1 | 1 | 1 | placeholder |
//! | `levels` | 7 (LOD 0–6) | 6 (LOD 0–5) | 5 (LOD 0–4) | 05 §4.6 ("full clipmap windows to 2,200 m") |
//!
//! **Open point for the M8 ADR.** ACCEPTANCE's tier table renders LOW from 720p, MID from 1080p
//! and HIGH from 2160p internal resolution. Under `θ = vfov / res_y` those heights would give
//! `d_0` = 8.59 / 25.78 / 103.13 m instead of 05's 17.19 / 34.38 / 68.75 m (computed; README),
//! and 05 §4.6's VRAM budgets assume the latter. These presets keep 05's budget convention (1440
//! rows on every tier) so their hand-off distances match ADR 0007 and 05 §4.6.

use crate::policy::{LodPolicy, WindowShape};
use core::f32::consts::FRAC_PI_3;

/// A PROVISIONAL tier preset: a [`LodPolicy`] plus the number of clipmap levels.
///
/// `levels` is not a `LodPolicy` field (ADR 0020 §12 lists the policy's fields exactly); it is
/// the level count passed to [`crate::ClipmapRings::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierPreset {
    /// Tier name (ACCEPTANCE's tier table).
    pub name: &'static str,
    /// The provisional policy.
    pub policy: LodPolicy,
    /// Number of clipmap levels (LOD `0..levels`), so that `d_levels ≥ 2,200 m` (05 §4.6).
    pub levels: u8,
}

/// PROVISIONAL (M8 ADR decides). Hysteresis 1 chunk is a placeholder.
const fn provisional(name: &'static str, q: f32, levels: u8) -> TierPreset {
    TierPreset {
        name,
        policy: LodPolicy {
            internal_res: (2560, 1440),
            vfov: FRAC_PI_3,
            q,
            window_shape: WindowShape::Full,
            hysteresis_chunks: 1,
        },
        levels,
    }
}

/// **PROVISIONAL** LOW preset: q = 2, d_0 ≈ 17.19 m, LOD 0–6. See the module table for sources.
pub const PROVISIONAL_LOW: TierPreset = provisional("LOW", 2.0, 7);

/// **PROVISIONAL** MID preset: q = 1, d_0 ≈ 34.38 m, LOD 0–5. See the module table for sources.
pub const PROVISIONAL_MID: TierPreset = provisional("MID", 1.0, 6);

/// **PROVISIONAL** HIGH preset: q = 0.5, d_0 ≈ 68.75 m, LOD 0–4. See the module table for sources.
pub const PROVISIONAL_HIGH: TierPreset = provisional("HIGH", 0.5, 5);

/// All three **PROVISIONAL** presets, LOW to HIGH.
pub const PROVISIONAL_TIER_PRESETS: [TierPreset; 3] = [PROVISIONAL_LOW, PROVISIONAL_MID, PROVISIONAL_HIGH];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_validate_and_reach_2200_m() {
        for (preset, d0) in PROVISIONAL_TIER_PRESETS.iter().zip([17.19, 34.38, 68.75]) {
            let g = preset.policy.validate().unwrap();
            assert!(g.nests());
            assert!((preset.policy.handoff_distance_m(0) - d0).abs() < 0.005, "{}", preset.name);
            // 05 §4.6: the levels cover out to 2,200 m, and one level fewer would not.
            assert!(preset.policy.handoff_distance_m(preset.levels) >= 2200.0, "{}", preset.name);
            assert!(preset.policy.handoff_distance_m(preset.levels - 1) < 2200.0, "{}", preset.name);
        }
    }

    /// The open point stated in the module docs: ACCEPTANCE's internal heights would change d_0.
    #[test]
    fn acceptance_internal_heights_would_change_d0() {
        for (preset, res_y, d0) in [
            (PROVISIONAL_LOW, 720, 8.594),
            (PROVISIONAL_MID, 1080, 25.783),
            (PROVISIONAL_HIGH, 2160, 103.132),
        ] {
            let p = LodPolicy { internal_res: (1, res_y), ..preset.policy };
            assert!(
                (p.handoff_distance_m(0) - d0).abs() < 5e-4,
                "{}: {}",
                preset.name,
                p.handoff_distance_m(0)
            );
        }
    }
}
