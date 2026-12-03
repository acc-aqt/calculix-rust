#![allow(dead_code)]

pub mod dat;
pub mod frd;

use std::path::{Path, PathBuf};
use std::process::Command;

pub struct JobRun {
    pub dir: tempfile::TempDir,
    pub job: String,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl JobRun {
    pub fn succeeded(&self) -> bool {
        self.exit_code == Some(0)
    }

    pub fn dat_text(&self) -> String {
        let path = self.dir.path().join(format!("{}.dat", self.job));
        std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "cannot read {}: {e}\nstderr:\n{}",
                path.display(),
                self.stderr
            )
        })
    }

    pub fn frd_text(&self) -> String {
        let path = self.dir.path().join(format!("{}.frd", self.job));
        std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "cannot read {}: {e}\nstderr:\n{}",
                path.display(),
                self.stderr
            )
        })
    }

    pub fn frd(&self) -> frd::FrdFile {
        frd::parse(&self.frd_text()).unwrap_or_else(|e| panic!("ccx-rs .frd is malformed: {e}"))
    }

    pub fn dat(&self) -> dat::DatFile {
        dat::parse(&self.dat_text()).unwrap_or_else(|e| panic!("ccx-rs .dat is malformed: {e}"))
    }
}

pub fn repo_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Writes `deck` as `<job>.inp` into a fresh temp dir and runs `ccx-rs -i <job>` there.
pub fn run_deck(job: &str, deck: &str) -> JobRun {
    let dir = tempfile::tempdir().expect("create temp dir");
    std::fs::write(dir.path().join(format!("{job}.inp")), deck).expect("write deck");
    let output = Command::new(env!("CARGO_BIN_EXE_ccx-rs"))
        .args(["-i", job])
        .current_dir(dir.path())
        .output()
        .expect("spawn ccx-rs");
    JobRun {
        dir,
        job: job.to_string(),
        exit_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Runs `tests/decks/<name>.inp` and compares its .dat and .frd against
/// `tests/reference/<name>.{dat,frd}` (ccx 2.24 output) with the spec's accuracy gate.
pub fn assert_deck_matches_ccx(name: &str) {
    let deck =
        std::fs::read_to_string(repo_path(&format!("tests/decks/{name}.inp"))).expect("read deck");
    let reference_text = std::fs::read_to_string(repo_path(&format!("tests/reference/{name}.dat")))
        .expect("read reference .dat (regenerate with scripts/regenerate_references.py)");
    let reference = dat::parse(&reference_text).expect("reference .dat is malformed");
    let run = run_deck(name, &deck);
    assert!(
        run.succeeded(),
        "ccx-rs failed ({:?}):\n{}",
        run.exit_code,
        run.stderr
    );
    if let Err(e) = dat::compare(&run.dat(), &reference) {
        panic!("{name}: .dat differs from ccx 2.24 reference: {e}");
    }
    let reference_frd = std::fs::read_to_string(repo_path(&format!("tests/reference/{name}.frd")))
        .expect("read reference .frd (regenerate with scripts/regenerate_references.py)");
    let reference_frd = frd::parse(&reference_frd).expect("reference .frd is malformed");
    if let Err(e) = frd::compare(&run.frd(), &reference_frd) {
        panic!("{name}: .frd differs from ccx 2.24 reference: {e}");
    }
}
