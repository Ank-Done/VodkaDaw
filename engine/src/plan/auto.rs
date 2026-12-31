//! Automations: values that move with the song. A lane is one automation with all the clips of it in the playlist.
use super::{Loc, Plan, Range};
use crate::model::{ClipWhat, Point, Project, Ticks};

#[derive(Debug, Clone, Copy)]
struct Seg {
    at: Ticks,
    len: Ticks,
    from: Ticks,
}

#[derive(Debug, Clone)]
pub(crate) struct Lane {
    pub loc: Loc,
    pub range: Range,
    /// The value while no clip has been reached yet.
    pub base: f32,
    segs: Vec<Seg>,
    points: Vec<Point>,
}

/// How far the way from one point to the next has come at `x` (0 to 1) for a bend of -1 to 1. A positive bend
/// starts slowly and arrives fast, a negative one the other way round. The screens draw the same formula.
pub fn bend(x: f32, bend: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if bend == 0.0 || !bend.is_finite() {
        x
    } else if bend > 0.0 {
        x.powf(1.0 + 3.0 * bend.min(1.0))
    } else {
        1.0 - (1.0 - x).powf(1.0 - 3.0 * bend.max(-1.0))
    }
}

impl Lane {
    /// The place on the knob, 0 to 1, at a time counted from the start of the automation.
    fn curve(&self, t: f64) -> f32 {
        let pts = &self.points;
        let Some(first) = pts.first() else { return 0.0 };
        if t <= first.t as f64 {
            return first.v;
        }
        // The last point that lies at or before t.
        let i = pts.partition_point(|p| (p.t as f64) <= t) - 1;
        let a = pts[i];
        let Some(b) = pts.get(i + 1) else { return a.v };
        let span = (b.t - a.t) as f64;
        if span <= 0.0 {
            return b.v;
        }
        a.v + (b.v - a.v) * bend(((t - a.t as f64) / span) as f32, a.bend)
    }
    /// The value at a tick of the song. Inside a clip it follows the curve; after a clip it stays where the clip
    /// left it, until the next one; before the first clip it is what the project says. So the value depends only
    /// on the place in the song, never on how the player got there.
    pub fn value(&self, tick: f64) -> f32 {
        let n = self.segs.partition_point(|s| (s.at as f64) <= tick);
        if n == 0 || self.points.is_empty() {
            return self.base;
        }
        let s = self.segs[n - 1];
        let local = s.from as f64 + (tick - s.at as f64).min(s.len as f64);
        self.range.at(self.curve(local))
    }
}

pub(super) fn lanes(p: &Project, plan: &mut Plan, notes: &mut Vec<String>) {
    for a in &p.automations {
        let mut segs: Vec<Seg> = p
            .playlist
            .clips
            .iter()
            .filter(|c| !c.mute && !super::notes::lane_muted(p, c.lane))
            .filter(|c| matches!(c.what, ClipWhat::Automation { automation } if automation == a.id))
            .map(|c| Seg { at: c.at, len: c.len, from: c.from })
            .collect();
        if segs.is_empty() {
            continue;
        }
        let Some((loc, range)) = plan.find(&a.target) else {
            notes.push(format!("automation \"{}\": what it moves does not exist; left out", a.name));
            continue;
        };
        segs.sort_by_key(|s| s.at);
        let mut points: Vec<Point> = a
            .points
            .iter()
            .filter(|x| x.v.is_finite())
            .map(|x| Point { t: x.t, v: x.v.clamp(0.0, 1.0), bend: if x.bend.is_finite() { x.bend.clamp(-1.0, 1.0) } else { 0.0 } })
            .collect();
        points.sort_by_key(|x| x.t);
        let base = plan.base(loc);
        plan.autos.push(Lane { loc, range, base, segs, points });
    }
}
