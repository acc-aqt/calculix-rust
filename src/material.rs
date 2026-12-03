use crate::model::IsotropicElastic;

/// 6x6 elasticity matrix, strain order xx, yy, zz, xy, xz, yz with engineering shear.
pub type ElasticityMatrix = [[f64; 6]; 6];

/// ccx linel.f, isotropic case.
pub fn isotropic(elastic: IsotropicElastic) -> ElasticityMatrix {
    let IsotropicElastic {
        youngs_modulus: e,
        poissons_ratio: nu,
    } = elastic;
    let lambda = e * nu / ((1.0 + nu) * (1.0 - 2.0 * nu));
    let mu = e / (2.0 * (1.0 + nu));
    let mut d = [[0.0; 6]; 6];
    for i in 0..3 {
        d[i][..3].fill(lambda);
        d[i][i] = lambda + 2.0 * mu;
        d[i + 3][i + 3] = mu;
    }
    d
}
