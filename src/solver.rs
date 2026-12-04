//! Linear solver interface and the faer sparse Cholesky implementation.

use faer::dyn_stack::{MemBuffer, MemStack, StackReq};
use faer::linalg::cholesky::llt::factor::LltRegularization;
use faer::sparse::linalg::cholesky::{LltRef, SymmetricOrdering, factorize_symbolic_cholesky};
use faer::perm::PermRef;
use faer::sparse::{SparseColMat, SymbolicSparseColMat, SymbolicSparseColMatRef};
use faer::{Conj, MatMut, Par, Side};

use crate::ordering;
use crate::timing::{PhaseTimes, timed};

/// Symmetric matrix stored as its upper triangle (row <= col) in compressed sparse columns
/// with sorted row indices, plus the spatial position of each unknown (for the ordering).
pub struct SymmetricMatrix {
    pub size: usize,
    col_ptr: Vec<usize>,
    row_idx: Vec<usize>,
    values: Vec<f64>,
    positions: Vec<[f64; 3]>,
}

impl SymmetricMatrix {
    /// Zero matrix whose pattern couples every pair of unknowns that share a group (the
    /// unknowns of one element). `groups` must be sorted and free of duplicates.
    pub fn from_groups(groups: &[Vec<usize>], positions: Vec<[f64; 3]>) -> Self {
        let size = positions.len();
        let mut group_ptr = vec![0; size + 1];
        for group in groups {
            for &unknown in group {
                group_ptr[unknown + 1] += 1;
            }
        }
        for i in 0..size {
            group_ptr[i + 1] += group_ptr[i];
        }
        let mut next = group_ptr.clone();
        let mut groups_of = vec![0; group_ptr[size]];
        for (g, group) in groups.iter().enumerate() {
            for &unknown in group {
                groups_of[next[unknown]] = g;
                next[unknown] += 1;
            }
        }

        let mut col_ptr = Vec::with_capacity(size + 1);
        let mut row_idx = Vec::new();
        let mut marker = vec![usize::MAX; size];
        col_ptr.push(0);
        for col in 0..size {
            let start = row_idx.len();
            for &g in &groups_of[group_ptr[col]..group_ptr[col + 1]] {
                for &row in groups[g].iter().take_while(|&&row| row <= col) {
                    if marker[row] != col {
                        marker[row] = col;
                        row_idx.push(row);
                    }
                }
            }
            row_idx[start..].sort_unstable();
            col_ptr.push(row_idx.len());
        }
        let values = vec![0.0; row_idx.len()];
        Self {
            size,
            col_ptr,
            row_idx,
            values,
            positions,
        }
    }

    /// Adds the upper triangle of the dense symmetric block `block` (row-major,
    /// `unknowns.len()` square) at the sorted `unknowns`, which must form one group.
    pub fn add_block(&mut self, unknowns: &[usize], block: &[f64]) {
        let m = unknowns.len();
        for (q, &col) in unknowns.iter().enumerate() {
            let rows = &self.row_idx[self.col_ptr[col]..self.col_ptr[col + 1]];
            let values = &mut self.values[self.col_ptr[col]..self.col_ptr[col + 1]];
            let mut k = 0;
            for (p, &row) in unknowns[..=q].iter().enumerate() {
                while rows[k] != row {
                    k += 1;
                }
                values[k] += block[p * m + q];
            }
        }
    }
}

#[derive(Debug)]
pub enum SolverError {
    /// The matrix is singular or not positive definite (e.g. rigid-body modes).
    Singular,
    Failed(String),
}

pub trait LinearSolver {
    /// Solves the system, adding the time spent per phase to `times` (matrix
    /// compression counts as assembly).
    fn solve(
        &self,
        matrix: SymmetricMatrix,
        rhs: &[f64],
        times: &mut PhaseTimes,
    ) -> Result<Vec<f64>, SolverError>;
}

/// Sparse LLᵀ with AMD ordering. The matrix is Jacobi-scaled to unit diagonal first, so a
/// pivot below `PIVOT_TOLERANCE` means a (numerically) singular system.
pub struct FaerCholesky {
    par: Par,
}

impl FaerCholesky {
    /// `threads == 1` runs faer sequentially; more threads use the global rayon pool.
    pub fn new(threads: usize) -> Self {
        let par = if threads <= 1 {
            Par::Seq
        } else {
            Par::rayon(threads)
        };
        Self { par }
    }
}

/// Relative pivot threshold on the unit-diagonal scaled matrix. Rigid-body modes give
/// round-off pivots (~1e-15); genuine pivots of supported models are far larger.
const PIVOT_TOLERANCE: f64 = 1e-12;

fn failed(e: &dyn std::fmt::Debug) -> SolverError {
    SolverError::Failed(format!("{e:?}"))
}

