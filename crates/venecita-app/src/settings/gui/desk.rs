//! Where the layout editor draws each display: the arrangement of the desk.
//!
//! The positions are in points of a "desk" coordinate space (the same units as the
//! displays' frames). They come from the layout's `arrangement` when the user placed the
//! displays by hand, else from where the system puts the connected displays, else the
//! displays go in a row in the layout's order.

use std::collections::BTreeMap;

use venecita_core::config::DisplayOffset;
use venecita_core::Rect;

/// The rectangle of each display of a layout on the desk, in the order of `ids`.
///
/// * `sizes`: the size of each display (its frame if connected, else a stand-in).
/// * `stored`: the layout's `arrangement`.
/// * `system`: the top-left corner the system gives each display, if it is connected.
///
/// With nothing stored and every display connected, the system's arrangement is used.
/// Otherwise stored positions are used and the displays without one go to the right of
/// the others, top-aligned.
pub(super) fn arrange(
    ids: &[String],
    sizes: &[(f64, f64)],
    stored: &BTreeMap<String, DisplayOffset>,
    system: &[Option<(f64, f64)>],
) -> Vec<Rect> {
    let use_system = stored.is_empty() && system.iter().all(Option::is_some);
    let mut out: Vec<Option<Rect>> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let (w, h) = sizes[i];
            if use_system {
                system[i].map(|(x, y)| Rect::new(x, y, w, h))
            } else {
                stored
                    .get(id)
                    .map(|o| Rect::new(f64::from(o.x), f64::from(o.y), w, h))
            }
        })
        .collect();
    for i in 0..out.len() {
        if out[i].is_some() {
            continue;
        }
        let placed: Vec<Rect> = out.iter().flatten().copied().collect();
        let x = placed.iter().map(Rect::right).fold(f64::NAN, f64::max);
        let y = placed.iter().map(|r| r.y).fold(f64::NAN, f64::min);
        let (w, h) = sizes[i];
        out[i] = Some(if placed.is_empty() {
            Rect::new(0.0, 0.0, w, h)
        } else {
            Rect::new(x, y, w, h)
        });
    }
    out.into_iter().flatten().collect()
}

/// The smallest rectangle holding every rectangle (an empty one at the origin if none).
pub(super) fn bounds(rects: &[Rect]) -> Rect {
    let Some(first) = rects.first() else {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    };
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.right(), first.bottom());
    for r in &rects[1..] {
        x0 = x0.min(r.x);
        y0 = y0.min(r.y);
        x1 = x1.max(r.right());
        y1 = y1.max(r.bottom());
    }
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Moves `moving` so its edges line up with the nearest edges of `others` that are within
/// `threshold` (horizontally and vertically on their own): displays that touch on the
/// desk are drawn touching, and their tops, bottoms or sides line up.
pub(super) fn snap(moving: Rect, others: &[Rect], threshold: f64) -> Rect {
    let best = |pos: f64, size: f64, edges: &mut dyn Iterator<Item = (f64, f64)>| {
        let mut best: Option<f64> = None;
        for (start, end) in edges {
            // Our start or end on their start or end.
            for candidate in [start, end, start - size, end - size] {
                let d = (candidate - pos).abs();
                if d <= threshold && best.map_or(true, |b| d < (b - pos).abs()) {
                    best = Some(candidate);
                }
            }
        }
        best.unwrap_or(pos)
    };
    let x = best(
        moving.x,
        moving.w,
        &mut others.iter().map(|o| (o.x, o.right())),
    );
    let y = best(
        moving.y,
        moving.h,
        &mut others.iter().map(|o| (o.y, o.bottom())),
    );
    Rect::new(x, y, moving.w, moving.h)
}

/// Whether `r` covers part of any of `others` (touching edges don't count).
pub(super) fn overlaps_any(r: &Rect, others: &[Rect]) -> bool {
    others
        .iter()
        .any(|o| r.intersection(o).is_some_and(|i| i.w > 0.5 && i.h > 0.5))
}

