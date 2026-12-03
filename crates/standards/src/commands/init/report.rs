use std::io::Write;

use crate::Error;
use crate::cli::InitRequest;
use crate::standard::adoption::{Adoption, CodeownersMode};
use crate::standard::config::Config;
use crate::standard::materialize::Report;

/// Records the adoption, or reports why the repository is not at that version.
///
/// The record is written last and only when nothing conflicted, so it can never
/// claim a version the repository does not have.
pub(super) fn finish(
    config: &mut Config,
    adoption: &Adoption,
    report: &Report,
    request: &InitRequest,
    stdout: &mut impl Write,
) -> Result<(), Error> {
    // Conflicts mean the repository is not at that version, with or without
    // --dry-run, so both exit non-zero and double as a drift check.
    if !report.is_clean() {
        if request.dry_run {
            let _ = writeln!(stdout, "dry run: nothing recorded");
        }
        return Err(Error::Conflicts {
            count: report.conflicts.len(),
        });
    }

    if request.dry_run {
        let _ = writeln!(stdout, "dry run: nothing recorded");
        return Ok(());
    }

    adoption.store(config)?;

    let _ = writeln!(stdout, "recorded adoption in {}", config.path().display());
    let _ = writeln!(stdout, "  version:     {}", adoption.version);
    let _ = writeln!(
        stdout,
        "  codeowners:  {}",
        match &adoption.codeowners {
            CodeownersMode::Keep => "keep the existing file".to_string(),
            CodeownersMode::Skip => "not written".to_string(),
            CodeownersMode::Owners(owners) => owners.join(" "),
        }
    );
    let _ = writeln!(
        stdout,
        "  policy:      {}",
        if adoption.policy {
            "installed"
        } else {
            "not installed"
        }
    );
    let _ = writeln!(
        stdout,
        "  status comment: {}",
        if adoption.status_comment {
            "enabled"
        } else {
            "disabled"
        }
    );
    let _ = writeln!(stdout, "  release:     {}", adoption.release);
    let _ = writeln!(stdout, "  deploy:      {}", adoption.deploy);
    let _ = writeln!(
        stdout,
        "  conventions: {}",
        if adoption.conventions {
            "copied when missing"
        } else {
            "skipped"
        }
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::finish;
    use crate::cli::InitRequest;
    use crate::standard::adoption::Adoption;
    use crate::standard::config::Config;
    use crate::standard::materialize::Report;
    use crate::test_support::TempDir;

    fn request(dry_run: bool) -> InitRequest {
        InitRequest {
            path: std::path::PathBuf::from("."),
            non_interactive: true,
            codeowners: Vec::new(),
            no_codeowners: false,
            no_policy: false,
            status_comment: false,
            comment_author: None,
            comment_token: None,
            release: false,
            deploy: false,
            no_conventions: false,
            dry_run,
            force: false,
            clipboard: false,
            no_handoff: false,
        }
    }

    fn adoption(config: &Config) -> Adoption {
        let mut adoption = Adoption::from_config(config, "acme/standards");
        adoption.version = "v1.0.0".to_string();
        adoption
    }

    #[test]
    fn a_clean_run_records_the_adoption() {
        let temp = TempDir::new();
        let mut config = Config::load(temp.path()).expect("load");
        let adoption = adoption(&config);
        let mut stdout = Vec::new();

        finish(
            &mut config,
            &adoption,
            &Report::default(),
            &request(false),
            &mut stdout,
        )
        .expect("finish");

        let reloaded = Config::load(temp.path()).expect("reload");
        assert_eq!(reloaded.text(None, "version"), Some("v1.0.0"));
        assert_eq!(reloaded.text(None, "repo"), Some("acme/standards"));
    }

    #[test]
    fn a_conflict_blocks_the_record_even_on_a_dry_run() {
        let temp = TempDir::new();
        let mut config = Config::load(temp.path()).expect("load");
        let adoption = adoption(&config);
        let mut report = Report::default();
        report.conflicts.push(".github/labels.yml".to_string());
        let mut stdout = Vec::new();

        let err = finish(&mut config, &adoption, &report, &request(true), &mut stdout)
            .expect_err("a conflict must fail");

        assert!(err.to_string().contains("1 file"), "{err}");
        assert!(!config.path().exists(), "nothing may be recorded");
    }
}