impl LinearSolver for FaerCholesky {
    fn solve(
        &self,
        matrix: SymmetricMatrix,
        rhs: &[f64],
        times: &mut PhaseTimes,
    ) -> Result<Vec<f64>, SolverError> {
        let n = matrix.size;
        if n == 0 {
            return Ok(Vec::new());
        }
        let symbolic = timed(&mut times.order, || {
            let order = ordering::nested_dissection(
                &matrix.col_ptr,
                &matrix.row_idx,
                &matrix.positions,
            );
            let mut inverse = vec![0; n];
            for (new, &old) in order.iter().enumerate() {
                inverse[old] = new;
            }
            let perm = PermRef::new_checked(&order, &inverse, n);
            factorize_symbolic_cholesky(
                SymbolicSparseColMatRef::new_checked(n, n, &matrix.col_ptr, None, &matrix.row_idx),
                Side::Upper,
                if std::env::var("CCX_RS_AMD").is_ok() { SymmetricOrdering::Amd } else { SymmetricOrdering::Custom(perm) },
                Default::default(),
            )
        })
        .map_err(|e| failed(&e))?;
        if std::env::var("CCX_RS_STATS").is_ok() {
            if let faer::sparse::linalg::cholesky::SymbolicCholeskyRaw::Supernodal(s) = symbolic.raw() {
                let mut flops = 0.0f64;
                let (b, e, p) = (s.supernode_begin(), s.supernode_end(), s.col_ptr_for_row_idx());
                for k in 0..s.n_supernodes() {
                    let w = e[k] - b[k];
                    let r = p[k + 1] - p[k];
                    for c in 0..w {
                        let h = (w - c + r) as f64;
                        flops += h * h;
                    }
                }
                eprintln!("STATS n={n} nnzA={} nnzL={} gflop={:.2} supernodes={}", matrix.row_idx.len(), symbolic.len_val(), flops / 1e9, s.n_supernodes());
            }
        }
        let (a, scale) = timed(&mut times.assemble, || scaled_matrix(matrix))?;
        let par = self.par;
        let mut buffer = MemBuffer::try_new(StackReq::any_of(&[
            symbolic.factorize_numeric_llt_scratch::<f64>(par, Default::default()),
            symbolic.solve_in_place_scratch::<f64>(1, par),
        ]))
        .map_err(|e| failed(&e))?;
        let stack = MemStack::new(&mut buffer);
        let mut factor_values = vec![0.0; symbolic.len_val()];
        // Pivots below the tolerance are replaced by +inf, which poisons the factor; that is
        // how a singular system is detected (faer does not report the regularization count).
        let regularization = LltRegularization {
            dynamic_regularization_delta: f64::INFINITY,
            dynamic_regularization_epsilon: PIVOT_TOLERANCE,
        };
        timed(&mut times.factorize, || {
            symbolic.factorize_numeric_llt::<f64>(
                &mut factor_values,
                a.as_ref(),
                Side::Upper,
                regularization,
                par,
                stack,
                Default::default(),
            )
        })
        .map_err(|_| SolverError::Singular)?;
        if factor_values.iter().any(|v| !v.is_finite()) {
            return Err(SolverError::Singular);
        }
        let llt = LltRef::new(&symbolic, &factor_values);

        let mut x: Vec<f64> = rhs.iter().zip(&scale).map(|(b, s)| b * s).collect();
        timed(&mut times.solve, || {
            llt.solve_in_place_with_conj(
                Conj::No,
                MatMut::from_column_major_slice_mut(&mut x, n, 1),
                par,
                stack,
            )
        });
        Ok(x.iter().zip(&scale).map(|(y, s)| y * s).collect())
    }
}

/// The matrix scaled to unit diagonal, D^-1/2·A·D^-1/2, and D^-1/2.
fn scaled_matrix(
    matrix: SymmetricMatrix,
) -> Result<(SparseColMat<usize, f64>, Vec<f64>), SolverError> {
    let SymmetricMatrix {
        size,
        col_ptr,
        row_idx,
        mut values,
        ..
    } = matrix;
    let mut scale = vec![0.0; size];
    for col in 0..size {
        let diagonal = match row_idx[col_ptr[col]..col_ptr[col + 1]].last() {
            Some(&row) if row == col => values[col_ptr[col + 1] - 1],
            _ => 0.0,
        };
        if diagonal <= 0.0 {
            return Err(SolverError::Singular);
        }
        scale[col] = 1.0 / diagonal.sqrt();
    }
    for col in 0..size {
        for k in col_ptr[col]..col_ptr[col + 1] {
            values[k] *= scale[row_idx[k]] * scale[col];
        }
    }
    let symbolic = SymbolicSparseColMat::new_checked(size, size, col_ptr, None, row_idx);
    Ok((SparseColMat::new(symbolic, values), scale))
}
