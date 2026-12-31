//! Where the islands of one screen go.
use crate::state::{State, What};
use crate::ui::Ctx;
use crate::views::{bar, note};
use smooth_compose::painter::Shared;
use smooth_compose::Finish;
use smooth_core::config::{Afloat, Along, Edge, Glass, Island, Style};
use smooth_core::layout::{apart, balance, fit_apps, give_way, grow, row, Give, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const MARGIN: f32 = 8.0;
/// Between the islands and the end of the glass they all lie on.
const RIM: f32 = 4.0;

/// Between the pill and the edge of the screen.
fn air(st: &State) -> f32 {
    match st.bar().style {
        Style::Classic => 2.0,
        // The line needs its place at the edge.
        Style::Line => st.bar().air.max(6.0),
        _ => st.bar().air,
    }
}
/// How much of the screen the bar takes, from the edge.
pub fn depth(st: &State, edge: Edge) -> f32 {
    let thick = st.bar().thick + if edge.upright() { 10.0 } else { 0.0 };
    thick + if st.bar().style == Style::Classic { air(st) * 2.0 } else { air(st) + MARGIN / 2.0 }
}
/// How far into the screen the islands of a row reach that were made larger, or `None` if there are none. One that only
/// comes at times counts always, so that the maximised windows stay as they are.
fn enlarged(st: &State, other: bool, second: bool) -> Option<f32> {
    let b = st.bar();
    let thick = bar::thick(st);
    let of = |i: &Island| {
        let zoom = if b.across(*i) == second && (second || b.afloat(*i).is_none()) { zoom(st, &What::Island(*i)) } else { 1.0 };
        let own = if b.edge.upright() { bar::width(st) } else { bar::height(st) };
        // In the bar all of them stand on one line; across from it, each has the same air at the edge.
        let off = if second || b.edge.upright() { (thick - own * zoom).max(0.0) } else { thick - own };
        (zoom > 1.0).then_some(air(st) + off / 2.0 + own * zoom)
    };
    b.islands(other).iter().filter_map(of).reduce(f32::max)
}
/// How much of a screen each row needs, from its edge: the bar, and the one across from it, if there is one. `other`:
/// not the main screen.
pub fn rows(st: &State, other: bool) -> (f32, Option<f32>) {
    let deep = |second| depth(st, st.bar().edge).max(enlarged(st, other, second).map_or(0.0, |d| d + MARGIN / 2.0));
    (deep(false), st.bar().islands(other).iter().any(|i| st.bar().across(*i)).then(|| deep(true)))
}
/// The part of that in which there is something to see.
pub fn seen(st: &State, other: bool) -> (f32, Option<f32>) {
    let deep = |second| reach(st).max(enlarged(st, other, second).unwrap_or(0.0));
    (deep(false), rows(st, other).1.map(|_| deep(true)))
}
/// The same without what was made larger.
pub fn reach(st: &State) -> f32 {
    air(st) + bar::thick(st) + if st.bar().style == Style::Classic { air(st) } else { 0.0 }
}

/// The glass under all islands, in the styles that have it: one piece, or one under each group of them.
pub fn plates(st: &State, ctx: Ctx, all: &[(Island, Rect)]) -> Vec<Rect> {
    let edge = st.bar().edge;
    let deep = reach(st);
    let across = |from: f32, long: f32, thick: f32, off: f32| match edge {
        Edge::Bottom => rect(from, ctx.h - off - thick, long, thick),
        Edge::Top => rect(from, off, long, thick),
        Edge::Left => rect(off, from, thick, long),
        Edge::Right => rect(ctx.w - off - thick, from, thick, long),
    };
    match st.bar().style {
        Style::Bare | Style::Line => vec![],
        // Only those that were joined, and where they are next to each other.
        Style::Islands => {
            let (from, to) = (|r: Rect| edge.along(r.x, r.y), |r: Rect| edge.along(r.right(), r.bottom()));
            let thick = |r: Rect| if edge.upright() { r.w } else { r.h }.min(bar::thick(st));
            let mut runs: Vec<(f32, f32, f32)> = vec![];
            let mut open = false;
            for w in all.windows(2) {
                let ((a, ra), (b, rb)) = (w[0], w[1]);
                let room = from(rb) - to(ra);
                if !st.bar().joined(a, b) || !(0.0..=st.bar().spacing.gap() + 2.0).contains(&room) {
                    open = false;
                    continue;
                }
                match runs.last_mut().filter(|_| open) {
                    Some(r) => (r.1, r.2) = (to(rb), r.2.max(thick(rb))),
                    None => runs.push((from(ra), to(rb), thick(ra).max(thick(rb)))),
                }
                open = true;
            }
            runs.into_iter().map(|(from, to, t)| across(from, to - from, t, air(st) + (bar::thick(st) - t) / 2.0)).collect()
        }
        // A little over the edges, so that its rim is only seen where the screen goes on.
        Style::Classic => vec![across(-1.0, edge.along(ctx.w, ctx.h) + 2.0, deep + 1.0, -1.0)],
        Style::Strip => {
            // Where there is no more than the usual room between two islands, the glass goes on.
            let near = st.bar().spacing.gap() + RIM * 2.0 + 2.0;
            let mut ends: Vec<_> = all.iter().map(|i| (edge.along(i.1.x, i.1.y), edge.along(i.1.right(), i.1.bottom()))).collect();
            ends.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut groups: Vec<(f32, f32)> = vec![];
            for (from, to) in ends {
                match groups.last_mut() {
                    Some(g) if from - g.1 <= near => g.1 = g.1.max(to),
                    _ => groups.push((from, to)),
                }
            }
            groups.into_iter().map(|(from, to)| across(from - RIM, to - from + RIM * 2.0, bar::thick(st), air(st))).collect()
        }
    }
}
/// How far the shade behind the line reaches into the screen.
pub fn shade(st: &State) -> f32 {
    reach(st) + 24.0
}
/// How round that is.
pub fn plate_round(st: &State, r: Rect) -> f32 {
    if st.bar().style == Style::Classic {
        0.0
    } else {
        st.cfg.look.corners.bar(r.w.min(r.h) / 2.0)
    }
}
/// Whether an island of that size does without glass of its own, `under` being what `plates` says. What is larger than the
/// bar, like a notification, keeps it.
pub fn bare(st: &State, r: Rect, mut under: impl Iterator<Item = Rect>) -> bool {
    slim(st, r) && (st.bar().style != Style::Islands || under.any(|p| p.contains(r.cx(), r.cy())))
}
fn slim(st: &State, r: Rect) -> bool {
    let across = if st.bar().edge.upright() { r.w } else { r.h };
    across <= bar::thick(st) + 0.5
}
/// The glass of the bar itself. There is more to read on what is larger, so that is always whole.
pub fn finish(st: &State) -> Finish {
    match st.cfg.look.glass {
        Glass::Flat => Finish::Flat,
        Glass::Clear => Finish::Clear,
        Glass::Liquid => Finish::Liquid,
        _ => Finish::Full,
    }
}
pub fn finish_of(st: &State, r: Rect) -> Finish {
    if slim(st, r) {
        finish(st)
    } else {
        Finish::Full
    }
}

/// The strip along that side, where the bar would be.
pub fn strip(st: &State, ctx: Ctx, edge: Edge) -> Rect {
    let d = depth(st, edge);
    match edge {
        Edge::Bottom => rect(0.0, ctx.h - d, ctx.w, d),
        Edge::Top => rect(0.0, 0.0, ctx.w, d),
        Edge::Left => rect(0.0, 0.0, d, ctx.h),
        Edge::Right => rect(ctx.w - d, 0.0, d, ctx.h),
    }
}
/// Whether that point is so far from the bar that an island there no longer looks for its place among the others.
pub fn away(st: &State, ctx: Ctx, now: Edge, x: f32, y: f32) -> bool {
    let far = match now {
        Edge::Bottom => ctx.h - y,
        Edge::Top => y,
        Edge::Left => x,
        Edge::Right => ctx.w - x,
    };
    far >= depth(st, now) + 60.0
}
/// An island was pulled to that point: the side the whole bar goes to, if it is one.
pub fn toward(st: &State, ctx: Ctx, now: Edge, x: f32, y: f32) -> Option<Edge> {
    if x < 0.0 || y < 0.0 || x > ctx.w || y > ctx.h {
        return None;
    }
    let far = |e: Edge| match e {
        Edge::Bottom => ctx.h - y,
        Edge::Top => y,
        Edge::Left => x,
        Edge::Right => ctx.w - x,
    };
    if !away(st, ctx, now, x, y) {
        return None;
    }
    let near = [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right].into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
    let all = if near.upright() { ctx.w } else { ctx.h };
    (near != now && far(near) < all * 0.3).then_some(near)
}

/// How much larger than usual something is drawn.
pub fn zoom(st: &State, w: &What) -> f32 {
    match w {
        What::Island(i) => match st.bar().afloat(*i) {
            Some(a) => a.zoom,
            None => st.bar().spot(*i).map_or(1.0, |s| s.zoom),
        },
        _ => 1.0,
    }
}
/// Whether that point is at the edge across from the bar, where islands stand in a row of their own.
pub fn across(st: &State, ctx: Ctx, y: f32) -> bool {
    let near = depth(st, st.bar().edge) + 12.0;
    match st.bar().edge {
        Edge::Bottom => y < near,
        Edge::Top => y > ctx.h - near,
        _ => false,
    }
}
/// The second row: each island as near to its own place as the others allow, and all of them on one line.
/// `held` is on the pointer, so the others make way for it.
fn second(st: &State, sh: &Shared, ctx: Ctx, held: Option<Island>) -> Vec<(Island, Rect)> {
    let size = |i: Island, a: Afloat| {
        let s = bar::size(st, sh, ctx, i);
        (s.0 * a.zoom, s.1 * a.zoom)
    };
    let all = st.bar().islands(ctx.other).iter().filter(|i| st.bar().across(**i) && bar::present(st, **i));
    let all: Vec<_> = all.filter_map(|i| Some((*i, size(*i, st.bar().afloat(*i)?), st.bar().afloat(*i)?.x * ctx.w))).collect();
    let mut all = all;
    // Too many for this screen: the last ones go, but never what is always there.
    let gap = st.bar().spacing.gap();
    while all.iter().map(|a| a.1 .0 + gap).sum::<f32>() - gap > ctx.w - MARGIN * 2.0 {
        let Some(n) = all.iter().rposition(|a| !a.0.fixed() && Some(a.0) != held).filter(|_| all.len() > 1) else { break };
        all.remove(n);
    }
    let row = apart(all.iter().map(|(i, s, x)| Placed { kind: *i, x: x - s.0 / 2.0, w: s.0 }).collect(), held, ctx.w, gap, MARGIN);
    let (thick, air) = (bar::thick(st), air(st));
    let place = |p: Placed<Island>| {
        let h = all.iter().find(|a| a.0 == p.kind).map_or(thick, |a| a.1 .1);
        // What is larger than the row reaches into the screen.
        let off = air + (thick - h).max(0.0) / 2.0;
        (p.kind, rect(p.x, if st.bar().edge == Edge::Bottom { off } else { ctx.h - off - h }, p.w, h))
    };
    row.into_iter().map(place).collect()
}
/// The panel that an island far from the bar turns into: over it, and away from the edge it is at.
fn unfolded(ctx: Ctx, r: Rect, s: (f32, f32)) -> Rect {
    let on = |at: f32, long: f32, all: f32| at.min(all - long - MARGIN).max(MARGIN).round();
    let y = if r.cy() < ctx.h / 2.0 { r.y } else { r.bottom() - s.1 };
    rect(on(r.cx() - s.0 / 2.0, s.0, ctx.w), on(y, s.1, ctx.h), s.0, s.1)
}
/// The place of an island that is not in the row, clear of the bar and of the edges of the screen.
/// How much of the free room of the bar is before something of that size with its middle there.
pub fn share(ctx: Ctx, edge: Edge, middle: f32, w: f32) -> f32 {
    let room = edge.along(ctx.w, ctx.h) - MARGIN * 2.0 - w;
    if room > 0.0 {
        ((middle - w / 2.0 - MARGIN) / room).clamp(0.0, 1.0)
    } else {
        0.5
    }
}
fn adrift(st: &State, sh: &Shared, ctx: Ctx, i: Island, a: Afloat) -> Rect {
    let (w, h) = bar::size(st, sh, ctx, i);
    let (w, h) = (w * a.zoom, h * a.zoom);
    let (bar, second) = rows(st, ctx.other);
    let deep = |e: Edge| match second {
        _ if st.bar().edge == e => bar,
        Some(d) if !e.upright() => d,
        _ => MARGIN,
    };
    let on = |at: f32, long: f32, all: f32, from: f32, to: f32| (at * all - long / 2.0).min(all - to - long).floor().max(from);
    rect(on(a.x, w, ctx.w, deep(Edge::Left), deep(Edge::Right)), on(a.y, h, ctx.h, deep(Edge::Top), deep(Edge::Bottom)), w, h)
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    // Everybody begins at full size, whatever it was the last time.
    (ctx.tight, ctx.left) = (0, 0);
    let order = st.bar().islands(ctx.other);
    let (gap, slot) = (st.bar().spacing.gap(), bar::slot(st));
    let edge = st.bar().edge;
    let side = edge.upright();
    let len = if side { ctx.h } else { ctx.w };
    let long = |s: (f32, f32)| if side { s.1 } else { s.0 };
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order
        .iter()
        .filter(|i| bar::present(st, **i) && st.bar().afloat(**i).is_none())
        .map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { long(bar::size(st, sh, *ctx, *i)) * zoom(st, &What::Island(*i)) } })
        .collect();
    // The apps take what the others leave.
    let apps = order.contains(&Island::Apps);
    let n = if apps { st.shown().len() } else { 0 };
    let fit = |items: &mut Vec<Item<Island>>, ctx: &mut Ctx, first: bool| loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (if apps { 10.0 + slot } else { 0.0 }, len - MARGIN * 2.0 - others - if apps && ctx.left != 0 { bar::LEFT_OUT } else { 0.0 });
        let shown = fit_apps(n, slot, least, room);
        if shown >= n.min(4) && room >= least {
            break shown;
        }
        // Too tight: apps matter more than the widgets, and of those alike the furthest from the pill gives way first.
        let far = |i: Island| order.iter().position(|o| *o == i).unwrap_or(mid).abs_diff(mid);
        let rows: Vec<_> = items.iter().map(|i| i.kind).filter(|i| !i.fixed()).map(|i| Give { kind: i, rank: st.bar().rank(i), far: far(i), shrinks: !side && ctx.small(st, i) < i.steps() }).collect();
        match give_way(&rows, room < least) {
            Some((i, true)) => {
                ctx.squeeze(i);
                let w = long(bar::size(st, sh, *ctx, i)) * zoom(st, &What::Island(i));
                items.iter_mut().filter(|x| x.kind == i).for_each(|x| x.w = w);
            }
            Some((out, false)) => {
                items.retain(|i| i.kind != out);
                // Those that only make way for an open panel are back in a moment.
                if first {
                    ctx.left |= 1 << out as u32;
                }
            }
            None => break shown,
        }
    };
    let widen = |items: &mut Vec<Item<Island>>, ctx: Ctx| {
        for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
            i.w = long(bar::size(st, sh, ctx, Island::Apps));
        }
    };
    ctx.apps = fit(&mut items, ctx, true);
    widen(&mut items, *ctx);
    // The apps in the middle; without them it is the pill.
    let heart = if apps { Island::Apps } else { Island::Pill };
    let docked = st.bar().along == Along::Dock;
    let around = |items: &[Item<Island>]| {
        let w = items.iter().find(|i| i.kind == heart).filter(|_| docked)?.w;
        Some(grow(items, Placed { kind: heart, x: ((len - w) / 2.0).round(), w }, 0.5, len, gap, MARGIN))
    };
    if docked {
        balance(&mut items, heart, len, gap, MARGIN);
    }
    let mut placed = around(&items).unwrap_or_else(|| row(&items, len, gap, st.bar().along.share(), MARGIN));
    // Those with a place of their own go there. The others keep the one they have in the row, if there is room.
    let own = |placed: Vec<Placed<Island>>, first| {
        let at = |p: Placed<Island>| match st.bar().spot(p.kind) {
            Some(s) if first != Some(p.kind) => Placed { x: MARGIN + s.at * (len - MARGIN * 2.0 - p.w), ..p },
            _ => p,
        };
        apart(placed.into_iter().map(at).collect(), first, len, gap, MARGIN)
    };
    if st.bar().apart {
        placed = own(placed, None);
    }
    if let Some((was, s)) = grown.and_then(|(i, s)| Some((*placed.iter().find(|p| p.kind == i)?, s))) {
        // Next to a panel there is less room, so some of the apps go behind the button for more of them.
        for i in items.iter_mut().filter(|i| i.kind == was.kind) {
            i.w = long(s);
        }
        ctx.apps = fit(&mut items, ctx, false);
        widen(&mut items, *ctx);
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == was.kind).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        // They stay there next to a panel as well, unless something would have to go for it.
        let still = around(&items).filter(|p| {
            let at = |v: &[Placed<Island>]| v.iter().find(|i| i.kind == heart).map(|i| i.x + i.w / 2.0);
            p.len() == items.len() && at(p).is_some_and(|x| (x - len / 2.0).abs() <= 1.0)
        });
        placed = if st.bar().apart {
            // The panel over the middle of its island, and only what it would cover goes aside.
            let there = |i: &Item<Island>| placed.iter().find(|p| p.kind == i.kind).map(|p| Placed { x: p.x + (p.w - i.w) / 2.0, w: i.w, ..*p });
            own(items.iter().filter_map(there).collect(), Some(was.kind))
        } else {
            still.unwrap_or_else(|| grow(&items, was, hold, len, gap, MARGIN))
        };
    }
    let (thick, air) = (bar::thick(st), air(st));
    let c = *ctx;
    let loose = order.iter().filter(|i| bar::present(st, **i) && !st.bar().across(**i)).filter_map(|i| Some((*i, adrift(st, sh, c, *i, st.bar().afloat(*i)?))));
    let loose = loose.chain(second(st, sh, c, st.held)).map(|(i, r)| match grown {
        Some((g, s)) if g == i => (i, unfolded(c, r, s)),
        _ => (i, r),
    });
    if side {
        let place = |p: Placed<Island>| {
            let w = match grown {
                Some((i, s)) if i == p.kind => s.0,
                _ => bar::size(st, sh, *ctx, p.kind).0 * zoom(st, &What::Island(p.kind)),
            };
            // The islands stand on one line, and what is wider than they are reaches into the screen.
            let in_line = air + (thick - w.min(thick)) / 2.0;
            (p.kind, rect(if edge == Edge::Left { in_line } else { ctx.w - in_line - w }, p.x, w, p.w))
        };
        return placed.into_iter().map(place).chain(loose).collect();
    }
    let bottom = edge == Edge::Bottom;
    let line = if bottom { ctx.h - air - thick / 2.0 } else { air + thick / 2.0 };
    let place = |p: Placed<Island>| {
        let zoom = zoom(st, &What::Island(p.kind));
        // One that was made larger reaches into the screen.
        let rest = if p.kind == Island::Pill { thick } else { bar::height(st) * zoom.min(1.0) };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::size(st, sh, *ctx, Island::Pill).1,
            _ => bar::height(st) * zoom,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).chain(loose).collect()
}

