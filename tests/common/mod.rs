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
    run_deck_with_files(job, deck, &[])
}

/// Like `run_deck`, plus extra files (e.g. for `*INCLUDE`) at paths relative to the job dir.
pub fn run_deck_with_files(job: &str, deck: &str, files: &[(&str, &str)]) -> JobRun {
    let dir = tempfile::tempdir().expect("create temp dir");
    std::fs::write(dir.path().join(format!("{job}.inp")), deck).expect("write deck");
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).expect("create include dir");
        std::fs::write(path, text).expect("write include file");
    }
    run_in(dir, job, &[], &[])
}

fn run_in(dir: tempfile::TempDir, job: &str, args: &[&str], env: &[(&str, &str)]) -> JobRun {
    let output = Command::new(env!("CARGO_BIN_EXE_ccx-rs"))
        .args(["-i", job])
        .args(args)
        .envs(env.iter().copied())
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

/// Runs `tests/decks/<name>.inp` (plus the include directory `tests/decks/<name>/`, if any)
/// in a temp dir.
pub fn run_stored_deck(name: &str) -> JobRun {
    run_stored_deck_with(name, &[], &[])
}

/// Like `run_stored_deck`, with extra command-line arguments after `-i <job>` and extra
/// environment variables.
pub fn run_stored_deck_with(name: &str, args: &[&str], env: &[(&str, &str)]) -> JobRun {
    let dir = tempfile::tempdir().expect("create temp dir");
    let deck = repo_path(&format!("tests/decks/{name}.inp"));
    std::fs::copy(&deck, dir.path().join(format!("{name}.inp"))).expect("copy deck");
    let support = repo_path(&format!("tests/decks/{name}"));
    if support.is_dir() {
        copy_dir(&support, &dir.path().join(name));
    }
    run_in(dir, name, args, env)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read dir") {
        let path = entry.expect("dir entry").path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("copy file");
        }
    }
}

/// Runs `tests/decks/<name>.inp` and compares its .dat and .frd against
/// `tests/reference/<name>.{dat,frd}` (ccx 2.24 output) with the spec's accuracy gate.
pub fn assert_deck_matches_ccx(name: &str) {
    assert_run_matches_ccx(name, &run_stored_deck(name));
}

/// Compares the output of `run` (a run of `tests/decks/<name>.inp`) against the stored
/// ccx 2.24 reference.
pub fn assert_run_matches_ccx(name: &str, run: &JobRun) {
    let reference_text = std::fs::read_to_string(repo_path(&format!("tests/reference/{name}.dat")))
        .expect("read reference .dat (regenerate with scripts/regenerate_references.py)");
    let reference = dat::parse(&reference_text).expect("reference .dat is malformed");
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
