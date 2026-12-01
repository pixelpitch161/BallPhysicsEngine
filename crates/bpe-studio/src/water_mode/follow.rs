//! The camera's shot on the Water stage (part 9c): the keyed shot, or with Follow on the travel the
//! follow gives, off the final's follow maps in the Final view where the final is made and off the
//! draft's elsewhere (`bpe_kit::things::water::camera`).

use std::cell::RefCell;
use std::sync::Arc;

use bpe_kit::things::water::camera::{FollowData, Shots};
use bpe_water::follow::{FollowFrame, FollowGrid, Summary};
use bpe_water::take::chunk;
use glam::Vec2;

use super::final_job::WaterView;
use super::final_view::{self, FinalShown};
use crate::app::Studio;

/// What the stage keeps for the shot: the travel worked out so far, and the final's follow maps read
/// so far.
#[derive(Default)]
pub struct StageFollow {
    shots: RefCell<Shots>,
    taken: RefCell<Option<TakeFollow>>,
}

/// A take's follow maps, read a chunk at a time as the final is made.
struct TakeFollow {
    print: u64,
    /// The chunks read (seconds), and the frames good when it last looked.
    read: u32,
    good: u32,
    summary: Summary,
    frames: Arc<Vec<FollowFrame>>,
}

/// The camera's 9:16 shot at the playhead: its middle and its size, in world pixels.
pub fn shot_at(studio: &Studio) -> (Vec2, Vec2) {
    shots_at(studio, &[studio.time])[0]
}

/// The camera's shot at each of `times` (water seconds), following the water the stage shows.
pub fn shots_at(studio: &Studio, times: &[f64]) -> Vec<(Vec2, Vec2)> {
    let follow = &studio.water_stage.follow;
    let (scene, reg) = (&studio.scene, &studio.kit.registry);
    let parts = studio.water_draft.setup.as_ref().map(|s| s.mover_things()).unwrap_or_default();
    let mut shots = follow.shots.borrow_mut();
    if let Some(frames) = final_frames(studio) {
        let id = studio.water_final.found.as_ref().and_then(|f| f.status.take.as_ref()).map_or(0, |t| t.print);
        return shots.shots_at(scene, reg, times, Some(FollowData { frames: &frames, parts: &parts, id }));
    }
    let job = studio.water_draft.job.as_ref();
    match job.and_then(|j| j.follow_frames()) {
        Some(guard) => {
            let data = FollowData { frames: &guard.1, parts: &parts, id: guard.0.wrapping_add(1 << 63) };
            shots.shots_at(scene, reg, times, Some(data))
        }
        None => shots.shots_at(scene, reg, times, None),
    }
}

/// The final's follow frames when the Final view shows the final at the playhead.
fn final_frames(studio: &Studio) -> Option<Arc<Vec<FollowFrame>>> {
    let wf = &studio.water_final;
    let found = wf.found.as_ref()?;
    if wf.view != WaterView::Final || final_view::shown_at(found, studio.time) == FinalShown::NotMade {
        return None;
    }
    let take = found.status.take.as_ref()?;
    let good = found.status.good;
    let mut taken = studio.water_stage.follow.taken.borrow_mut();
    if taken.as_ref().is_none_or(|t| t.print != take.print || good < t.good) {
        let summary = Summary::new(FollowGrid::of(&take.layout()));
        *taken = Some(TakeFollow { print: take.print, read: 0, good: 0, summary, frames: Arc::default() });
    }
    let t = taken.as_mut()?;
    if t.good != good {
        t.good = good;
        let dir = wf.finals.take_dir(take.print);
        let before = t.summary.frames().len();
        // (A second the final is only partly good in is read again once more of it is: `push` skips the
        // frames it has.)
        while t.read * 60 < good {
            let Ok(maps) = chunk::read_follow(&dir, t.read) else { break };
            for m in maps.iter().filter(|m| m.frame < good) {
                t.summary.push(m);
            }
            if (t.read + 1) * 60 > good {
                break;
            }
            t.read += 1;
        }
        if t.summary.frames().len() != before {
            t.frames = Arc::new(t.summary.frames().to_vec());
        }
    }
    Some(t.frames.clone())
}
