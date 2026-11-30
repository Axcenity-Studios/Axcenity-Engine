//! A tree of boxes over the parts' bounding balls, so a query finds the
//! parts near its reach without testing every part (performance PI-17).
//!
//! Built once for a Workspace's tree, by splitting the balls' centers in
//! half along the longest side until each leaf holds one ball. A ball that
//! moves or grows changes its leaf's box and the boxes above it (a refit);
//! the split isn't made again, so a tree whose parts moved far apart is
//! slower to search but never wrong. A change to the Workspace's tree
//! builds it again.

use rapier3d::glamx::Vec3;

/// No node: the root of an empty tree, or the parent of the root.
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Node {
    min: Vec3,
    max: Vec3,
    parent: u32,
    /// A leaf's slot when `right` is `NONE`; else the left child.
    left: u32,
    right: u32,
}

#[derive(Default)]
pub(crate) struct BallTree {
    nodes: Vec<Node>,
    /// Each slot's leaf, or `NONE` for a slot with no ball.
    leaf_of: Vec<u32>,
    root: u32,
}

impl BallTree {
    /// A tree over `balls`, one per slot (`None` for a slot that isn't in
    /// it).
    pub(crate) fn build(balls: &[Option<(Vec3, f32)>]) -> Self {
        let mut items: Vec<(u32, Vec3, f32)> = balls
            .iter()
            .enumerate()
            .filter_map(|(slot, ball)| {
                let (center, radius) = (*ball)?;
                Some((slot as u32, center, radius))
            })
            .collect();
        let mut tree = Self {
            nodes: Vec::with_capacity(items.len() * 2),
            leaf_of: vec![NONE; balls.len()],
            root: NONE,
        };
        if !items.is_empty() {
            tree.root = tree.split(&mut items, NONE);
        }
        tree
    }

    fn split(&mut self, items: &mut [(u32, Vec3, f32)], parent: u32) -> u32 {
        let at = self.nodes.len() as u32;
        if let [(slot, center, radius)] = *items {
            let r = Vec3::splat(radius);
            self.nodes.push(Node {
                min: center - r,
                max: center + r,
                parent,
                left: slot,
                right: NONE,
            });
            self.leaf_of[slot as usize] = at;
            return at;
        }
        self.nodes.push(Node {
            min: Vec3::ZERO,
            max: Vec3::ZERO,
            parent,
            left: NONE,
            right: NONE,
        });
        let (low, high) = items.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(low, high), (_, center, _)| (low.min(*center), high.max(*center)),
        );
        let extent = high - low;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };
        let half = items.len() / 2;
        // Ties broken by slot, so the same balls always make the same tree.
        items.select_nth_unstable_by(half, |a, b| {
            a.1[axis].total_cmp(&b.1[axis]).then(a.0.cmp(&b.0))
        });
        let (first, second) = items.split_at_mut(half);
        let left = self.split(first, at);
        let right = self.split(second, at);
        let (l, r) = (self.nodes[left as usize], self.nodes[right as usize]);
        let node = &mut self.nodes[at as usize];
        node.left = left;
        node.right = right;
        node.min = l.min.min(r.min);
        node.max = l.max.max(r.max);
        at
    }

    /// Whether `slot` has a leaf: only slots that had a ball when the tree
    /// was built do.
    pub(crate) fn has(&self, slot: usize) -> bool {
        self.leaf_of.get(slot).is_some_and(|&leaf| leaf != NONE)
    }

    /// Moves `slot`'s ball, which must have a leaf ([`Self::has`]), and
    /// refits the boxes above it.
    pub(crate) fn update(&mut self, slot: usize, center: Vec3, radius: f32) {
        let leaf = self.leaf_of[slot];
        let r = Vec3::splat(radius);
        let node = &mut self.nodes[leaf as usize];
        node.min = center - r;
        node.max = center + r;
        let mut at = node.parent;
        while at != NONE {
            let node = self.nodes[at as usize];
            let (l, r) = (
                self.nodes[node.left as usize],
                self.nodes[node.right as usize],
            );
            let (min, max) = (l.min.min(r.min), l.max.max(r.max));
            if min == node.min && max == node.max {
                break;
            }
            let node = &mut self.nodes[at as usize];
            node.min = min;
            node.max = max;
            at = node.parent;
        }
    }

    /// Puts every ball where `balls` says and refits every box, without
    /// splitting again: cheaper than building, for a tree that fell behind
    /// while many parts moved. False, changing nothing, when a slot gained
    /// or lost its ball, which only a new tree can take.
    pub(crate) fn refit_all(&mut self, balls: &[Option<(Vec3, f32)>]) -> bool {
        if balls.len() != self.leaf_of.len()
            || balls
                .iter()
                .enumerate()
                .any(|(slot, ball)| ball.is_some() != self.has(slot))
        {
            return false;
        }
        for (slot, ball) in balls.iter().enumerate() {
            if let Some((center, radius)) = *ball {
                let r = Vec3::splat(radius);
                let node = &mut self.nodes[self.leaf_of[slot] as usize];
                node.min = center - r;
                node.max = center + r;
            }
        }
        // A node's children come after it, so going backwards meets them
        // first.
        for at in (0..self.nodes.len()).rev() {
            let node = self.nodes[at];
            if node.right == NONE {
                continue;
            }
            let (l, r) = (
                self.nodes[node.left as usize],
                self.nodes[node.right as usize],
            );
            let node = &mut self.nodes[at];
            node.min = l.min.min(r.min);
            node.max = l.max.max(r.max);
        }
        true
    }

    /// Adds to `found` the slots whose box the capsule from `from` to `to`,
    /// `radius` wide, can touch. It can add a slot whose ball it misses (a
    /// box is wider than its ball); never leaves out one it touches.
    pub(crate) fn near(&self, from: Vec3, to: Vec3, radius: f32, found: &mut Vec<usize>) {
        if self.root == NONE {
            return;
        }
        let along = to - from;
        // 1 / along, with a direction that doesn't move along an axis
        // handled by `slab` on its own.
        let inverse = Vec3::new(
            safe_inverse(along.x),
            safe_inverse(along.y),
            safe_inverse(along.z),
        );
        let mut stack = vec![self.root];
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at as usize];
            let r = Vec3::splat(radius);
            if !segment_meets_box(from, along, inverse, node.min - r, node.max + r) {
                continue;
            }
            if node.right == NONE {
                found.push(node.left as usize);
            } else {
                stack.push(node.right);
                stack.push(node.left);
            }
        }
    }
}

