//! The SHARK²-style path scorer — a verbatim port of Kotlin
//! `GestureDecoder.decode` / `resampleInto` / `normalizeInto` / `avgKeyStep`.
//! Every magic constant and the scoring formula are copied from the Kotlin so the
//! two stay bit-for-bit comparable (the bounded twin — see the crate README).

use std::collections::HashMap;

use featherkey_fold::fold_char;
use featherkey_word_standing::Standing;

use crate::GestureIndex;

/// One point of a swipe path (or a key centre), in the caller's coordinate space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

// Constants copied verbatim from GestureDecoder.kt.
const SAMPLES: usize = 24;
const SHAPE_WEIGHT: f32 = 0.3;
const FREQ_MIN: f32 = 0.70;
const FREQ_SPAN: f32 = 8000.0;
const MAX_KEYS: usize = 48;

/// Discounts for words the user has an opinion about (BR-78).
///
/// **Guesses, exactly as `EARN` is** — chosen to sit below `FREQ_MIN` so any
/// evidence outranks any unlearned word, with `Mine` clearly ahead of `Seen`.
/// The tests pin the *ordering*; none may pin these numbers, or tuning them
/// becomes an exercise in editing tests. They move on a device observation
/// showing them wrong, and the observation is recorded with the change.
const MINE_DISCOUNT: f32 = 0.45;
const SEEN_DISCOUNT: f32 = 0.62;

/// The multiplicative discount a word of this `standing` has earned (lower =
/// likelier), or `None` when the user has expressed no opinion and the
/// bundled-frequency curve should decide.
///
/// `None` rather than a default is what lets a caller build an *override map*
/// instead of a full discount table: a word absent from the map and a word the
/// user has no opinion about are then the same fact, and cannot drift apart.
/// Building the full table would need an entry per vocabulary word — around
/// 240 000 across five languages, rebuilt per gesture — and any word it omitted
/// would silently lose its frequency ordering.
#[must_use]
pub fn standing_discount(standing: Standing) -> Option<f32> {
    match standing {
        Standing::Mine => Some(MINE_DISCOUNT),
        Standing::Seen => Some(SEEN_DISCOUNT),
        Standing::Unknown => None,
    }
}

/// The frequency discount for a word at 0-based `rank` (lower discount = better).
/// `u32::MAX` marks an unranked word (no discount). Mirrors the Kotlin `when` arm.
pub(crate) fn freq_discount(rank: u32) -> f32 {
    if rank == u32::MAX {
        1.0
    } else {
        FREQ_MIN + (1.0 - FREQ_MIN) * (rank as f32 / FREQ_SPAN).min(1.0)
    }
}

/// Arc-length resample `points` to `SAMPLES` evenly spaced points. `None` for a
/// degenerate (fewer than two points, or zero-length) path. Mirrors `resampleInto`.
fn resample(points: &[Point]) -> Option<[Point; SAMPLES]> {
    let n = points.len();
    if n < 2 {
        return None;
    }
    let mut cum = vec![0.0f32; n];
    let mut total = 0.0;
    for i in 1..n {
        total += (points[i].x - points[i - 1].x).hypot(points[i].y - points[i - 1].y);
        cum[i] = total;
    }
    if total <= 1e-3 {
        return None;
    }
    let mut out = [Point { x: 0.0, y: 0.0 }; SAMPLES];
    out[0] = points[0];
    let step_len = total / (SAMPLES as f32 - 1.0);
    let mut seg = 1usize;
    for (k, out_pt) in out.iter_mut().enumerate().skip(1).take(SAMPLES - 2) {
        let target = step_len * k as f32;
        while seg < n - 1 && cum[seg] < target {
            seg += 1;
        }
        let (seg_start, seg_end) = (cum[seg - 1], cum[seg]);
        let t = if seg_end > seg_start {
            (target - seg_start) / (seg_end - seg_start)
        } else {
            0.0
        };
        *out_pt = Point {
            x: points[seg - 1].x + (points[seg].x - points[seg - 1].x) * t,
            y: points[seg - 1].y + (points[seg].y - points[seg - 1].y) * t,
        };
    }
    out[SAMPLES - 1] = points[n - 1];
    Some(out)
}

/// Centre and scale-normalise (subtract centroid, divide by RMS radius) so an offset
/// or larger/smaller path of the same shape matches. Mirrors `normalizeInto`.
fn normalize(pts: &[Point; SAMPLES]) -> [Point; SAMPLES] {
    let n = SAMPLES as f32;
    let (mut cx, mut cy) = (0.0, 0.0);
    for p in pts {
        cx += p.x;
        cy += p.y;
    }
    cx /= n;
    cy /= n;
    let mut rms = 0.0;
    for p in pts {
        let (dx, dy) = (p.x - cx, p.y - cy);
        rms += dx * dx + dy * dy;
    }
    rms = (rms / n).sqrt();
    if rms < 1e-3 {
        rms = 1.0;
    }
    let mut out = [Point { x: 0.0, y: 0.0 }; SAMPLES];
    for (o, p) in out.iter_mut().zip(pts.iter()) {
        *o = Point {
            x: (p.x - cx) / rms,
            y: (p.y - cy) / rms,
        };
    }
    out
}

