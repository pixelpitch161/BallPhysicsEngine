//! Which of the video's Water clips play their scenes' finals (Water mode part 10, plan decision 9):
//! each kept Water scene's final as the finals folder has it, and for each Water clip whether that
//! final covers what the clip shows. Worked out again when the video changes, and at most once a
//! second otherwise (a final made in Build mode or by an export shows up within a second). The
//! lanes mark the clips it doesn't cover "Draft", the inspector says which the clip plays, and the
//! Export window lists the scenes.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use bpe_cli::water_clip::{KeptFinal, covers, kept_final};
use bpe_core::video::{ClipId, KeptId, Video};
use bpe_kit::Kit;
use bpe_kit::things::water::finals::Finals;

/// How often the finals are looked at again while the video stays as it is.
pub const RECHECK: Duration = Duration::from_secs(1);

/// How soon after the video changes they are looked at again (a slider moved changes the video
/// every frame; the folder isn't read each time).
pub const SOON: Duration = Duration::from_millis(250);

/// The video's Water scenes' finals as last looked at.
#[derive(Default)]
pub struct VideoFinals {
    /// Each kept Water scene's final.
    found: BTreeMap<KeptId, KeptFinal>,
    /// Each Water clip (on both lanes): whether its scene's final covers it.
    clips: BTreeMap<ClipId, bool>,
    /// The video's revision and when they were looked at.
    at: Option<(u64, Instant)>,
}

/// A kept Water scene in the Export window: its name, how many clips play it and whether its final
/// covers them all.
#[derive(Clone, Debug, PartialEq)]
pub struct FinalRow {
    pub kept: KeptId,
    pub name: String,
    pub clips: usize,
    pub covered: bool,
}

impl VideoFinals {
    /// Looks at the finals in `finals` again for `video` at `revision`: [`RECHECK`] after the last
    /// look while the video stays as it is, [`SOON`] after it once it changed, and not while a clip
    /// is `dragging`. Whether that changed which clips their finals cover (after the first look):
    /// the still frame is then drawn again.
    pub fn refresh(
        &mut self,
        video: &Video,
        revision: u64,
        kit: &Kit,
        finals: &Finals,
        now: Instant,
        dragging: bool,
    ) -> bool {
        let Some((r, when)) = self.at else {
            self.look(video, kit, finals);
            self.at = Some((revision, now));
            return false;
        };
        let wait = if r == revision { RECHECK } else { SOON };
        if dragging || now.saturating_duration_since(when) < wait {
            return false;
        }
        let before = std::mem::take(&mut self.clips);
        self.look(video, kit, finals);
        self.at = Some((revision, now));
        self.clips != before
    }

    /// Whether any of the video's clips is a Water clip (looked at once a second).
    pub fn any(&self) -> bool {
        !self.clips.is_empty()
    }

    /// Looks at the finals now.
    pub fn look(&mut self, video: &Video, kit: &Kit, finals: &Finals) {
        self.found.clear();
        self.clips.clear();
        for (&id, kept) in &video.scenes {
            if kept.scene.sim == bpe_core::SimKind::Water
                && let Ok(found) = kept_final(&kept.scene, kit, finals)
            {
                self.found.insert(id, found);
            }
        }
        let fps = video.settings.fps;
        for clip in video.all_clips() {
            let Some(f) = self.found.get(&clip.scene) else { continue };
            let first = video.frames(clip.offset).max(0) as u32;
            let frames = video.frames(clip.length).max(1) as u32;
            self.clips.insert(clip.id, covers(&f.status, &f.speeds, fps, first, frames));
        }
    }

    /// Whether Water clip `clip`'s final covers it (`None`: not a Water clip, or not looked at).
    pub fn covered(&self, clip: ClipId) -> Option<bool> {
        self.clips.get(&clip).copied()
    }

    /// Kept Water scene `kept`'s final.
    pub fn scene(&self, kept: KeptId) -> Option<&KeptFinal> {
        self.found.get(&kept)
    }

    /// The prints of the kept Water scenes' finals that are whole and their own (an export keeps
    /// them for good, Water fixes R1).
    pub fn complete_takes(&self) -> Vec<u64> {
        let whole = |f: &&KeptFinal| f.status.own && f.status.complete();
        self.found.values().filter(whole).filter_map(|f| f.status.take.as_ref().map(|t| t.print)).collect()
    }

    /// The kept Water scenes that clips play, in the video's order.
    pub fn rows(&self, video: &Video) -> Vec<FinalRow> {
        let mut rows: Vec<FinalRow> = Vec::new();
        for clip in video.all_clips() {
            let Some(covered) = self.covered(clip.id) else { continue };
            match rows.iter_mut().find(|r| r.kept == clip.scene) {
                Some(row) => {
                    row.clips += 1;
                    row.covered &= covered;
                }
                None => {
                    let name = video.scenes.get(&clip.scene).map_or_else(String::new, |k| k.name.clone());
                    rows.push(FinalRow { kept: clip.scene, name, clips: 1, covered });
                }
            }
        }
        rows
    }
}