fn safe_inverse(value: f32) -> f32 {
    if value == 0.0 {
        f32::INFINITY
    } else {
        1.0 / value
    }
}

/// Whether the segment `from` to `from + along` meets the box `min` to
/// `max` (the slab test).
fn segment_meets_box(from: Vec3, along: Vec3, inverse: Vec3, min: Vec3, max: Vec3) -> bool {
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for axis in 0..3 {
        if along[axis] == 0.0 {
            if from[axis] < min[axis] || from[axis] > max[axis] {
                return false;
            }
            continue;
        }
        let a = (min[axis] - from[axis]) * inverse[axis];
        let b = (max[axis] - from[axis]) * inverse[axis];
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
        if enter > leave {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same answer as testing every ball's box.
    fn by_hand(balls: &[Option<(Vec3, f32)>], from: Vec3, to: Vec3, radius: f32) -> Vec<usize> {
        let along = to - from;
        let inverse = Vec3::new(
            safe_inverse(along.x),
            safe_inverse(along.y),
            safe_inverse(along.z),
        );
        balls
            .iter()
            .enumerate()
            .filter_map(|(slot, ball)| {
                let (center, r) = (*ball)?;
                let (ball, reach) = (Vec3::splat(r), Vec3::splat(radius));
                let (min, max) = (center - ball - reach, center + ball + reach);
                segment_meets_box(from, along, inverse, min, max).then_some(slot)
            })
            .collect()
    }

    struct Dice(u64);

    impl Dice {
        fn number(&mut self, low: f32, high: f32) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            low + (high - low) * ((self.0 >> 40) as f32 / (1u64 << 24) as f32)
        }

        fn point(&mut self, size: f32) -> Vec3 {
            Vec3::new(
                self.number(-size, size),
                self.number(-size, size),
                self.number(-size, size),
            )
        }
    }

    #[test]
    fn finds_what_testing_every_box_finds_before_and_after_moves() {
        let mut dice = Dice(7);
        let mut balls: Vec<Option<(Vec3, f32)>> = (0..500)
            .map(|i| (i % 7 != 0).then(|| (dice.point(100.0), dice.number(0.5, 6.0))))
            .collect();
        let mut tree = BallTree::build(&balls);
        for round in 0..200 {
            if round % 2 == 1 {
                // Move a few balls, some far.
                for _ in 0..5 {
                    let slot = (dice.number(0.0, 499.0)) as usize;
                    if tree.has(slot) {
                        let ball = (dice.point(150.0), dice.number(0.5, 9.0));
                        balls[slot] = Some(ball);
                        tree.update(slot, ball.0, ball.1);
                    }
                }
            }
            let from = dice.point(120.0);
            // Rays, short and long, along an axis or not; and swept balls.
            let to = match round % 4 {
                0 => from + Vec3::new(0.0, -dice.number(1.0, 300.0), 0.0),
                1 => from + dice.point(300.0),
                2 => from,
                _ => from + dice.point(5.0),
            };
            let radius = if round % 3 == 0 {
                0.0
            } else {
                dice.number(0.0, 8.0)
            };
            let mut found = Vec::new();
            tree.near(from, to, radius, &mut found);
            found.sort_unstable();
            assert_eq!(found, by_hand(&balls, from, to, radius), "round {round}");
        }
    }

    #[test]
    fn a_tree_refit_after_many_moves_finds_what_testing_every_box_finds() {
        let mut dice = Dice(11);
        let mut balls: Vec<Option<(Vec3, f32)>> = (0..300)
            .map(|i| (i % 5 != 0).then(|| (dice.point(50.0), dice.number(0.5, 4.0))))
            .collect();
        let mut tree = BallTree::build(&balls);
        for ball in balls.iter_mut().flatten() {
            *ball = (dice.point(200.0), dice.number(0.5, 8.0));
        }
        assert!(tree.refit_all(&balls));
        for _ in 0..100 {
            let (from, to) = (dice.point(220.0), dice.point(220.0));
            let mut found = Vec::new();
            tree.near(from, to, 1.0, &mut found);
            found.sort_unstable();
            assert_eq!(found, by_hand(&balls, from, to, 1.0));
        }
        balls[0] = Some((Vec3::ZERO, 1.0));
        assert!(!tree.refit_all(&balls), "slot 0 had no ball");
    }

    #[test]
    fn an_empty_tree_finds_nothing() {
        let tree = BallTree::build(&[None, None]);
        let mut found = Vec::new();
        tree.near(Vec3::ZERO, Vec3::ONE, 1.0, &mut found);
        assert!(found.is_empty());
        assert!(!tree.has(0));
    }
}