/// The arrangement to store: each display's top-left corner, rounded to whole points.
pub(super) fn offsets(ids: &[String], rects: &[Rect]) -> BTreeMap<String, DisplayOffset> {
    ids.iter()
        .zip(rects)
        .map(|(id, r)| {
            let offset = DisplayOffset {
                x: r.x.round() as i32,
                y: r.y.round() as i32,
            };
            (id.clone(), offset)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_system_arrangement_is_used_until_one_is_stored() {
        let ids = ids(&["lg", "laptop"]);
        let sizes = [(2560.0, 1440.0), (1512.0, 982.0)];
        // The laptop sits below the LG, centered.
        let system = [Some((0.0, 0.0)), Some((524.0, 1440.0))];
        let rects = arrange(&ids, &sizes, &BTreeMap::new(), &system);
        assert_eq!(rects[1], Rect::new(524.0, 1440.0, 1512.0, 982.0));

        let stored = offsets(
            &ids,
            &[
                Rect::new(1512.0, 0.0, 2560.0, 1440.0),
                Rect::new(0.0, 400.0, 1512.0, 982.0),
            ],
        );
        let rects = arrange(&ids, &sizes, &stored, &system);
        assert_eq!(rects[0].x, 1512.0);
        assert_eq!(rects[1], Rect::new(0.0, 400.0, 1512.0, 982.0));
    }

    #[test]
    fn displays_without_a_place_go_in_a_row() {
        let ids = ids(&["a", "b", "c"]);
        let sizes = [(100.0, 50.0), (200.0, 80.0), (100.0, 50.0)];
        // `b` is not connected: no system arrangement, so a row.
        let system = [Some((0.0, 0.0)), None, Some((100.0, 0.0))];
        let rects = arrange(&ids, &sizes, &BTreeMap::new(), &system);
        assert_eq!(
            rects,
            vec![
                Rect::new(0.0, 0.0, 100.0, 50.0),
                Rect::new(100.0, 0.0, 200.0, 80.0),
                Rect::new(300.0, 0.0, 100.0, 50.0),
            ]
        );

        // Only `a` placed by hand: the others follow it on the right, top-aligned.
        let stored = offsets(&ids[..1], &[Rect::new(0.0, 30.0, 100.0, 50.0)]);
        let rects = arrange(&ids, &sizes, &stored, &system);
        assert_eq!(rects[1], Rect::new(100.0, 30.0, 200.0, 80.0));
        assert_eq!(rects[2], Rect::new(300.0, 30.0, 100.0, 50.0));
    }

    #[test]
    fn snapping_lines_up_the_nearest_edges() {
        let lg = Rect::new(0.0, 0.0, 2560.0, 1440.0);
        // Dropped just under the LG, a bit off its left edge: it touches the LG's bottom
        // and lines up with its left side.
        let laptop = Rect::new(30.0, 1460.0, 1512.0, 982.0);
        let snapped = snap(laptop, &[lg], 50.0);
        assert_eq!(snapped, Rect::new(0.0, 1440.0, 1512.0, 982.0));
        // Too far: left as it is.
        let far = Rect::new(300.0, 1600.0, 1512.0, 982.0);
        assert_eq!(snap(far, &[lg], 50.0), far);
        // The right edge lines up with the LG's right edge.
        let right = Rect::new(1040.0, 1440.0, 1512.0, 982.0);
        assert_eq!(snap(right, &[lg], 50.0).right(), lg.right());
    }

    #[test]
    fn touching_is_not_overlapping() {
        let a = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert!(!overlaps_any(&Rect::new(100.0, 0.0, 50.0, 50.0), &[a]));
        assert!(overlaps_any(&Rect::new(90.0, 10.0, 50.0, 50.0), &[a]));
    }

    #[test]
    fn bounds_hold_every_display() {
        let rects = [
            Rect::new(0.0, 400.0, 100.0, 50.0),
            Rect::new(100.0, 0.0, 200.0, 500.0),
        ];
        assert_eq!(bounds(&rects), Rect::new(0.0, 0.0, 300.0, 500.0));
    }
}
