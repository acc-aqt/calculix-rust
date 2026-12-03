//! Linear solver interface and the faer sparse Cholesky implementation.

use faer::dyn_stack::{MemBuffer, MemStack, StackReq};
use faer::linalg::cholesky::llt::factor::LltRegularization;
use faer::sparse::linalg::cholesky::{LltRef, SymmetricOrdering, factorize_symbolic_cholesky};
use faer::sparse::{SparseColMat, Triplet};
use faer::{Conj, MatMut, Par, Side};

/// Symmetric matrix given by its upper triangle (row <= col). Duplicate entries add up.
pub struct SymmetricMatrix {
    pub size: usize,
    pub upper: Vec<(usize, usize, f64)>,
}

#[derive(Debug)]
pub enum SolverError {
    /// The matrix is singular or not positive definite (e.g. rigid-body modes).
    Singular,
    Failed(String),
}

pub trait LinearSolver {
    fn solve(&self, matrix: &SymmetricMatrix, rhs: &[f64]) -> Result<Vec<f64>, SolverError>;
}

/// Sparse LLᵀ with AMD ordering. The matrix is Jacobi-scaled to unit diagonal first, so a
/// pivot below `PIVOT_TOLERANCE` means a (numerically) singular system.
pub struct FaerCholesky;

/// Relative pivot threshold on the unit-diagonal scaled matrix. Rigid-body modes give
/// round-off pivots (~1e-15); genuine pivots of supported models are far larger.
const PIVOT_TOLERANCE: f64 = 1e-12;

impl LinearSolver for FaerCholesky {
    fn solve(&self, matrix: &SymmetricMatrix, rhs: &[f64]) -> Result<Vec<f64>, SolverError> {
        let n = matrix.size;
        if n == 0 {
            return Ok(Vec::new());
        }
        let mut diagonal = vec![0.0; n];
        for &(r, c, v) in &matrix.upper {
            if r == c {
                diagonal[r] += v;
            }
        }
        if diagonal.iter().any(|&d| d <= 0.0) {
            return Err(SolverError::Singular);
        }
        let scale: Vec<f64> = diagonal.iter().map(|d| 1.0 / d.sqrt()).collect();
        let triplets: Vec<Triplet<usize, usize, f64>> = matrix
            .upper
            .iter()
            .map(|&(r, c, v)| Triplet::new(r, c, v * scale[r] * scale[c]))
            .collect();
        let a = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &triplets)
            .map_err(|e| SolverError::Failed(format!("{e:?}")))?;

        let failed = |e: &dyn std::fmt::Debug| SolverError::Failed(format!("{e:?}"));
        let symbolic = factorize_symbolic_cholesky(
            a.symbolic(),
            Side::Upper,
            SymmetricOrdering::Amd,
            Default::default(),
        )
        .map_err(|e| failed(&e))?;
        let par = Par::Seq;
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
        symbolic
            .factorize_numeric_llt::<f64>(
                &mut factor_values,
                a.as_ref(),
                Side::Upper,
                regularization,
                par,
                stack,
                Default::default(),
            )
            .map_err(|_| SolverError::Singular)?;
        if factor_values.iter().any(|v| !v.is_finite()) {
            return Err(SolverError::Singular);
        }
        let llt = LltRef::new(&symbolic, &factor_values);

        let mut x: Vec<f64> = rhs.iter().zip(&scale).map(|(b, s)| b * s).collect();
        llt.solve_in_place_with_conj(
            Conj::No,
            MatMut::from_column_major_slice_mut(&mut x, n, 1),
            par,
            stack,
        );
        Ok(x.iter().zip(&scale).map(|(y, s)| y * s).collect())
    }
}
