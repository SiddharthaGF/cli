use std::io::Write;

use crate::cli::{InitRequest, Standards};
use crate::standard::adoption::{self, Adoption};
use crate::standard::config::Config;
use crate::standard::materialize;
use crate::standard::render;
use crate::version::resolve;
use crate::version::source::Source;
use crate::version::store::Store;
use crate::{Error, GitHub};

mod flags;
mod handoff;
mod owners;
mod prompt;
mod report;

/// Adopts the standard here: asks, installs, and records.
///
/// Unresolved conflicts prevent all checkout writes. The record is written
/// only after applying the artifacts.
pub fn run(group: &Standards, request: &InitRequest, stdout: &mut impl Write) -> Result<(), Error> {
    let mut config = Config::load(&request.path)?;
    let repo = adoption::resolve_repo(group.repo.as_deref(), &config);
    let mut adoption = Adoption::from_config(&config, &repo);
    let transport = GitHub::new(&repo)?;
    let store = Store::open()?;

    let version = match pinned_version(group, &adoption) {
        Some(version) => Some(version),
        None if group.branch => None,
        None => Some(resolve::reference(&transport, &Source::LatestRelease)?),
    };

    if let Some(version) = &version {
        adoption.version = version.clone();
    }

    if request.non_interactive {
        flags::fold(&mut adoption, request)?;
    } else {
        // `--rev` already names the version, so only an unpinned run asks for it.
        prompt::ask(&mut adoption, request, group.rev.is_none())?;
        flags::fold(&mut adoption, request)?;
    }

    let source = if group.branch {
        Source::Branch
    } else {
        Source::Rev(adoption.version.clone())
    };

    let (snapshot, reference) = resolve::snapshot(&repo, &source, &transport, &store)?;
    adoption.version = reference;
    adoption.repo = repo;

    // A standard that lacks an artifact the adoption enables is incomplete:
    // refuse before writing or recording anything.
    render::validate(&snapshot, &adoption)?;

    let plan = materialize::plan(&snapshot, &adoption, &request.path)?;
    let overwrite = match overwrite_policy(
        request.force,
        request.non_interactive,
        plan.conflicts().len(),
    ) {
        Overwrite::Yes => true,
        Overwrite::No => false,
        Overwrite::Ask => prompt::confirm_overwrite(&plan, stdout)?,
    };

    let report = materialize::apply(plan, overwrite, request.dry_run, stdout)?;

    report::finish(&mut config, &adoption, &report, request, stdout)?;

    // A dry run writes nothing, so there is nothing to hand off yet.
    if !request.dry_run {
        handoff::emit(&snapshot, request, stdout)?;
    }

    Ok(())
}

/// Who decides what happens to files that differ from the standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overwrite {
    Yes,
    No,
    Ask,
}

fn overwrite_policy(force: bool, non_interactive: bool, conflicts: usize) -> Overwrite {
    if force {
        Overwrite::Yes
    } else if conflicts == 0 || non_interactive {
        Overwrite::No
    } else {
        Overwrite::Ask
    }
}

/// `--branch` and `--rev` are the only ways to name a version on the command
/// line; the record is the fallback.
fn pinned_version(group: &Standards, adoption: &Adoption) -> Option<String> {
    if group.branch {
        return None;
    }

    group
        .rev
        .clone()
        .or_else(|| adoption.pinned_version().map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::{Overwrite, overwrite_policy, pinned_version};
    use crate::standard::adoption::Adoption;
    use crate::standard::config::Config;
    use crate::test_support::TempDir;

    fn adoption_from(temp: &TempDir) -> (Config, Adoption) {
        let config = Config::load(temp.path()).expect("load");
        let adoption = Adoption::from_config(&config, "acme/standards");
        (config, adoption)
    }

    #[test]
    fn overwriting_is_decided_by_flags_and_conflicts() {
        assert_eq!(overwrite_policy(true, true, 3), Overwrite::Yes);
        assert_eq!(overwrite_policy(false, true, 0), Overwrite::No);
        assert_eq!(overwrite_policy(false, true, 2), Overwrite::No);
        assert_eq!(overwrite_policy(false, false, 0), Overwrite::No);
        assert_eq!(overwrite_policy(false, false, 2), Overwrite::Ask);
    }

    #[test]
    fn the_reference_comes_from_the_flag_then_the_record() {
        let temp = TempDir::new();
        let (_config, mut adoption) = adoption_from(&temp);
        let mut group = crate::Group {
            repo: None,
            branch: false,
            rev: Some("v2.0.0".to_string()),
            command: crate::Subcommand::List,
        };

        assert_eq!(pinned_version(&group, &adoption).as_deref(), Some("v2.0.0"));

        group.rev = None;
        assert_eq!(pinned_version(&group, &adoption), None);

        adoption.version = "v1.0.0".to_string();
        assert_eq!(pinned_version(&group, &adoption).as_deref(), Some("v1.0.0"));

        group.branch = true;
        assert_eq!(
            pinned_version(&group, &adoption),
            None,
            "a branch is not pinned"
        );
    }
}
