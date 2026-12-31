//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::config::Rank;
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands. `share` of the free room is left of it: 0.5 centres it as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32, share: f32, margin: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = (margin + (width - margin * 2.0 - total) * share).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// In which order they stand for the one of `kind` to be in the middle of the screen with all others beside it. Those at
/// the end of a side that has no room for them go to the end of the other one, if that has.
pub fn balance<K: Copy + PartialEq>(items: &mut [Item<K>], kind: K, width: f32, gap: f32, margin: f32) {
    let Some(mut at) = items.iter().position(|i| i.kind == kind) else { return };
    let side = (width - items[at].w) / 2.0 - margin;
    let long = |v: &[Item<K>]| v.iter().map(|i| i.w + gap).sum::<f32>();
    while at > 0 && long(&items[..at]) > side && long(&items[at + 1..]) + items[0].w + gap <= side {
        items.rotate_left(1);
        at -= 1;
    }
    while at + 1 < items.len() && long(&items[at + 1..]) > side && long(&items[..at]) + items[items.len() - 1].w + gap <= side {
        items.rotate_right(1);
        at += 1;
    }
}

/// One island of a row has grown, and the others make room for it. `items` are the islands as wide as they are now, `was`
/// is where the one that grows stood before. `hold` says which point of it stays there: 0 is the left edge, 1 the right
/// one. It moves over if that keeps everyone on the screen; if nothing does, the outermost are left out.
pub fn grow<K: Copy + PartialEq>(items: &[Item<K>], was: Placed<K>, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = items.iter().position(|i| i.kind == was.kind) else { return vec![] };
    let w = items[at].w;
    let long = |side: &[Item<K>]| side.iter().map(|i| i.w + gap).sum::<f32>();
    let (first, last) = (margin + long(&items[..at]), width - margin - w - long(&items[at + 1..]));
    let (first, last) = if first <= last { (first, last) } else { (margin, (width - margin - w).max(margin)) };
    let new = Placed { x: (was.x + (was.w - w) * hold).round().clamp(first, last), w, ..was };
    let mut out = vec![new];
    let mut x = new.x;
    for i in items[..at].iter().rev() {
        x -= gap + i.w;
        if x < margin {
            break;
        }
        out.insert(0, Placed { kind: i.kind, x, w: i.w });
    }
    let mut x = new.x + new.w + gap;
    for i in &items[at + 1..] {
        if x + i.w > width - margin {
            break;
        }
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Something on the bar that could make room.
#[derive(Clone, Copy, Debug)]
pub struct Give<K> {
    pub kind: K,
    pub rank: Rank,
    /// How far it is from the middle of things.
    pub far: usize,
    pub shrinks: bool,
}
/// Who makes room when the bar is too short, and whether by becoming smaller. What matters less goes first, and everything
/// but that is made smaller before anything goes. What is essential goes only if there is no other way.
pub fn give_way<K: Copy>(all: &[Give<K>], no_other_way: bool) -> Option<(K, bool)> {
    let of = |rank: Rank, shrink: bool| all.iter().filter(|g| g.rank == rank && (g.shrinks || !shrink)).max_by_key(|g| g.far).map(|g| (g.kind, shrink));
    let steps = [(Rank::Low, true), (Rank::Normal, true), (Rank::Low, false), (Rank::Essential, true), (Rank::Normal, false)];
    steps.into_iter().find_map(|(r, s)| of(r, s)).or_else(|| of(Rank::Essential, false).filter(|_| no_other_way))
}

/// Things that would each like to be at a place of their own. Those that would cover each other make room, and all of them
/// stay on the bar. The one called `first`, if any, moves as little as it can.
pub fn apart<K: Copy + PartialEq>(mut items: Vec<Placed<K>>, first: Option<K>, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    items.sort_by(|a, b| (a.x + a.w / 2.0).total_cmp(&(b.x + b.w / 2.0)));
    let long = |v: &[Placed<K>]| v.iter().map(|i| i.w + gap).sum::<f32>();
    // As far to the left and to the right as each of them can go without pushing another one off the bar.
    let ends: Vec<_> = (0..items.len()).map(|i| (margin + long(&items[..i]), width - margin - items[i].w - long(&items[i + 1..]))).collect();
    for (i, (least, most)) in items.iter_mut().zip(ends) {
        i.x = i.x.min(most).max(least);
    }
    let at = first.and_then(|k| items.iter().position(|i| i.kind == k)).unwrap_or(0);
    for n in (0..at).rev() {
        items[n].x = items[n].x.min(items[n + 1].x - gap - items[n].w);
    }
    for n in at + 1..items.len() {
        items[n].x = items[n].x.max(items[n - 1].x + items[n - 1].w + gap);
    }
    items.iter_mut().for_each(|i| i.x = i.x.round());
    items
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Things of these widths from left to right, in as many rows as they need.
pub fn flow(widths: &[f32], width: f32, h: f32, gap: f32) -> Vec<Rect> {
    let (mut x, mut y) = (0.0, 0.0);
    let mut out = Vec::with_capacity(widths.len());
    for w in widths {
        let w = w.min(width);
        if x > 0.0 && x + w > width {
            (x, y) = (0.0, y + h + gap);
        }
        out.push(rect(x, y, w, h));
        x += w + gap;
    }
    out
}

/// Where something dropped at a point goes among things that stand in rows: how many come before it,
/// and the line between its neighbours, `gap` wide.
pub fn among(all: &[Rect], x: f32, y: f32, gap: f32) -> (usize, Rect) {
    let off = |r: &Rect| (r.cy() - y).abs();
    let Some(row) = all.iter().min_by(|a, b| off(a).total_cmp(&off(b))).map(|r| r.y) else { return (0, Rect::default()) };
    let here = || all.iter().enumerate().filter(|r| r.1.y == row);
    match here().find(|r| r.1.cx() > x) {
        Some((i, r)) => (i, rect(r.x - gap, r.y, gap, r.h)),
        None => here().next_back().map_or((0, Rect::default()), |(i, r)| (i + 1, rect(r.right(), r.y, gap, r.h))),
    }
}

/// Put `who` before the thing that is at `to` now, or take it out.
pub fn arrange<K: PartialEq>(order: &mut Vec<K>, who: K, to: Option<usize>) {
    let from = order.iter().position(|k| *k == who);
    order.retain(|k| *k != who);
    if let Some(to) = to {
        let to = to - from.is_some_and(|f| f < to) as usize;
        order.insert(to.min(order.len()), who);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_matters_less_makes_room_first() {
        let g = |kind, rank, far, shrinks| Give { kind, rank, far, shrinks };
        let mut all = vec![g('a', Rank::Normal, 3, true), g('b', Rank::Normal, 1, true), g('l', Rank::Low, 2, true), g('e', Rank::Essential, 5, true)];
        let mut order = String::new();
        while let Some((k, shrink)) = give_way(&all, true) {
            order.push(if shrink { k } else { k.to_ascii_uppercase() });
            if shrink {
                all.iter_mut().filter(|g| g.kind == k).for_each(|g| g.shrinks = false);
            } else {
                all.retain(|g| g.kind != k);
            }
        }
        assert_eq!(order, "labLeABE");
        assert_eq!(give_way(&[g('e', Rank::Essential, 5, false)], false), None);
    }
    #[test]
    fn things_apart_make_room_for_each_other() {
        let at = |x: f32, kind| Placed { kind, x, w: 100.0 };
        let x = |v: Vec<Placed<char>>| v.iter().map(|i| (i.kind, i.x)).collect::<Vec<_>>();
        // Where nothing is in the way they stay where they are.
        assert_eq!(x(apart(vec![at(600.0, 'b'), at(200.0, 'a')], None, 1000.0, 10.0, 10.0)), [('a', 200.0), ('b', 600.0)]);
        assert_eq!(x(apart(vec![at(200.0, 'a'), at(250.0, 'b'), at(700.0, 'c')], None, 1000.0, 10.0, 10.0)), [('a', 200.0), ('b', 310.0), ('c', 700.0)]);
        assert_eq!(x(apart(vec![at(200.0, 'a'), at(250.0, 'b')], Some('b'), 1000.0, 10.0, 10.0)), [('a', 140.0), ('b', 250.0)]);
        // At the end of the bar there is room for the others as well.
        assert_eq!(x(apart(vec![at(890.0, 'a'), at(895.0, 'b')], None, 1000.0, 10.0, 10.0)), [('a', 780.0), ('b', 890.0)]);
        assert!(apart(Vec::<Placed<char>>::new(), None, 1000.0, 10.0, 10.0).is_empty());
    }
    #[test]
    fn one_stays_in_the_middle_whatever_is_beside_it() {
        let go = |w: &[f32], mid: usize| {
            let mut v: Vec<_> = w.iter().enumerate().map(|(kind, w)| Item { kind, w: *w }).collect();
            balance(&mut v, mid, 1000.0, 10.0, 8.0);
            v.iter().map(|i| i.kind).collect::<Vec<_>>()
        };
        // Everything fits where it is: 392 on each side.
        assert_eq!(go(&[100.0, 100.0, 200.0, 50.0], 2), [0, 1, 2, 3]);
        assert_eq!(go(&[150.0, 150.0, 150.0, 200.0], 3), [1, 2, 3, 0]);
        assert_eq!(go(&[200.0, 150.0, 150.0, 150.0], 0), [3, 0, 1, 2]);
        // No room there either: they stay, and the middle one gives way.
        assert_eq!(go(&[300.0, 300.0, 200.0, 300.0], 2), [0, 1, 2, 3]);
        assert_eq!(go(&[], 0), [0; 0]);
    }
    #[test]
    fn things_in_rows() {
        let all = flow(&[100.0, 100.0, 100.0, 400.0], 250.0, 30.0, 10.0);
        assert_eq!(all, [rect(0.0, 0.0, 100.0, 30.0), rect(110.0, 0.0, 100.0, 30.0), rect(0.0, 40.0, 100.0, 30.0), rect(0.0, 80.0, 250.0, 30.0)]);
        let to = |x, y| among(&all, x, y, 10.0);
        assert_eq!(to(-50.0, -50.0).0, 0);
        assert_eq!(to(60.0, 10.0), (1, rect(100.0, 0.0, 10.0, 30.0)));
        // Past the end of a row it still belongs to that row.
        assert_eq!(to(240.0, 10.0), (2, rect(210.0, 0.0, 10.0, 30.0)));
        assert_eq!(to(10.0, 52.0).0, 2);
        assert_eq!(to(900.0, 900.0).0, 4);
        assert_eq!(among(&[], 5.0, 5.0, 10.0).0, 0);
    }
    #[test]
    fn things_change_places() {
        let go = |who, to| {
            let mut v = vec!['a', 'b', 'c'];
            arrange(&mut v, who, to);
            v.into_iter().collect::<String>()
        };
        // Before or after itself nothing changes.
        for (who, to, then) in [('a', 0, "abc"), ('a', 1, "abc"), ('a', 2, "bac"), ('a', 3, "bca"), ('c', 0, "cab"), ('c', 99, "abc"), ('x', 1, "axbc"), ('x', 99, "abcx")] {
            assert_eq!(go(who, Some(to)), then, "{who} {to}");
        }
        assert_eq!((go('b', None), go('x', None)), ("ac".into(), "abc".into()));
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0, 0.5, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
            assert_eq!(row(&items, 1920.0, 8.0, 0.0, 8.0)[0].x, 8.0);
            let right = row(&items, 1920.0, 8.0, 1.0, 8.0);
            assert_eq!(right.last().unwrap().x + right.last().unwrap().w, 1912.0);
        }
    }
    /// The row before and after `who` has grown to `w`.
    fn grown(items: &[Item<char>], who: char, w: f32, hold: f32, width: f32) -> (Vec<Placed<char>>, Vec<Placed<char>>) {
        let r = row(items, width, 8.0, 0.5, 8.0);
        let now: Vec<_> = items.iter().map(|i| if i.kind == who { it(who, w) } else { *i }).collect();
        let p = grow(&now, *r.iter().find(|p| p.kind == who).unwrap(), hold, width, 8.0, 8.0);
        (r, p)
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let all = [it('s', 200.0), it('p', 200.0), it('a', 300.0)];
        let (r, p) = grown(&all, 'p', 400.0, 0.5, 1200.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let (r, p) = grown(&all, 's', 300.0, 1.0, 1200.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_moves_over_before_anyone_has_to_leave() {
        // To the left there is not enough room for it, but to the right there is.
        let (r, p) = grown(&[it('w', 200.0), it('s', 200.0), it('p', 200.0)], 's', 500.0, 1.0, 1000.0);
        assert!(r[1].x + r[1].w - 500.0 < 216.0);
        assert!(even(&p) && p.len() == 3 && p[0].x == 8.0 && p[2].x + p[2].w <= 992.0, "{p:?}");
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let (_, p) = grown(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 's', 400.0, 1.0, 1000.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
}
