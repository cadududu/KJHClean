//! Start in blocks: where each of them goes. They keep their order and fill the first free place they fit in.
use crate::config::{Block, Tile};

/// Columns on a screen with room for them.
pub const COLS: usize = 4;
const ROWS: usize = 6;

impl Block {
    /// The least and the most columns and rows with which it still looks like something.
    pub fn limits(self) -> ((usize, usize), (usize, usize)) {
        match self {
            Block::Pinned => ((1, 1), (COLS, ROWS)),
            Block::Calendar => ((1, 2), (COLS, 3)),
            Block::Music => ((2, 1), (COLS, 1)),
            Block::Todo => ((1, 2), (COLS, ROWS)),
            Block::Recent => ((1, 1), (COLS, 3)),
            Block::Mixer => ((1, 2), (COLS, 4)),
            Block::Notes => ((2, 1), (COLS, ROWS)),
            Block::Places => ((1, 1), (COLS, 3)),
        }
    }
    pub fn usual(self) -> Tile {
        let (w, h) = match self {
            Block::Music | Block::Recent | Block::Places => (2, 1),
            _ => (2, 2),
        };
        Tile { block: self, w, h }
    }
}
impl Tile {
    /// The same in a size that suits it.
    pub fn fit(self) -> Tile {
        let ((w0, h0), (w1, h1)) = self.block.limits();
        Tile { block: self.block, w: self.w.clamp(w0, w1), h: self.h.clamp(h0, h1) }
    }
}
/// Blocks that go well together, ready to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Usual,
    Work,
    Music,
    Everything,
}
impl Model {
    pub const ALL: [Model; 4] = [Model::Usual, Model::Work, Model::Music, Model::Everything];
    pub fn tiles(self) -> Vec<Tile> {
        use Block::*;
        let all: &[(Block, usize, usize)] = match self {
            Model::Usual => &[(Pinned, 2, 2), (Calendar, 2, 2), (Music, 2, 1), (Todo, 2, 2), (Recent, 2, 1)],
            Model::Work => &[(Pinned, 2, 1), (Calendar, 2, 2), (Recent, 2, 1), (Todo, 2, 2), (Notes, 2, 1), (Places, 2, 1)],
            Model::Music => &[(Music, 2, 1), (Mixer, 2, 2), (Pinned, 2, 2), (Places, 2, 1)],
            Model::Everything => &[(Pinned, 2, 2), (Calendar, 2, 2), (Music, 2, 1), (Todo, 1, 2), (Mixer, 1, 2), (Recent, 2, 1), (Notes, 2, 1), (Places, 2, 1)],
        };
        all.iter().map(|&(block, w, h)| Tile { block, w, h }).collect()
    }
}
/// Every block once, in a size that suits it.
pub fn tidy(tiles: &mut Vec<Tile>) {
    let mut seen = vec![];
    tiles.retain(|t| {
        !seen.contains(&t.block) && {
            seen.push(t.block);
            true
        }
    });
    tiles.iter_mut().for_each(|t| *t = t.fit());
}
/// Show a block, last of all, or take it away.
pub fn switch(tiles: &mut Vec<Tile>, block: Block) {
    let n = tiles.len();
    tiles.retain(|t| t.block != block);
    if tiles.len() == n {
        tiles.push(block.usual());
    }
}
/// A block takes the place of another, and the others move up.
pub fn moved(tiles: &[Tile], block: Block, onto: Block) -> Vec<Tile> {
    let mut v = tiles.to_vec();
    let at = |b| tiles.iter().position(|t| t.block == b);
    if let (Some(from), Some(to)) = (at(block), at(onto)) {
        let t = v.remove(from);
        v.insert(to, t);
    }
    v
}
/// The same blocks, one of them as large as it was pulled.
pub fn sized(tiles: &[Tile], block: Block, w: usize, h: usize) -> Vec<Tile> {
    tiles.iter().map(|t| if t.block == block { Tile { block, w, h }.fit() } else { *t }).collect()
}
/// The column and row of the corner of each, for sizes in columns and rows, and how many rows there are.
pub fn pack(sizes: &[(usize, usize)], cols: usize) -> (Vec<(usize, usize)>, usize) {
    let mut taken: Vec<Vec<bool>> = vec![];
    let mut out = vec![];
    for &(w, h) in sizes {
        let (w, h) = (w.clamp(1, cols), h.max(1));
        let free = |x: usize, y: usize| (y..y + h).all(|r| taken.get(r).is_none_or(|row| row[x..x + w].iter().all(|t| !t)));
        // Below everything there is always room.
        let (x, y) = (0..=taken.len()).flat_map(|y| (0..=cols - w).map(move |x| (x, y))).find(|&(x, y)| free(x, y)).unwrap_or((0, taken.len()));
        taken.resize(taken.len().max(y + h), vec![false; cols]);
        taken[y..y + h].iter_mut().for_each(|row| row[x..x + w].fill(true));
        out.push((x, y));
    }
    (out, taken.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_fill_the_first_place_they_fit_in() {
        let all: Vec<_> = crate::config::HubCfg::default().tiles.iter().map(|t| (t.w, t.h)).collect();
        assert_eq!(pack(&all, 4), (vec![(0, 0), (2, 0), (0, 2), (2, 2), (0, 3)], 4));
        // Where there is less room they stand below each other, and none is wider than that.
        assert_eq!(pack(&[(2, 1), (4, 1), (1, 1), (1, 2)], 2), (vec![(0, 0), (0, 1), (0, 2), (1, 2)], 4));
        assert_eq!(pack(&[], 4), (vec![], 0));
    }
    #[test]
    fn a_block_is_there_once_and_in_a_good_size() {
        let t = |block, w, h| Tile { block, w, h };
        let mut v = vec![t(Block::Music, 1, 9), t(Block::Pinned, 0, 0), t(Block::Music, 3, 1)];
        tidy(&mut v);
        assert_eq!(v, [t(Block::Music, 2, 1), t(Block::Pinned, 1, 1)]);
        switch(&mut v, Block::Music);
        switch(&mut v, Block::Todo);
        assert_eq!(v, [t(Block::Pinned, 1, 1), t(Block::Todo, 2, 2)]);
        assert!(Block::ALL.iter().all(|b| b.usual().fit() == b.usual()));
    }
    #[test]
    fn blocks_move_and_change_size() {
        let all = Model::Usual.tiles();
        let order = |v: &[Tile]| v.iter().map(|t| t.block).collect::<Vec<_>>();
        use Block::*;
        assert_eq!(order(&moved(&all, Pinned, Music)), [Calendar, Music, Pinned, Todo, Recent]);
        assert_eq!(order(&moved(&all, Recent, Pinned)), [Recent, Pinned, Calendar, Music, Todo]);
        assert_eq!(moved(&all, Pinned, Pinned), all);
        assert_eq!(moved(&all, Mixer, Pinned), all);
        assert_eq!(sized(&all, Todo, 3, 3)[3], Tile { block: Todo, w: 3, h: 3 });
        // No smaller and no larger than suits it.
        assert_eq!(sized(&all, Music, 1, 5)[2], Tile { block: Music, w: 2, h: 1 });
    }
    #[test]
    fn models_leave_no_gaps() {
        assert_eq!(Model::Usual.tiles(), crate::config::HubCfg::default().tiles);
        for m in Model::ALL {
            let mut v = m.tiles();
            tidy(&mut v);
            assert_eq!(v, m.tiles(), "{m:?}");
            let sizes: Vec<_> = v.iter().map(|t| (t.w, t.h)).collect();
            assert_eq!(pack(&sizes, COLS).1 * COLS, sizes.iter().map(|s| s.0 * s.1).sum::<usize>(), "{m:?}");
        }
        assert_eq!(Model::Everything.tiles().len(), Block::ALL.len());
    }
}
