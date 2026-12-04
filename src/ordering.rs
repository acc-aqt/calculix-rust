//! Fill-reducing ordering for the sparse Cholesky factorization: nested dissection by
//! recursive coordinate bisection.
//!
//! Unknowns with identical sparsity (the displacement DOFs of one node) are merged into
//! supervariables first. The supervariable graph is then split recursively along its
//! longest coordinate extent: of 5 candidate cuts (at 40, 45, 50, 55 and 60 % of the
//! sorted vertices) the one with the smallest separator wins. The vertices of the upper
//! half that touch the lower half form the separator, which is eliminated after both
//! halves. On 3D solid meshes
//! this gives far less fill than minimum degree (AMD). The ordering only affects fill and
//! speed, never the solution, so an occasional hash collision in the supervariable
//! detection is harmless.

use std::collections::HashMap;

/// Subgraphs with at most this many supervariables are not split further.
const LEAF_SIZE: usize = 64;

/// Candidate cut positions, as fractions of the vertices sorted along the split axis.
const CUT_FRACTIONS: [f64; 5] = [0.4, 0.45, 0.5, 0.55, 0.6];

/// Elimination order (`order[k]` = unknown eliminated k-th) of the symmetric pattern given
/// by its upper triangle in compressed columns; `positions[i]` locates unknown `i`.
pub fn nested_dissection(
    col_ptr: &[usize],
    row_idx: &[usize],
    positions: &[[f64; 3]],
) -> Vec<usize> {
    let supervariables = Supervariables::new(col_ptr, row_idx);
    let graph = supervariables.graph(col_ptr, row_idx);
    let super_positions: Vec<[f64; 3]> = supervariables
        .members
        .iter()
        .map(|members| positions[members[0]])
        .collect();
    let mut dissection = Dissection {
        graph: &graph,
        positions: &super_positions,
        side: vec![Side::Outside; graph.len()],
        order: Vec::with_capacity(graph.len()),
    };
    dissection.dissect((0..graph.len()).collect());
    dissection
        .order
        .iter()
        .flat_map(|&s| supervariables.members[s].iter().copied())
        .collect()
}

struct Supervariables {
    /// Unknowns of each supervariable, ascending; the first is its representative.
    members: Vec<Vec<usize>>,
    of: Vec<usize>,
}

impl Supervariables {
    /// Groups unknowns by (degree, order-independent hash of their adjacency incl. self).
    fn new(col_ptr: &[usize], row_idx: &[usize]) -> Self {
        let n = col_ptr.len() - 1;
        let mut hash = vec![0u64; n];
        let mut degree = vec![0usize; n];
        for col in 0..n {
            for &row in &row_idx[col_ptr[col]..col_ptr[col + 1]] {
                hash[col] = hash[col].wrapping_add(mix(row as u64));
                degree[col] += 1;
                if row != col {
                    hash[row] = hash[row].wrapping_add(mix(col as u64));
                    degree[row] += 1;
                }
            }
        }
        let mut index = HashMap::new();
        let mut members: Vec<Vec<usize>> = Vec::new();
        let of = (0..n)
            .map(|i| {
                let s = *index.entry((hash[i], degree[i])).or_insert_with(|| {
                    members.push(Vec::new());
                    members.len() - 1
                });
                members[s].push(i);
                s
            })
            .collect();
        Self { members, of }
    }

    /// Adjacency lists of the supervariable graph (no self loops).
    fn graph(&self, col_ptr: &[usize], row_idx: &[usize]) -> Vec<Vec<u32>> {
        let mut graph = vec![Vec::new(); self.members.len()];
        for (t, members) in self.members.iter().enumerate() {
            let col = members[0];
            for &row in &row_idx[col_ptr[col]..col_ptr[col + 1]] {
                let s = self.of[row];
                if s != t && self.members[s][0] == row {
                    graph[s].push(t as u32);
                    graph[t].push(s as u32);
                }
            }
        }
        graph
    }
}

/// splitmix64 finalizer: spreads small integers over 64 bits for additive hashing.
fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Outside,
    Lower,
    Upper,
}

struct Dissection<'a> {
    graph: &'a [Vec<u32>],
    positions: &'a [[f64; 3]],
    /// Scratch marks; `Outside` for every vertex between calls.
    side: Vec<Side>,
    order: Vec<usize>,
}

impl Dissection<'_> {
    fn dissect(&mut self, mut vertices: Vec<usize>) {
        if vertices.len() <= LEAF_SIZE {
            self.order.extend(vertices);
            return;
        }
        let axis = self.longest_axis(&vertices);
        let positions = self.positions;
        let coordinate = |v: usize| positions[v][axis];
        vertices.sort_unstable_by(|&a, &b| coordinate(a).total_cmp(&coordinate(b)));
        let n = vertices.len();
        // Cut before the first vertex at a candidate coordinate; keep the smallest separator.
        let mut best: Option<(usize, usize)> = None;
        for fraction in CUT_FRACTIONS {
            let value = coordinate(vertices[(fraction * n as f64) as usize]);
            let cut = vertices.partition_point(|&v| coordinate(v) < value);
            if cut == 0 || best.is_some_and(|(c, _)| c == cut) {
                continue;
            }
            let size = self.separator(&vertices[..cut], &vertices[cut..]).len();
            if best.is_none_or(|(_, s)| size < s) {
                best = Some((cut, size));
            }
        }
        // All coordinates equal along the axis: split in the middle of the sorted order.
        let cut = best.map_or(n / 2, |(cut, _)| cut);
        let upper = vertices.split_off(cut);
        let lower = vertices;
        let separator = self.separator(&lower, &upper);
        for &v in &separator {
            self.side[v] = Side::Upper;
        }
        let upper = upper
            .into_iter()
            .filter(|&v| self.side[v] != Side::Upper)
            .collect();
        for &v in &separator {
            self.side[v] = Side::Outside;
        }
        self.dissect(lower);
        self.dissect(upper);
        self.order.extend(separator);
    }

    /// The vertices of `upper` adjacent to `lower`.
    fn separator(&mut self, lower: &[usize], upper: &[usize]) -> Vec<usize> {
        for &v in lower {
            self.side[v] = Side::Lower;
        }
        let separator = upper
            .iter()
            .copied()
            .filter(|&v| {
                self.graph[v]
                    .iter()
                    .any(|&w| self.side[w as usize] == Side::Lower)
            })
            .collect();
        for &v in lower {
            self.side[v] = Side::Outside;
        }
        separator
    }

    fn longest_axis(&self, vertices: &[usize]) -> usize {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for &v in vertices {
            for axis in 0..3 {
                low[axis] = low[axis].min(self.positions[v][axis]);
                high[axis] = high[axis].max(self.positions[v][axis]);
            }
        }
        (0..3)
            .max_by(|&a, &b| (high[a] - low[a]).total_cmp(&(high[b] - low[b])))
            .unwrap()
    }
}