/// Where Start opens: over the middle of the apps, or as near to it as its button allows, which stays below it.
/// On a screen without the apps it is over the pill.
pub fn start_anchor(st: &State, all: &[(Island, Rect)]) -> Option<Rect> {
    let of = |i: Island| all.iter().find(|p| p.0 == i).map(|p| p.1);
    of(Island::Apps)
        .map(|r| {
            let b = bar::start_place(st, r);
            if st.bar().edge.upright() {
                b.offset(0.0, (r.cy() - b.cy()).clamp(0.0, 120.0))
            } else {
                b.offset((r.cx() - b.cx()).clamp(0.0, 280.0), 0.0)
            }
        })
        .or_else(|| of(Island::Pill))
}
/// The most room a panel that floats next to the bar has, away from the edge.
pub fn free(st: &State, ctx: Ctx) -> (f32, f32) {
    st.on(ctx.monitor);
    let edge = st.bar().edge;
    let taken = air(st) + bar::thick(st) + 10.0 + MARGIN;
    if edge.upright() {
        (ctx.w - taken, ctx.h - MARGIN * 2.0)
    } else {
        (ctx.w - MARGIN * 2.0, ctx.h - taken)
    }
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let r = beside(st, ctx, from, s, gap);
    let covers = |r: &Rect| r.x < from.right() && r.right() > from.x && r.y < from.bottom() && r.bottom() > from.y;
    if !covers(&r) {
        return r;
    }
    // Next to an island far from the bar there may be more room on its other side.
    let (right, low) = ((ctx.w - s.0 - MARGIN).max(MARGIN), (ctx.h - s.1 - MARGIN).max(MARGIN));
    let sides = match st.bar().edge {
        Edge::Bottom => (r.x, from.bottom() + gap),
        Edge::Top => (r.x, from.y - gap - s.1),
        Edge::Left => (from.x - gap - s.0, r.y),
        Edge::Right => (from.right() + gap, r.y),
    };
    // Above and below there may be too little of it, but rarely also to the left and to the right.
    let more = [sides, (from.right() + gap, r.y), (from.x - gap - s.0, r.y)];
    more.into_iter().map(|(x, y)| rect(x.clamp(MARGIN, right), y.clamp(MARGIN, low), s.0, s.1)).find(|r| !covers(r)).unwrap_or(r)
}
fn beside(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let edge = st.bar().edge;
    let bar = air(st) + bar::thick(st);
    if edge.upright() {
        let reach = bar - 3.0;
        let x = if edge == Edge::Left { from.right().max(reach) + gap } else { from.x.min(ctx.w - reach) - gap - s.0 };
        let y = (from.cy() - s.1 / 2.0).clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN));
        return rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), y, s.0, s.1);
    }
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - bar;
    let y = if st.bar().edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(bar - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// Where something of size `s` goes in a part of the screen, clear of the bar and, if there is room, of what is in `taken`.
fn perched(st: &State, ctx: Ctx, (column, upper): (u8, bool), s: (f32, f32), taken: &[Rect]) -> Rect {
    let deep = |e: Edge| if st.bar().edge == e { rows(st, ctx.other).0 } else { MARGIN };
    let (left, right) = (deep(Edge::Left), (ctx.w - deep(Edge::Right) - s.0).max(MARGIN));
    let (high, low) = (deep(Edge::Top), (ctx.h - deep(Edge::Bottom) - s.1).max(MARGIN));
    let try_at = |column: u8, upper: bool| {
        let x = match column {
            0 => left,
            1 => ((ctx.w - s.0) / 2.0).round().clamp(MARGIN, right.max(MARGIN)),
            _ => right,
        };
        let mut r = rect(x, if upper { high } else { low }, s.0, s.1);
        // Past whatever is in the way, towards the middle of the screen. Each of them can only be passed once.
        for _ in 0..=taken.len() {
            let Some(t) = taken.iter().find(|t| t.x < r.right() && t.right() > r.x && t.y < r.bottom() && t.bottom() > r.y) else { return Some(r) };
            r.y = if upper { t.bottom() + 10.0 } else { t.y - 10.0 - s.1 };
            if r.y < high || r.y > low {
                return None;
            }
        }
        None
    };
    // Somewhere else at the same height, or at the other end, rather than on top of an open panel.
    let across: [u8; 3] = if column == 0 {
        [0, 1, 2]
    } else if column == 1 {
        [1, 2, 0]
    } else {
        [2, 1, 0]
    };
    let all = across.iter().flat_map(|c| [(*c, upper), (*c, !upper)]);
    all.into_iter().find_map(|(c, u)| try_at(c, u)).unwrap_or(rect([left, ((ctx.w - s.0) / 2.0).round(), right][column as usize], if upper { high } else { low }, s.0, s.1))
}
/// The places of a notification, and of the number beside it. Both move together.
/// `from`: the clock. `taken`: open panels and islands far from the bar.
pub fn note(st: &State, sh: &Shared, ctx: Ctx, from: Rect, taken: &[Rect]) -> Option<(Rect, Option<Rect>)> {
    st.card()?;
    let (s, n) = (note::size(st, sh), note::count_size(st, sh));
    let beside = if st.stacked() == 0 { 0.0 } else { n.0 + note::COUNT_GAP };
    if let Some(cell) = st.cfg.alerts.perch.cell() {
        let all = perched(st, ctx, cell, (s.0 + beside, s.1), taken);
        let y = if cell.1 { all.y } else { all.bottom() - n.1 };
        return Some((rect(all.x, all.y, s.0, s.1), (beside > 0.0).then(|| rect(all.right() - n.0, y, n.0, n.1))));
    }
    let mut all = above(st, ctx, from, (s.0 + beside, s.1), 10.0);
    // A tall panel leaves no room above it, but there is some next to it.
    if !st.bar().edge.upright() && all.y < from.bottom() && from.y < all.bottom() && from.x - 10.0 - all.w >= MARGIN {
        all.x = from.x - 10.0 - all.w;
        all.y = if st.bar().edge == Edge::Top { from.y } else { from.bottom() - all.h };
    }
    // On the side of the bar.
    let y = if st.bar().edge == Edge::Top { all.y } else { all.bottom() - n.1 };
    Some((rect(all.x, all.y, s.0, s.1), (beside > 0.0).then(|| rect(all.right() - n.0, y, n.0, n.1))))
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (edge, deep) = (st.bar().edge, depth(st, st.bar().edge));
    if edge == Edge::Left && x < deep || edge == Edge::Right && x > ctx.w - deep {
        return above(st, ctx, rect(if edge == Edge::Left { deep } else { ctx.w - deep }, y, 0.0, 0.0), s, 4.0);
    }
    let bottom = edge == Edge::Bottom;
    if !edge.upright() && if bottom { y > ctx.h - deep } else { y < deep } {
        return above(st, ctx, rect(x, if bottom { ctx.h - deep } else { deep }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}
/// The same, moved by so much, but never off the screen.
pub fn moved(ctx: Ctx, s: (f32, f32), by: (f32, f32)) -> Rect {
    let m = middle(ctx, s);
    let on = |at: f32, long: f32, all: f32| at.clamp(MARGIN, (all - long - MARGIN).max(MARGIN)).round();
    rect(on(m.x + by.0, s.0, ctx.w), on(m.y + by.1, s.1, ctx.h), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    use smooth_core::config::{Dance, PILL};
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true };
        (Ctx { apps: 0, monitor: 0, other: false, tight: 0, left: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn some_islands_come_only_when_there_is_something_to_show() {
        let (_, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Todo, Island::Memory, Island::Status, Island::Pill, Island::Apps];
        st.each_bar();
        assert!(bar::present(&st, Island::Todo));
        // For the memory there is no such time.
        st.cfg.bar.timely = vec![Island::Todo, Island::Memory];
        st.each_bar();
        assert!(!bar::present(&st, Island::Todo) && bar::present(&st, Island::Memory));
        st.todos = vec![smooth_core::store::Todo { text: "x".into(), done: false, day: st.today() }];
        assert!(bar::present(&st, Island::Todo));
        st.todos[0].done = true;
        assert!(!bar::present(&st, Island::Todo));
    }
    #[test]
    fn islands_get_smaller_before_they_go_and_the_essential_ones_stay() {
        use smooth_core::config::Rank;
        assert!(Island::ALL.len() <= 32, "there are two bits for each");
        let sh = shared();
        let extra = [Island::Memory, Island::Cpu, Island::Network, Island::Rings, Island::Github, Island::Clocks, Island::Disk];
        let (mut squeezed, mut gone) = (false, false);
        for w in (640..2200).rev().step_by(40) {
            let (mut ctx, mut st) = screen(w as f32, 1080.0);
            st.cfg.bar.order = [&extra[..], &[Island::Status, Island::Pill, Island::Apps]].concat();
            // The furthest from the pill would go first.
            st.cfg.bar.ranks = [(Island::Memory, Rank::Essential), (Island::Disk, Rank::Low)].into();
            st.each_bar();
            let v = islands(&st, &sh, &mut ctx, None);
            let tight = ctx.tight;
            assert_eq!(ctx.left.count_ones() as usize, extra.len() - extra.iter().filter(|i| v.iter().any(|x| x.0 == **i)).count(), "{w}");
            assert_eq!((islands(&st, &sh, &mut ctx, None), ctx.tight), (v.clone(), tight), "the same again on {w}");
            let there = |i| v.iter().any(|x| x.0 == i);
            let left = extra.iter().filter(|i| there(**i)).count();
            squeezed |= left == extra.len() && ctx.small(&st, Island::Disk) == 2;
            gone |= left > 0 && left < extra.len() - 1;
            assert!(there(Island::Memory) || left == 0, "{w}");
            assert!(!there(Island::Disk) || left == extra.len(), "{w}");
            for (i, r) in &v {
                assert!(r.x >= 0.0 && r.right() <= w as f32, "{i:?} {r:?} on {w}");
            }
        }
        assert!(squeezed && gone, "{squeezed} {gone}");
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn the_whole_bar_stays_next_to_the_start_menu() {
        use smooth_core::config::Spacing;
        use smooth_core::tasks::Task;
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0)] {
            for many in [3, 13, 16, 30] {
                let (mut ctx, mut st) = screen(w, h);
                (st.cfg.bar.spacing, st.cfg.bar.pill_width) = (Spacing::Wide, 410.0);
                st.cfg.bar.order = vec![Island::Memory, Island::Status, Island::Pill, Island::Apps];
                st.tasks = (0..many).map(|i| Task { id: format!("app{i}"), windows: vec![i + 1], pinned: false }).collect();
                let here = format!("{many} apps on {w}x{h}");
                let rest = islands(&st, &sh, &mut ctx, None);
                let before = ctx.apps;
                for grown in [(Island::Pill, (640.0, 700.0)), (Island::Status, (384.0, 500.0))] {
                    let v = islands(&st, &sh, &mut ctx, Some(grown));
                    for must in [Island::Status, Island::Pill, Island::Apps] {
                        assert!(v.iter().any(|i| i.0 == must), "{must:?} is gone: {here}");
                    }
                    assert!(w < 1920.0 || v.len() == rest.len(), "{v:?}: {here}");
                    assert!(ctx.apps <= before && ctx.apps >= (many as usize).min(4), "{} of {before}: {here}", ctx.apps);
                    assert!(v.windows(2).all(|p| p[0].1.right() < p[1].1.x), "{v:?}: {here}");
                    assert!(v[0].1.x >= MARGIN && v[v.len() - 1].1.right() <= w - MARGIN, "{v:?}: {here}");
                }
                assert_eq!(islands(&st, &sh, &mut ctx, None), rest, "closed, all is as before: {here}");
                assert_eq!(ctx.apps, before, "{here}");
            }
        }
    }
    #[test]
    fn islands_get_smaller_when_they_are_pulled() {
        let sh = shared();
        let (ctx, mut st) = screen(2560.0, 1440.0);
        st.cfg.bar.clocks = vec![smooth_core::config::City::Lisbon];
        st.typing = Some(smooth_platform::typing::Typing { short: "PT".into(), name: String::new() });
        st.call = Some(smooth_platform::voice::Call { exe: r"C:\D\Discord.exe".into(), since: 0, mic_off: false, sound_off: false });
        // These have nothing to leave out while there is nothing to say.
        let bare = [Island::Downloads, Island::Mail, Island::Battery, Island::Custom, Island::Weather, Island::Ai, Island::ScreenTime];
        for i in Island::ALL.iter().filter(|i| i.steps() > 0 && !bare.contains(i)) {
            let mut was = f32::MAX;
            for n in 0..=i.steps() {
                st.cfg.bar.small.insert(*i, n);
                let w = bar::size(&st, &sh, ctx, *i).0;
                assert!(w < was && w > 30.0, "{i:?} at {n}: {w} after {was}");
                was = w;
            }
        }
    }
    #[test]
    fn a_line_comes_when_it_is_sung() {
        let (_, mut st) = screen(1920.0, 1080.0);
        st.cfg.home.lyrics = true;
        st.lyrics = Some(smooth_core::lyrics::Lyrics { lines: vec![(10.0, "one".into()), (12.0, "two".into()), (14.0, "three".into())] });
        let playing = |position, playing| smooth_platform::media::Track {
            app: String::new(),
            title: "A song".into(),
            artist: "Somebody".into(),
            cover: None,
            playing,
            position,
            duration: 13.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            shuffle: None,
            repeat: None,
            sources: 1,
        };
        st.track = Some(playing(11.7, true));
        assert_eq!(st.lyric(), Some("one"));
        let wait = st.next_lyric().unwrap();
        assert!(wait.as_millis() <= 200, "{wait:?}");
        std::thread::sleep(wait + std::time::Duration::from_millis(1));
        // Up at once, and not later than it is sung.
        assert_eq!(st.lyric(), Some("two"));
        // The last line lies behind the end of the song, and a paused song goes nowhere.
        assert_eq!(st.next_lyric(), None);
        st.track = Some(playing(10.5, false));
        assert_eq!(st.next_lyric(), None);
    }
    #[test]
    fn the_song_keeps_its_place_when_its_buttons_come() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title: "A song with quite a long name".into(),
            artist: "Somebody".into(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 200.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            shuffle: None,
            repeat: None,
            sources: 1,
        });
        assert!(st.pill() == crate::state::Pill::Media);
        for width in [0.0, 320.0] {
            st.cfg.bar.pill_width = width;
            st.controls = false;
            let was = bar::size(&st, &sh, ctx, Island::Pill).0;
            st.controls = true;
            let now = bar::size(&st, &sh, ctx, Island::Pill).0;
            assert!((now - was).abs() <= 1.0 || was < 200.0 && now > was, "{was} to {now}");
        }
    }
    #[test]
    fn the_words_of_a_song_have_more_room() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title: "Song".into(),
            artist: "Somebody".into(),
            cover: None,
            playing: true,
            position: 20.0,
            duration: 200.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            shuffle: None,
            repeat: None,
            sources: 1,
        });
        let wide = |st: &State| bar::size(st, &sh, ctx, Island::Pill).0;
        let name = wide(&st);
        // Without words the name stays, whatever was chosen.
        st.cfg.home.words = true;
        assert!(st.words().is_none() && wide(&st) == name);
        st.cfg.home.lyrics = true;
        // While they are on their way, and for a song that has none, the room is already theirs.
        let room = wide(&st);
        assert!(st.words().is_none() && room > name);
        let long = "so many words that they would never fit on a single line of the pill, however hard one tries";
        st.lyrics = Some(smooth_core::lyrics::Lyrics { lines: vec![(10.0, long.into()), (150.0, "short".into())] });
        assert_eq!(st.words(), Some((long, Some("short"))));
        let most = wide(&st);
        assert_eq!(most, room);
        st.lyrics = Some(smooth_core::lyrics::Lyrics { lines: vec![(10.0, "short".into())] });
        assert_eq!(st.words(), Some(("short", None)));
        // Between two lines as well.
        assert!(wide(&st) > name && most == wide(&st) && most < 440.0, "{name}, {}, {most}", wide(&st));
        st.lyrics = Some(smooth_core::lyrics::Lyrics { lines: vec![(90.0, "later".into())] });
        assert!(st.words().is_none() && wide(&st) == most);
        // The name of another song changes nothing either.
        (st.cfg.home.words, st.track.as_mut().unwrap().title) = (false, long.into());
        assert_eq!(wide(&st), name);
        st.cfg.home.words = true;
        // Whoever chose a width keeps it.
        st.cfg.bar.pill_width = 320.0;
        let own = wide(&st);
        st.cfg.home.words = false;
        assert_eq!(wide(&st), own);
        // Whatever happens to the song, the pill stays as it is.
        for (words, width) in [(false, 0.0), (true, 0.0), (true, PILL.0), (false, 240.0), (true, 420.0)] {
            (st.cfg.home.words, st.cfg.bar.pill_width) = (words, width);
            let mut all = vec![];
            for dance in Dance::ALL {
                st.cfg.home.dance = *dance;
                for (controls, playing, next) in [(false, true, true), (true, true, true), (true, false, true), (false, false, false), (true, true, false)] {
                    st.controls = controls;
                    let t = st.track.as_mut().unwrap();
                    (t.playing, t.can_next) = (playing, next);
                    all.push(wide(&st));
                }
            }
            assert!(all.iter().all(|w| (w - all[0]).abs() < 0.01), "{words} {width}: {all:?}");
        }
    }
    #[test]
    fn the_bar_goes_where_an_island_is_pulled() {
        let (ctx, st) = screen(1920.0, 1080.0);
        for (now, x, y, to) in [
            (Edge::Bottom, 960.0, 5.0, Some(Edge::Top)),
            (Edge::Bottom, 5.0, 500.0, Some(Edge::Left)),
            (Edge::Bottom, 1915.0, 500.0, Some(Edge::Right)),
            // Along the bar it only changes the order, also at its ends.
            (Edge::Bottom, 5.0, 1070.0, None),
            (Edge::Bottom, 1915.0, 1000.0, None),
            // In the middle nobody can tell what is meant.
            (Edge::Bottom, 960.0, 500.0, None),
            (Edge::Left, 960.0, 1075.0, Some(Edge::Bottom)),
            (Edge::Left, 40.0, 5.0, None),
            (Edge::Top, 960.0, 1075.0, Some(Edge::Bottom)),
            // On another screen.
            (Edge::Bottom, 2000.0, 500.0, None),
        ] {
            assert_eq!(toward(&st, ctx, now, x, y), to, "from {now:?} to {x}, {y}");
        }
    }
    #[test]
    fn the_bar_keeps_its_distance_from_the_edge() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            for style in Style::ALL {
                for far in [0.0, 8.0, 32.0] {
                    let (mut ctx, mut st) = screen(1920.0, 1080.0);
                    (st.cfg.bar.edge, st.cfg.bar.style, st.cfg.bar.air) = (edge, *style, far);
                    let v = islands(&st, &sh, &mut ctx, None);
                    let off = |r: Rect| match edge {
                        Edge::Bottom => ctx.h - r.bottom(),
                        Edge::Top => r.y,
                        Edge::Left => r.x,
                        Edge::Right => ctx.w - r.right(),
                    };
                    let deep = |r: Rect| off(r) + if edge.upright() { r.w } else { r.h };
                    let here = format!("{edge:?} {style:?} {far}");
                    let least = v.iter().map(|i| off(i.1)).fold(f32::MAX, f32::min);
                    match style {
                        Style::Classic => assert!((0.0..=5.0).contains(&least), "{here}: {least}"),
                        Style::Line => assert!(least >= far.max(6.0) - 0.5 && least <= far.max(6.0) + 5.0, "{here}: {least}"),
                        _ => assert!(least >= far - 0.5 && least <= far + 5.0, "{here}: {least}"),
                    }
                    // Maximised windows end before it.
                    let (kept, _) = rows(&st, false);
                    assert!(v.iter().all(|i| deep(i.1) <= kept) && kept < 110.0, "{here}: {kept}");
                    for p in plates(&st, ctx, &v) {
                        assert!(deep(p) <= kept + 0.1, "{here}: {p:?} in {kept}");
                    }
                }
            }
        }
        let (_, st) = screen(1920.0, 1080.0);
        assert_eq!(depth(&st, Edge::Bottom), 58.0, "as it was before there was a choice");
    }
    #[test]
    fn start_opens_next_to_its_button() {
        use smooth_core::tasks::Task;
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                for apps_first in [false, true] {
                    let (mut ctx, mut st) = screen(w, h);
                    st.cfg.bar.edge = edge;
                    if apps_first {
                        st.cfg.bar.order = vec![Island::Apps, Island::Pill, Island::Status];
                    }
                    st.tasks = (0..6).map(|i| Task { id: format!("app{i}"), windows: vec![i + 1], pinned: true }).collect();
                    st.taskbar_pins = (0..60).map(|i| format!("app{i}")).collect();
                    let v = islands(&st, &sh, &mut ctx, None);
                    let apps = v.iter().find(|i| i.0 == Island::Apps).unwrap().1;
                    let (button, from) = (bar::start_place(&st, apps), start_anchor(&st, &v).unwrap());
                    let middle = edge.along(apps.cx(), apps.cy());
                    let here = format!("{edge:?} on {w}x{h}: {button:?} in {apps:?}");
                    assert!(button.x >= apps.x && button.right() <= apps.right() && button.y >= apps.y && button.bottom() <= apps.bottom(), "{here}");
                    let r = above(&st, ctx, from, crate::views::start::size(&st, ctx), 10.0);
                    assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} {here}");
                    // It covers nothing of the bar, and its button lies along it.
                    let (from, to) = if edge.upright() { (r.y, r.bottom()) } else { (r.x, r.right()) };
                    let at = edge.along(button.cx(), button.cy());
                    assert!(from <= at && at <= to, "{r:?} {here}");
                    if !edge.upright() && r.x > MARGIN + 1.0 && r.right() < w - MARGIN - 1.0 && apps.w < 560.0 {
                        assert!((r.cx() - middle).abs() < 1.0, "in the middle of the dock: {r:?} {here}");
                    }
                    let clear = match edge {
                        Edge::Bottom => r.bottom() < button.y,
                        Edge::Top => r.y > button.bottom(),
                        Edge::Left => r.x > button.right(),
                        Edge::Right => r.right() < button.x,
                    };
                    assert!(clear, "{r:?} {here}");
                }
            }
        }
        // Without the apps, as on another screen, it is over the pill.
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        (ctx.other, st.cfg.bar.others) = (true, Some(vec![Island::Status, Island::Pill]));
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!(start_anchor(&st, &v), v.iter().find(|i| i.0 == Island::Pill).map(|i| i.1));
    }
    #[test]
    fn the_settings_stay_on_the_screen() {
        let ctx = screen(1920.0, 1080.0).0;
        let s = (880.0, 620.0);
        assert_eq!(moved(ctx, s, (0.0, 0.0)), middle(ctx, s));
        assert_eq!(moved(ctx, s, (100.0, -50.0)), middle(ctx, s).offset(100.0, -50.0));
        for by in [(9e9, 9e9), (-9e9, -9e9)] {
            let r = moved(ctx, s, by);
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= 1920.0 && r.bottom() <= 1080.0, "{r:?}");
        }
        // Larger than the screen: at least its top left corner is there.
        assert_eq!(moved(screen(800.0, 600.0).0, s, (50.0, 50.0)).x, MARGIN);
    }
    #[test]
    fn it_also_stands_at_the_sides() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for edge in [Edge::Left, Edge::Right] {
                for grown in [None, Some((Island::Pill, (456.0, 600.0))), Some((Island::Status, (384.0, 500.0)))] {
                    let (mut ctx, mut st) = screen(w, h);
                    st.cfg.bar.edge = edge;
                    let v = islands(&st, &sh, &mut ctx, grown);
                    for must in [Island::Pill, Island::Status, Island::Apps] {
                        assert!(grown.is_some() || v.iter().any(|i| i.0 == must), "{must:?} on {w}x{h}");
                    }
                    assert!(v.windows(2).all(|p| p[0].1.bottom() < p[1].1.y), "one below the other");
                    for (i, r) in &v {
                        assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                        let wide = grown.filter(|g| g.0 == *i).map_or(bar::thick(&st), |g| g.1 .0);
                        assert!(r.w <= wide && if edge == Edge::Left { r.x < 12.0 } else { r.right() > w - 12.0 }, "{i:?} {r:?}");
                    }
                    let at_the_bar = rect(if edge == Edge::Left { 10.0 } else { w - 50.0 }, h - 60.0, 40.0, 40.0);
                    for r in [above(&st, ctx, at_the_bar, (400.0, 600.0), 10.0), at(&st, ctx, at_the_bar.cx(), h - 3.0, (200.0, 300.0))] {
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?}");
                        assert!(if edge == Edge::Left { r.x > at_the_bar.right() } else { r.right() < at_the_bar.x }, "{r:?} covers the bar");
                    }
                }
            }
        }
    }
    #[test]
    fn every_style_fits_at_every_thickness() {
        let sh = shared();
        for style in Style::ALL {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                for thick in [40.0, 46.0, 64.0] {
                    let (mut ctx, mut st) = screen(1366.0, 768.0);
                    (st.cfg.bar.style, st.cfg.bar.edge, st.cfg.bar.thick) = (*style, edge, thick);
                    let v = islands(&st, &sh, &mut ctx, None);
                    let here = format!("{style:?} {edge:?} {thick}");
                    let bar = strip(&st, ctx, edge);
                    for (i, r) in &v {
                        assert!(r.x >= bar.x && r.right() <= bar.right() && r.y >= bar.y && r.bottom() <= bar.bottom(), "{i:?} {r:?} leaves {bar:?}: {here}");
                        assert_eq!(bare(&st, *r, plates(&st, ctx, &v).into_iter()), *style != Style::Islands, "{i:?} {here}");
                    }
                    let under = plates(&st, ctx, &v);
                    assert_eq!(under.len(), matches!(style, Style::Strip | Style::Classic) as usize, "{here}");
                    if let Some(p) = under.first() {
                        for (i, r) in &v {
                            assert!(r.x >= p.x && r.right() <= p.right() && r.y >= p.y && r.bottom() <= p.bottom(), "{i:?} {r:?} leaves {p:?}: {here}");
                        }
                    }
                    if *style == Style::Classic {
                        let p = under[0];
                        let long = if edge.upright() { p.y <= 0.0 && p.bottom() >= ctx.h } else { p.x <= 0.0 && p.right() >= ctx.w };
                        assert!(long, "{p:?} is not as long as the screen: {here}");
                    }
                    // A panel that opens from it, and what floats next to the bar, stay on the screen.
                    let open = islands(&st, &sh, &mut ctx, Some((Island::Pill, (456.0, 600.0))));
                    let r = open.iter().find(|i| i.0 == Island::Pill).unwrap().1;
                    assert!(!bare(&st, r, plates(&st, ctx, &open).into_iter()) && r.x >= 0.0 && r.right() <= ctx.w && r.y >= 0.0 && r.bottom() <= ctx.h, "{r:?} {here}");
                    let tip = above(&st, ctx, v[0].1, (120.0, 30.0), 9.0);
                    let clear = match edge {
                        Edge::Bottom => tip.bottom() < v[0].1.y,
                        Edge::Top => tip.y > v[0].1.bottom(),
                        Edge::Left => tip.x > v[0].1.right(),
                        Edge::Right => tip.right() < v[0].1.x,
                    };
                    assert!(clear, "{tip:?} covers {:?}: {here}", v[0].1);
                }
            }
        }
    }
    #[test]
    fn joined_islands_share_one_piece_of_glass() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Status, Island::Pill, Island::Apps];
            let v = islands(&st, &sh, &mut ctx, None);
            assert!(plates(&st, ctx, &v).is_empty(), "nothing is joined until it is asked for");
            // The second pair is not next to each other.
            st.cfg.bar.joins = vec![(Island::Memory, Island::Disk), (Island::Status, Island::Apps)];
            let under = plates(&st, ctx, &v);
            let on = |under: &[Rect]| v.iter().filter(|i| bare(&st, i.1, under.iter().copied())).map(|i| i.0).collect::<Vec<_>>();
            assert_eq!((under.len(), on(&under)), (1, vec![Island::Disk, Island::Memory]), "{edge:?}");
            for (i, r) in &v[..2] {
                let p = under[0];
                assert!(r.x >= p.x && r.right() <= p.right() && r.y >= p.y && r.bottom() <= p.bottom(), "{i:?} {r:?} leaves {p:?}: {edge:?}");
            }
            st.cfg.bar.joins = vec![(Island::Memory, Island::Disk), (Island::Memory, Island::Status), (Island::Pill, Island::Apps)];
            assert_eq!(plates(&st, ctx, &v).len(), 2, "{edge:?}");
        }
    }
    #[test]
    fn a_notification_comes_up_by_the_clock() {
        use crate::state::{To, Toast};
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                for body in [String::new(), "word ".repeat(60)] {
                    let (mut ctx, mut st) = screen(w, h);
                    st.cfg.bar.edge = edge;
                    let one = |id| smooth_platform::notify::Note {
                        id,
                        app: "Chat".into(),
                        aumid: "chat".into(),
                        title: "Maya".into(),
                        body: body.clone(),
                        at: 0,
                        face: None,
                        offers: Default::default(),
                        told: None,
                    };
                    let rest = islands(&st, &sh, &mut ctx, None);
                    st.notes = vec![one(1), one(2)];
                    st.toast = Some(Toast { note: one(2), until: std::time::Instant::now() + std::time::Duration::from_secs(60), to: To::Sender });
                    assert_eq!(islands(&st, &sh, &mut ctx, None), rest, "the bar stays as it is");
                    let clock = rest.iter().find(|i| i.0 == Island::Status).unwrap().1;
                    let (r, n) = note(&st, &sh, ctx, clock, &[]).unwrap();
                    let n = n.unwrap();
                    let here = format!("{edge:?} on {w}x{h}: {r:?} {n:?}");
                    assert!(n.x > r.right() && n.y >= r.y && n.bottom() <= r.bottom(), "{here}");
                    for r in [r, n] {
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{here}");
                        assert!(rest.iter().all(|(_, i)| i.right() <= r.x || i.x >= r.right() || i.bottom() <= r.y || i.y >= r.bottom()), "{here} covers {rest:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn a_notification_comes_up_where_it_is_wanted() {
        use crate::state::{To, Toast};
        use smooth_core::config::Perch;
        let sh = shared();
        let apart = |a: &Rect, b: &Rect| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                for perch in &Perch::ALL[1..] {
                    let (mut ctx, mut st) = screen(w, h);
                    (st.cfg.bar.edge, st.cfg.alerts.perch) = (edge, *perch);
                    let one = |id| smooth_platform::notify::Note {
                        id,
                        app: "Chat".into(),
                        aumid: "chat".into(),
                        title: "Maya".into(),
                        body: "See you at seven".into(),
                        at: 0,
                        face: None,
                        offers: Default::default(),
                        told: None,
                    };
                    st.notes = vec![one(1), one(2)];
                    st.toast = Some(Toast { note: one(2), until: std::time::Instant::now() + std::time::Duration::from_secs(60), to: To::Sender });
                    let bar = islands(&st, &sh, &mut ctx, None);
                    let clock = bar.iter().find(|i| i.0 == Island::Status).unwrap().1;
                    let place = |taken: &[Rect]| {
                        let (r, n) = note(&st, &sh, ctx, clock, taken).unwrap();
                        let n = n.unwrap();
                        let here = format!("{perch:?}, {edge:?} on {w}x{h}: {r:?} {n:?}");
                        assert!(n.x > r.right() && n.y >= r.y && n.bottom() <= r.bottom(), "{here}");
                        for r in [r, n] {
                            assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{here}");
                            assert!(bar.iter().all(|b| apart(&b.1, &r)), "{here} covers {bar:?}");
                            assert!(taken.iter().all(|t| apart(t, &r)), "{here} covers {taken:?}");
                        }
                        rect(r.x, r.y, n.right() - r.x, r.h)
                    };
                    let r = place(&[]);
                    let (column, upper) = perch.cell().unwrap();
                    assert_eq!(r.cy() < h / 2.0, upper, "{perch:?}");
                    match column {
                        0 => assert!(r.x < 100.0),
                        1 => assert!((r.cx() - w / 2.0).abs() <= 1.0),
                        _ => assert!(r.right() > w - 100.0),
                    }
                    // A small thing in its place is passed, and a panel as high as the screen sends it elsewhere.
                    let past = place(&[rect(r.x + 5.0, r.y + 5.0, 80.0, 40.0)]);
                    assert!(past.x == r.x && past.y != r.y, "{perch:?} {r:?} {past:?}");
                    place(&[rect(r.x, MARGIN, w / 4.0, h - 2.0 * MARGIN)]);
                    // With no room at all it is where it would be anyway.
                    let (full, _) = note(&st, &sh, ctx, clock, &[rect(0.0, 0.0, w, h)]).unwrap();
                    assert_eq!((full.x, full.y), (r.x, r.y));
                }
            }
        }
    }
    #[test]
    fn the_dock_stays_in_the_middle() {
        use smooth_core::tasks::Task;
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let (w, h) = if edge.upright() { (1080.0, 1920.0) } else { (1920.0, 1080.0) };
            let (mut ctx, mut st) = screen(w, h);
            (st.cfg.bar.edge, st.cfg.bar.along) = (edge, Along::Dock);
            st.tasks = (0..5).map(|i| Task { id: format!("app{i}"), windows: vec![i + 1], pinned: false }).collect();
            let all = [Island::Status, Island::Pill, Island::Apps, Island::Memory, Island::Cpu, Island::Disk, Island::Volume];
            for n in 3..=all.len() {
                // Everything before the apps, and everything after them.
                let mut first = all[..n].to_vec();
                first.retain(|i| *i != Island::Apps);
                let mut last = first.clone();
                first.push(Island::Apps);
                last.insert(0, Island::Apps);
                for order in [first, last] {
                    st.cfg.bar.order = order;
                    let v = islands(&st, &sh, &mut ctx, None);
                    let here = format!("{edge:?} {:?}: {v:?}", st.cfg.bar.order);
                    let r = v.iter().find(|i| i.0 == Island::Apps).unwrap().1;
                    assert!((edge.along(r.cx(), r.cy()) - edge.along(w, h) / 2.0).abs() <= 1.0, "{here}");
                    assert_eq!(v.len(), n, "{here}");
                    assert!(v.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h), "{here}");
                }
            }
            for grown in [(Island::Pill, (456.0, 600.0)), (Island::Status, (384.0, 500.0))] {
                st.cfg.bar.order = vec![Island::Memory, Island::Status, Island::Pill, Island::Apps];
                let v = islands(&st, &sh, &mut ctx, Some(grown));
                assert!(v.len() == 4 && v.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h), "{v:?}");
            }
        }
    }
    #[test]
    fn islands_keep_a_place_of_their_own_on_the_bar() {
        use smooth_core::config::Spot;
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let (w, h) = if edge.upright() { (1080.0, 1920.0) } else { (1920.0, 1080.0) };
            let (mut ctx, mut st) = screen(w, h);
            st.cfg.bar.edge = edge;
            st.cfg.bar.order = vec![Island::Memory, Island::Status, Island::Pill, Island::Apps];
            let from = |r: Rect| edge.along(r.x, r.y);
            let to = |r: Rect| edge.along(r.right(), r.bottom());
            let len = edge.along(w, h);
            let row = islands(&st, &sh, &mut ctx, None);
            st.cfg.bar.spots = [(Island::Apps, Spot { at: 0.0, zoom: 1.0 }), (Island::Memory, Spot { at: 1.0, zoom: 1.5 })].into();
            assert_eq!(islands(&st, &sh, &mut ctx, None), row, "only when it is switched on");
            st.cfg.bar.apart = true;
            let v = islands(&st, &sh, &mut ctx, None);
            let here = format!("{edge:?}: {v:?}");
            let r = |v: &[(Island, Rect)], i| v.iter().find(|p| p.0 == i).unwrap().1;
            assert_eq!((v.len(), v[0].0, v[3].0), (4, Island::Apps, Island::Memory), "{here}");
            assert!((from(r(&v, Island::Apps)) - MARGIN).abs() <= 1.0 && (to(r(&v, Island::Memory)) - len + MARGIN).abs() <= 1.0, "{here}");
            assert!((r(&v, Island::Memory).w - r(&row, Island::Memory).w * 1.5).abs() < 0.1, "{here}");
            assert!(v.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h), "{here}");
            // Its share leads back to where it is.
            let m = r(&v, Island::Status);
            let at = share(ctx, edge, edge.along(m.cx(), m.cy()), to(m) - from(m));
            st.cfg.bar.spots.insert(Island::Status, Spot { at, zoom: 1.0 });
            assert!((from(r(&islands(&st, &sh, &mut ctx, None), Island::Status)) - from(m)).abs() <= 1.0, "{here}");
            // All in one place, with and without a panel: none of them covers another one.
            for i in [Island::Memory, Island::Status, Island::Pill, Island::Apps] {
                st.cfg.bar.spots.insert(i, Spot { at: 0.9, zoom: 1.0 });
            }
            for grown in [None, Some((Island::Status, (384.0, 500.0))), Some((Island::Pill, (456.0, 600.0)))] {
                let v = islands(&st, &sh, &mut ctx, grown);
                assert_eq!(v.len(), 4, "{edge:?} {grown:?}: {v:?}");
                assert!(v.windows(2).all(|p| to(p[0].1) + 1.0 <= from(p[1].1)) && from(v[0].1) >= 0.0 && to(v[3].1) <= len, "{edge:?} {grown:?}: {v:?}");
            }
        }
    }
    #[test]
    fn widgets_go_where_they_are_left() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            st.cfg.bar.order = vec![Island::Memory, Island::Status, Island::Pill, Island::Apps];
            let rest = islands(&st, &sh, &mut ctx, None);
            for (x, y, zoom) in [(0.5, 0.4, 1.0), (0.3, 0.6, 2.0), (0.0, 0.0, 3.0), (1.0, 1.0, 0.7)] {
                st.cfg.bar.afloat.insert(Island::Memory, Afloat { x, y, zoom, across: false });
                st.cfg.bar.free = false;
                assert_eq!(islands(&st, &sh, &mut ctx, None), rest, "only when it is switched on");
                st.cfg.bar.free = true;
                let v = islands(&st, &sh, &mut ctx, None);
                let (i, r) = *v.last().unwrap();
                let here = format!("{edge:?} {x} {y} {zoom}: {r:?}");
                assert_eq!((v.len(), i), (4, Island::Memory), "{here}");
                assert!((r.w - rest[0].1.w * zoom).abs() < 0.1 && (r.h - rest[0].1.h * zoom).abs() < 0.1, "{here}");
                let bar = strip(&st, ctx, edge);
                assert!(r.x >= 0.0 && r.right() <= ctx.w && r.y >= 0.0 && r.bottom() <= ctx.h, "{here}");
                assert!(r.right() <= bar.x || r.x >= bar.right() || r.bottom() <= bar.y || r.y >= bar.bottom(), "on the bar: {here}");
                if x > 0.0 && x < 1.0 {
                    assert!((r.cx() - x * ctx.w).abs() <= 1.0 && (r.cy() - y * ctx.h).abs() <= 1.0, "{here}");
                }
                // What it opens does not cover it.
                let p = above(&st, ctx, r, (320.0, 400.0), 10.0);
                assert!(p.x >= r.right() || p.right() <= r.x || p.y >= r.bottom() || p.bottom() <= r.y, "{p:?} covers {here}");
            }
        }
    }
    #[test]
    fn a_second_row_stands_across_from_the_bar() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            (st.cfg.bar.edge, st.cfg.bar.free) = (edge, true);
            st.cfg.bar.order = vec![Island::Memory, Island::Cpu, Island::Status, Island::Pill, Island::Apps];
            assert_eq!(rows(&st, false), (depth(&st, edge), None));
            // All of them would like to be in the same corner.
            for i in [Island::Memory, Island::Cpu, Island::Status] {
                st.cfg.bar.afloat.insert(i, Afloat { x: 1.0, y: 0.5, zoom: 1.0, across: true });
            }
            assert_eq!(rows(&st, false), (depth(&st, edge), Some(depth(&st, edge))));
            let top = edge == Edge::Bottom;
            let v = islands(&st, &sh, &mut ctx, None);
            let mut row: Vec<_> = v.iter().filter(|i| st.cfg.bar.across(i.0)).map(|i| i.1).collect();
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            assert_eq!((v.len(), row.len()), (5, 3), "{v:?}");
            assert!(row.windows(2).all(|p| p[0].right() < p[1].x && (p[0].cy() - p[1].cy()).abs() <= 1.0), "{row:?}");
            assert!(row[2].right() <= ctx.w - MARGIN + 1.0 && row[0].x >= MARGIN);
            let deep = depth(&st, edge);
            assert!(row.iter().all(|r| if top { r.y > 0.0 && r.bottom() < deep } else { r.y > ctx.h - deep && r.bottom() < ctx.h }), "{row:?}");
            // What it opens and what it turns into goes towards the middle, and stays on the screen.
            let p = above(&st, ctx, row[2], (320.0, 400.0), 10.0);
            assert!(if top { p.y >= row[2].bottom() } else { p.bottom() <= row[2].y }, "{p:?} {row:?}");
            let v = islands(&st, &sh, &mut ctx, Some((Island::Status, (384.0, 500.0))));
            let s = v.iter().find(|i| i.0 == Island::Status).unwrap().1;
            assert!((s.w, s.h) == (384.0, 500.0) && s.y >= 0.0 && s.bottom() <= ctx.h && s.right() <= ctx.w, "{s:?}");
            assert!(across(&st, ctx, if top { 5.0 } else { 1075.0 }) && !across(&st, ctx, 540.0) && !across(&st, ctx, if top { 1075.0 } else { 5.0 }));
            // At the side there is only one row.
            st.cfg.bar.edge = Edge::Left;
            assert!(rows(&st, false).1.is_none() && islands(&st, &sh, &mut ctx, None).len() == 5);
        }
    }
    #[test]
    fn each_row_keeps_as_much_room_as_its_largest_island() {
        let sh = shared();
        for edge in Edge::ALL.iter().copied() {
            for (w, h) in [(1366.0, 768.0), (1920.0, 1080.0), (3440.0, 1440.0), (1536.0, 864.0)] {
                let (mut ctx, mut st) = screen(w, h);
                (st.cfg.bar.edge, st.cfg.bar.free, st.cfg.bar.apart) = (edge, true, true);
                st.cfg.bar.order = vec![Island::Memory, Island::Cpu, Island::Status, Island::Pill, Island::Apps];
                let usual = depth(&st, edge);
                for zoom in [0.7, 1.0, 1.5, 2.0, 3.0] {
                    st.cfg.bar.afloat = [(Island::Memory, Afloat { x: 0.3, y: 0.5, zoom, across: true })].into();
                    st.cfg.bar.spots = [(Island::Cpu, smooth_core::config::Spot { at: 0.1, zoom: 1.0 })].into();
                    let (bar, second) = rows(&st, false);
                    assert_eq!((bar, second.is_some()), (usual, !edge.upright()));
                    let v = islands(&st, &sh, &mut ctx, None);
                    let r = v.iter().find(|i| i.0 == Island::Memory).unwrap().1;
                    let end = match edge {
                        Edge::Bottom => r.bottom(),
                        Edge::Top => h - r.y,
                        _ => continue,
                    };
                    let second = second.unwrap();
                    assert!(end < second && second >= usual && (zoom > 1.0 || second == usual), "{edge:?} {zoom}: {end} {second}");
                    // What was made larger needs no more than that.
                    assert!(second <= usual || second - end <= MARGIN, "{edge:?} {zoom}: {end} {second}");
                    assert!(seen(&st, false).1.unwrap() >= end - 0.5);
                }
                // One in the bar that was made larger only counts there.
                st.cfg.bar.afloat = [(Island::Memory, Afloat { x: 0.3, y: 0.5, zoom: 1.0, across: true })].into();
                st.cfg.bar.spots = [(Island::Cpu, smooth_core::config::Spot { at: 0.1, zoom: 1.6 })].into();
                let (bar, second) = rows(&st, false);
                assert!(bar > usual && second.is_none_or(|d| d == usual));
                let r = islands(&st, &sh, &mut ctx, None).iter().find(|i| i.0 == Island::Cpu).unwrap().1;
                let end = match edge {
                    Edge::Bottom => h - r.y,
                    Edge::Top => r.bottom(),
                    Edge::Left => r.right(),
                    Edge::Right => w - r.x,
                };
                assert!(end < bar && bar - end <= MARGIN, "{edge:?}: {end} {bar}");
            }
        }
    }
    #[test]
    fn every_screen_has_its_own_side() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let m = |id, key: &str| smooth_platform::util::Monitor { id, name: String::new(), key: key.into(), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: id == 1 };
        st.displays = vec![m(1, "one"), m(2, "two")];
        st.cfg.bar.own("two", true);
        st.cfg.bar.move_to("two", Edge::Left);
        st.cfg.bar.screens.get_mut("two").unwrap().thick = Some(60.0);
        st.each_bar();
        let mut pill = |id| {
            st.on(id);
            ctx.monitor = id;
            islands(&st, &sh, &mut ctx, None).iter().find(|i| i.0 == Island::Pill).unwrap().1
        };
        let (one, two, again) = (pill(1), pill(2), pill(1));
        assert!(one.bottom() > 1060.0 && one.h == 46.0 && one == again, "{one:?} {again:?}");
        assert!(two.right() < 100.0 && two.w == 70.0, "{two:?}");
        // The one that is unplugged keeps its place for later, and nobody else gets it.
        st.displays.pop();
        st.each_bar();
        assert!(st.bars.is_empty() && st.cfg.bar.edge_on("two") == Edge::Left);
    }
    #[test]
    fn too_many_in_the_second_row_do_not_leave_the_screen() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1366.0, 768.0);
        st.cfg.bar.free = true;
        st.cfg.bar.order = vec![Island::Status, Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Pill, Island::Apps];
        for i in [Island::Status, Island::Memory, Island::Cpu, Island::Disk, Island::Network] {
            st.cfg.bar.afloat.insert(i, Afloat { x: 0.9, y: 0.5, zoom: 3.0, across: true });
        }
        let row = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().filter(|i| st.cfg.bar.across(i.0)).collect::<Vec<_>>();
        let few = row(&st, &mut ctx);
        assert!(few.len() < 5 && few.iter().any(|i| i.0 == Island::Status), "{few:?}");
        assert!(few.iter().all(|(_, r)| few.len() == 1 || r.x >= MARGIN - 1.0 && r.right() <= ctx.w - MARGIN + 1.0), "{few:?}");
        // They come back as soon as there is room.
        let (mut wide, _) = screen(7680.0, 2160.0);
        assert_eq!(row(&st, &mut wide).len(), 5);
    }
    #[test]
    fn an_open_folder_has_its_apps_behind_it() {
        use smooth_core::tasks::Task;
        let (_, mut st) = screen(1920.0, 1080.0);
        st.tasks = ["a", "b", "c", "d"].iter().map(|i| Task { id: i.to_string(), windows: vec![], pinned: true }).collect();
        st.cfg.bar.folders = vec![smooth_core::config::Folder { id: "folder:1".into(), name: "F".into(), apps: vec!["c".into(), "b".into()] }];
        let ids = |st: &State| st.shown().iter().map(|e| e.id().to_string()).collect::<Vec<_>>().join(" ");
        st.unfolded = Some("folder:1".into());
        assert_eq!(ids(&st), "a folder:1 d", "only when it is switched on");
        st.cfg.bar.unfold = true;
        assert_eq!((ids(&st).as_str(), st.entries().len()), ("a folder:1 c b d", 3));
        st.unfolded = Some("folder:2".into());
        assert_eq!(ids(&st), "a folder:1 d");
    }
    #[test]
    fn only_the_bar_loses_its_blur() {
        let (_, mut st) = screen(1366.0, 768.0);
        let (island, panel) = (rect(0.0, 0.0, 200.0, bar::thick(&st)), rect(0.0, 0.0, 400.0, 500.0));
        for (glass, want) in [(Glass::Live, Finish::Full), (Glass::Solid, Finish::Full), (Glass::Flat, Finish::Flat), (Glass::Clear, Finish::Clear), (Glass::Liquid, Finish::Liquid)] {
            st.cfg.look.glass = glass;
            assert_eq!((finish_of(&st, island), finish_of(&st, panel)), (want, Finish::Full));
        }
    }
    #[test]
    fn the_line_rises_under_the_app_in_use() {
        use smooth_core::tasks::Task;
        let (mut ctx, mut st) = screen(1366.0, 768.0);
        st.tasks = (0..3).map(|i| Task { id: format!("app{i}"), windows: vec![i + 1], pinned: false }).collect();
        for edge in [Edge::Bottom, Edge::Left] {
            st.cfg.bar.edge = edge;
            let v = islands(&st, &shared(), &mut ctx, None);
            let apps = v.iter().find(|i| i.0 == Island::Apps).unwrap().1;
            let (from, to) = (edge.along(apps.x, apps.y), edge.along(apps.right(), apps.bottom()));
            let mut last = from;
            for w in 1..=3 {
                st.active = w;
                let x = from + bar::front(&st, ctx).unwrap();
                assert!(x > last && x < to, "{x} in {from}..{to}");
                last = x;
            }
            st.active = 99;
            assert_eq!(bar::front(&st, ctx), None);
            // It is among those that found no place.
            st.active = 3;
            ctx.apps = 2;
            assert_eq!(bar::front(&st, ctx), None);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        // Nothing to show, no island.
        assert!(!bar::present(&st, Island::Tray) && !bar::present(&st, Island::Battery) && !bar::present(&st, Island::Downloads));
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn a_call_is_there_only_while_it_lasts() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Left] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            // Nobody has it who did not put it there.
            assert!(!st.cfg.bar.has(Island::Call));
            st.cfg.bar.order = vec![Island::Pill, Island::Call, Island::Status];
            let there = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).iter().any(|i| i.0 == Island::Call && i.1.w > 0.0 && i.1.h > 0.0);
            assert!(!there(&st, &mut ctx));
            st.call = Some(smooth_platform::voice::Call { exe: r"C:\D\Discord.exe".into(), since: 0, mic_off: true, sound_off: false });
            assert!(there(&st, &mut ctx));
        }
    }
    #[test]
    fn other_screens_can_have_their_own_islands() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let kinds = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).iter().map(|i| i.0).collect::<Vec<_>>();
        st.cfg.bar.order = vec![Island::Status, Island::Pill, Island::Apps, Island::Volume];
        ctx.other = true;
        assert_eq!(kinds(&st, &mut ctx), st.cfg.bar.order, "the same until asked for");
        st.cfg.bar.others = Some(vec![Island::Pill, Island::Volume, Island::Volume]);
        st.cfg.repair();
        assert_eq!(kinds(&st, &mut ctx), [Island::Status, Island::Pill, Island::Volume]);
        st.cfg.bar.islands_mut(true).retain(|i| *i != Island::Volume);
        ctx.other = false;
        assert_eq!(kinds(&st, &mut ctx), [Island::Status, Island::Pill, Island::Apps, Island::Volume]);
    }
    #[test]
    fn the_pill_is_as_wide_as_it_was_pulled() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let song = smooth_platform::media::Track {
            app: String::new(),
            title: "A".into(),
            artist: "B".into(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            shuffle: None,
            repeat: None,
            sources: 1,
        };
        for track in [None, Some(song)] {
            st.track = track;
            let own = bar::size(&st, &sh, ctx, Island::Pill).0;
            for w in [300.0, 520.0] {
                st.cfg.bar.pill_width = w;
                let is = bar::size(&st, &sh, ctx, Island::Pill).0;
                assert!((is - w).abs() <= 3.0, "{is} instead of {w}");
            }
            st.cfg.bar.pill_width = 0.0;
            assert_eq!(bar::size(&st, &sh, ctx, Island::Pill).0, own);
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
