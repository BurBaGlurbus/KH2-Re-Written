//! What an event's project name (record 0x00) switches, from the PC
//! executable (Steam build 15194255). FUN_1402ceb60 sets the event mode
//! DAT_140b65408 from the name at the event's start (FUN_1403acd40 /
//! FUN_1403ad1c0) and again for each subtitle record (FUN_1402cb5d0):
//!
//! - a name starting `re_` gives 0x11;
//! - a name containing one of `TELOP` gives 0x20, or 0x21 when it starts
//!   `lm_`;
//! - a name containing one of `SUMMARY` (the story recaps) gives 0x130,
//!   and fades the field's music out over 0x1e0 (FUN_140155260);
//! - anything else gives 0.
//!
//! Bit 0x100 is the recap subtitle: the subtitle window (WINDOW_CREDIT,
//! FUN_1403bb520) stands at y 0x18d instead of 0x16d with its text at size
//! 28 (FUN_1403b0990), and draws without the 0.8 scale the others get
//! (FUN_1403bc420).

/// The table at 0x140740700.
pub const TELOP: [&str; 8] = [
    "tr_event_113",
    "tt_event_531",
    "lm_event_901",
    "lm_event_902",
    "lm_event_903",
    "lm_event_904",
    "lm_event_905",
    "tt_event_707",
];

/// The table at 0x140740750: the story recaps.
pub const SUMMARY: [&str; 74] = [
    "al_event_103s",
    "al_event_107s",
    "al_event_117s",
    "al_event_302s",
    "al_event_502s",
    "bb_event_104s",
    "bb_event_208s",
    "bb_event_206s",
    "bb_event_110s",
    "ca_event_104s",
    "ca_event_202s",
    "ca_event_204s",
    "ca_event_106s",
    "ca_event_121s",
    "ca_event_316s",
    "ca_event_212s",
    "ca_event_516s",
    "ca_event_111s",
    "hb_event_605s",
    "hb_event_301s",
    "hb_event_421s",
    "hb_event_516s",
    "hb_event_510s",
    "hb_event_907s",
    "hb_event_204s",
    "hb_event_416s",
    "he_event_124s",
    "he_event_126s",
    "he_event_140s",
    "he_event_103s",
    "he_event_201s",
    "he_event_206s",
    "he_event_118s",
    "he_event_137s",
    "lk_event_108s",
    "lk_event_203s",
    "lk_event_205s",
    "lk_event_208s",
    "lm_event_204s",
    "lm_event_402s",
    "lm_event_103s",
    "lm_event_303s",
    "lm_event_411s",
    "lm_event_404s",
    "mu_event_104s",
    "mu_event_211s",
    "nm_event_106s",
    "nm_event_210s",
    "nm_event_119s",
    "nm_event_121s",
    "nm_event_206s",
    "po_event_502s",
    "po_event_203s",
    "po_event_103s",
    "po_event_303s",
    "po_event_402s",
    "tr_event_103s",
    "tr_event_106s",
    "tr_event_204s",
    "tr_event_111s",
    "tt_event_100s",
    "tt_event_200s",
    "tt_event_400s",
    "tt_event_600s",
    "tt_event_304s",
    "tta_event_502s",
    "tt_event_206s",
    "tt_event_505s",
    "tt_event_004s",
    "tt_event_300s",
    "wi_event_113s",
    "wi_event_114s",
    "wi_event_115s",
    "wi_event_104s",
];

/// The recap subtitle bit of the mode.
pub const RECAP_SUBTITLE: u16 = 0x100;

/// FUN_1402ceb60: the event mode of a project name.
pub fn mode(name: &str) -> u16 {
    if name.starts_with("re_") {
        0x11
    } else if TELOP.iter().any(|t| name.contains(t)) {
        if name.starts_with("lm_") { 0x21 } else { 0x20 }
    } else if SUMMARY.iter().any(|s| name.contains(s)) {
        0x130
    } else {
        0
    }
}

/// The subtitle's text scale and the line its block stands on (screen
/// units, 512 × 416): the recap window at y 0x18d with text size 28 on the
/// event font's 32 [I: the cell height of font 4] and no further scale;
/// the others at 0x16d moved to 400, at the font's own size, then scaled
/// by 0.8 about that line.
pub fn subtitle_scale_and_line(mode: u16) -> (f32, f32) {
    if mode & RECAP_SUBTITLE != 0 {
        (28. / 32., 397.)
    } else {
        (0.8, 400.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_picks_the_mode_in_the_exe_order() {
        assert_eq!(mode("re_event_001"), 0x11);
        assert_eq!(mode("tt_event_531"), 0x20);
        assert_eq!(mode("lm_event_903"), 0x21);
        assert_eq!(mode("tt_event_100s"), 0x130);
        assert_eq!(mode("tta_event_502s"), 0x130);
        assert_eq!(mode("tt_event_100"), 0);
        assert_eq!(mode("tt_event_201"), 0);
        assert_eq!(subtitle_scale_and_line(0x130), (0.875, 397.));
        assert_eq!(subtitle_scale_and_line(0x20), (0.8, 400.));
    }
}
