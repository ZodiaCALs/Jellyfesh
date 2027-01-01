//! Drag-and-drop reordering for the queue and playlists.
//!
//! `Command::MoveInQueue { to }` (and `MovePlaylistEntry`) take the index the
//! entry should have once it has moved. A drop lands before or after a row;
//! these helpers turn that into the `to` index.

use crate::logic::motion::Side;

/// Where a dragged row was dropped relative to the row under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drop {
    Before,
    After,
}

impl Drop {
    /// Before when the pointer is in the upper half of a row of `height`.
    pub fn at(y: f64, height: f64) -> Drop {
        if y < height / 2.0 {
            Drop::Before
        } else {
            Drop::After
        }
    }
}

/// The index for the move command when the row at `from` is dropped
/// `side` of the row at `target`, in a list of `len` rows. `None` when the
/// drop leaves the order unchanged.
pub fn move_target(from: usize, target: usize, side: Drop, len: usize) -> Option<usize> {
    if len == 0 || from >= len || target >= len {
        return None;
    }
    let to = match side {
        Drop::Before if from < target => target - 1,
        Drop::Before => target,
        Drop::After if from <= target => target,
        Drop::After => target + 1,
    };
    let to = to.min(len - 1);
    (to != from).then_some(to)
}

/// The playback index of row `row` in an "up next" list that starts right
/// after the current entry.
pub fn up_next_index(position: Option<usize>, row: usize) -> usize {
    position.map_or(0, |p| p + 1) + row
}

/// The songs that played one after another, which tell on which side of the one
/// before a song is (docs/ui.md, "Movement", "The next song").
#[derive(Debug, Clone, Default)]
pub struct Played(Vec<u64>);

impl Played {
    /// How many songs back Previous is still known to go.
    const KEPT: usize = 200;

    /// The song `uid` begins, with `next` after it in the queue. It is before the
    /// one that played if that one follows it now, or if it played right before it.
    pub fn begins(&mut self, uid: u64, next: Option<u64>) -> Side {
        let last = self.0.last().copied();
        if last == Some(uid) {
            return Side::After;
        }
        let before = self.0.len().checked_sub(2).map(|i| self.0[i]);
        if before == Some(uid) {
            self.0.pop();
            return Side::Before;
        }
        if last.is_some() && last == next {
            self.0.pop();
            self.0.push(uid);
            return Side::Before;
        }
        self.0.push(uid);
        if self.0.len() > Self::KEPT {
            self.0.remove(0);
        }
        Side::After
    }
}

/// What the queue's list showed: how many entries, and the first ones' uids.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpNext {
    pub len: usize,
    pub first: Vec<u64>,
}

impl UpNext {
    /// How many entries went from the top of this list to make `now`, when that
    /// is how it came about as far as the first entries tell: the next song
    /// began, or a later one was chosen (0: the same ones). `None` for another
    /// list, whose rows are made anew. The entries further down may have
    /// changed all the same, so they are read again.
    pub fn gone(&self, now: &UpNext) -> Option<usize> {
        let gone = self.len.checked_sub(now.len)?;
        let rest = self.first.get(gone..)?;
        let known = rest.len().min(now.first.len());
        // Nothing in common says nothing, but for two lists without entries.
        let same = rest[..known] == now.first[..known] && (known > 0 || self.len == 0);
        same.then_some(gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_on_the_side_it_is_in_the_queue() {
        let mut played = Played::default();
        assert_eq!(played.begins(1, Some(2)), Side::After);
        assert_eq!(played.begins(2, Some(3)), Side::After);
        assert_eq!(played.begins(3, Some(4)), Side::After);
        // Previous, and on again.
        assert_eq!(played.begins(2, Some(3)), Side::Before);
        assert_eq!(played.begins(1, Some(2)), Side::Before);
        assert_eq!(played.begins(2, Some(3)), Side::After);
        // Further back than the app has been running: the one that played is next.
        let mut played = Played::default();
        played.begins(9, Some(10));
        assert_eq!(played.begins(8, Some(9)), Side::Before);
        // Another queue.
        assert_eq!(played.begins(40, Some(41)), Side::After);
        assert_eq!(played.begins(40, Some(41)), Side::After);
    }

    #[test]
    fn a_song_that_begins_leaves_the_top_of_up_next() {
        let list = |len: usize, first: &[u64]| UpNext {
            len,
            first: first.to_vec(),
        };
        let before = list(9, &[1, 2, 3, 4]);
        assert_eq!(before.gone(&list(9, &[1, 2, 3, 4])), Some(0));
        assert_eq!(before.gone(&list(8, &[2, 3, 4, 5])), Some(1));
        assert_eq!(before.gone(&list(6, &[4, 5, 6, 7])), Some(3));
        // Too far to tell, another order, more entries than there were.
        assert_eq!(before.gone(&list(5, &[5, 6, 7, 8])), None);
        assert_eq!(before.gone(&list(9, &[2, 1, 3, 4])), None);
        assert_eq!(
            before.gone(&list(8, &[1, 3, 4, 5])),
            None,
            "the second was removed"
        );
        assert_eq!(before.gone(&list(10, &[0, 1, 2, 3])), None);
        // The last entries play out.
        assert_eq!(list(2, &[8, 9]).gone(&list(1, &[9])), Some(1));
        assert_eq!(list(1, &[9]).gone(&list(0, &[])), None);
        assert_eq!(UpNext::default().gone(&UpNext::default()), Some(0));
    }

    #[test]
    fn drops_above_and_below() {
        // Rows a b c d e; drag b (1).
        assert_eq!(move_target(1, 3, Drop::Before, 5), Some(2)); // a c b d e
        assert_eq!(move_target(1, 3, Drop::After, 5), Some(3)); // a c d b e
        assert_eq!(move_target(1, 0, Drop::Before, 5), Some(0)); // b a c d e
        assert_eq!(move_target(1, 4, Drop::After, 5), Some(4)); // a c d e b
        // Drag d (3) up.
        assert_eq!(move_target(3, 1, Drop::Before, 5), Some(1));
        assert_eq!(move_target(3, 1, Drop::After, 5), Some(2));
    }

    #[test]
    fn no_op_drops() {
        assert_eq!(move_target(2, 2, Drop::Before, 5), None);
        assert_eq!(move_target(2, 2, Drop::After, 5), None);
        assert_eq!(move_target(2, 3, Drop::Before, 5), None);
        assert_eq!(move_target(2, 1, Drop::After, 5), None);
        assert_eq!(move_target(0, 0, Drop::After, 0), None);
        assert_eq!(move_target(7, 1, Drop::After, 5), None);
    }

    #[test]
    fn halves_and_offsets() {
        assert_eq!(Drop::at(10.0, 52.0), Drop::Before);
        assert_eq!(Drop::at(30.0, 52.0), Drop::After);
        assert_eq!(up_next_index(Some(4), 0), 5);
        assert_eq!(up_next_index(None, 2), 2);
    }
}