/// Average nearest-neighbour distance between key centres (~one key pitch).
fn avg_key_step(centers: &HashMap<char, Point>) -> f32 {
    let list: Vec<Point> = centers.values().copied().collect();
    if list.len() < 2 {
        return 100.0;
    }
    // With ≥ 2 centres every point has a neighbour, so each `nearest` is a real
    // distance; average them for ~one key pitch.
    let mut sum = 0.0;
    for (i, a) in list.iter().enumerate() {
        let mut nearest = f32::MAX;
        for (j, b) in list.iter().enumerate() {
            if i != j {
                nearest = nearest.min((a.x - b.x).hypot(a.y - b.y));
            }
        }
        sum += nearest;
    }
    sum / list.len() as f32
}

/// The candidate word's ideal path folded into `poly` (accents → base key,
/// non-key characters dropped). `None` if it overflows `MAX_KEYS` or has < 2 keys.
fn word_poly(word: &str, centers: &HashMap<char, Point>) -> Option<Vec<Point>> {
    let mut poly = Vec::with_capacity(MAX_KEYS);
    for ch in word.chars() {
        if let Some(c) = centers.get(&fold_char(ch)) {
            if poly.len() >= MAX_KEYS {
                return None;
            }
            poly.push(*c);
        }
    }
    if poly.len() < 2 {
        None
    } else {
        Some(poly)
    }
}

/// The blended location+shape distance of a candidate's ideal `poly` against the
/// already-resampled `gesture`. `None` if the poly resamples degenerate. This is the
/// SHARK² two-channel score before the frequency/learned discount.
fn geometric_base(
    gesture: &[Point; SAMPLES],
    n_gesture: &[Point; SAMPLES],
    poly: &[Point],
    step: f32,
) -> Option<f32> {
    let ideal = resample(poly)?;
    let n_ideal = normalize(&ideal);
    let (mut loc, mut shape) = (0.0f32, 0.0f32);
    for i in 0..SAMPLES {
        loc += (gesture[i].x - ideal[i].x).hypot(gesture[i].y - ideal[i].y);
        shape += (n_gesture[i].x - n_ideal[i].x).hypot(n_gesture[i].y - n_ideal[i].y);
    }
    Some(loc / SAMPLES as f32 + SHAPE_WEIGHT * step * (shape / SAMPLES as f32))
}

/// Best-matching words for `path`, most likely first (empty if not a gesture).
/// `path` and `centers` must be in the same coordinate space. `rank_of` returns a
/// word's 0-based frequency rank (`u32::MAX` = unranked).
///
/// `bias` is an **override map**, not a discount table: it carries only the words
/// the user has evidence about (see [`standing_discount`]), and a word absent
/// from it falls through to the bundled-frequency curve. That fallback is what
/// keeps a profile with no learned data decoding exactly as bundled frequency
/// dictates (BR-78, invariant I-3).
pub fn decode(
    path: &[Point],
    centers: &HashMap<char, Point>,
    index: &GestureIndex,
    rank_of: impl Fn(&str) -> u32,
    bias: &HashMap<String, f32>,
    limit: usize,
) -> Vec<String> {
    if path.len() < 3 || centers.is_empty() {
        return Vec::new();
    }
    let step = avg_key_step(centers);
    let prune_r = step * 1.7;
    let gesture = match resample(path) {
        Some(g) => g,
        None => return Vec::new(),
    };
    let n_gesture = normalize(&gesture);
    let (start, end) = (gesture[0], gesture[SAMPLES - 1]);

    // Only words whose first key lies within the prune radius of the gesture start
    // can match, so scan just those buckets rather than every word.
    let mut scored: Vec<(String, f32)> = Vec::new();
    for (first_key, first_c) in centers {
        if (start.x - first_c.x).hypot(start.y - first_c.y) > prune_r {
            continue;
        }
        for entry in index.bucket(*first_key) {
            let last_c = match centers.get(&entry.last) {
                Some(c) => c,
                None => continue,
            };
            if (end.x - last_c.x).hypot(end.y - last_c.y) > prune_r {
                continue;
            }
            let poly = match word_poly(&entry.word, centers) {
                Some(p) => p,
                None => continue,
            };
            let base = match geometric_base(&gesture, &n_gesture, &poly, step) {
                Some(b) => b,
                None => continue,
            };
            let discount = bias
                .get(entry.bias_key())
                .copied()
                .unwrap_or_else(|| freq_discount(rank_of(&entry.word)));
            scored.push((entry.word.clone(), base * discount));
        }
    }
    top_unique(scored, limit)
}

/// Sort by ascending score (best first, ties broken by word for determinism), then
/// take the first `limit` distinct words.
fn top_unique(mut scored: Vec<(String, f32)>, limit: usize) -> Vec<String> {
    scored.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    let mut out: Vec<String> = Vec::with_capacity(limit);
    for (word, _) in scored {
        if !out.contains(&word) {
            out.push(word);
        }
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests;
