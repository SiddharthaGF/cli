use clap::Subcommand;

use crate::version::source::Source;

/// The repository that holds the canonical standard.
pub const DEFAULT_REPO: &str = "ailuracollective/standards";

/// The `standards` command group, read from a version of the remote repository.
#[derive(Debug, clap::Args)]
pub struct Standards {
    /// Repository holding the standard, as `owner/name`.
    ///
    /// Defaults to the canonical repository, or to the one recorded in
    /// `.alu.standards.toml` when running `init`.
    #[arg(long, global = true, value_name = "OWNER/NAME")]
    pub repo: Option<String>,

    /// Read the current state of the default branch instead of the latest release.
    ///
    /// A branch moves, so its commit is resolved again on every run.
    #[arg(long, global = true, conflicts_with = "rev")]
    pub branch: bool,

    /// Read an explicit tag or commit instead of the latest release.
    #[arg(long, global = true, value_name = "REF")]
    pub rev: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// List the artifacts of the standard as they exist in that version.
    List,

    /// Print one artifact from the remote. A directory lists its entries.
    Show {
        /// Path inside the repository, for example `.github/labels.yml`.
        path: String,
    },

    /// List this repository's local or remote versions.
    ///
    /// Older cache entries without repository provenance are not reused.
    Versions(VersionsRequest),

    /// Adopt the standard here: install its artifacts and record the adoption.
    Init(InitRequest),
}

/// The command group and the mapping from its flags to the version policy.
impl Standards {
    pub fn repo(&self) -> &str {
        self.repo.as_deref().unwrap_or(DEFAULT_REPO)
    }

    pub fn source(&self) -> Source {
        self.source_with(None)
    }

    /// Explicit flags win over the version pinned in the repository record.
    pub fn source_with(&self, pinned: Option<&str>) -> Source {
        if self.branch {
            Source::Branch
        } else if let Some(reference) = &self.rev {
            Source::Rev(reference.clone())
        } else if let Some(reference) = pinned {
            Source::Rev(reference.to_string())
        } else {
            Source::LatestRelease
        }
    }
}

/// Flags accepted by `standards versions`, as parsed from the command line.
#[derive(Debug, clap::Args)]
pub struct VersionsRequest {
    /// List the versions published on the remote instead of the local ones.
    #[arg(long, conflicts_with = "download")]
    pub remote: bool,

    /// Download a version: the number shown by `--remote`, or a tag.
    #[arg(long, value_name = "VERSION")]
    pub download: Option<String>,

    /// Re-resolve a stored reference instead of reusing it.
    ///
    /// A tag is immutable by convention, not by Git: one that was deleted and
    /// recreated still points, locally, to the commit this store already has.
    /// Use this after re-cutting a release.
    #[arg(long, requires = "download")]
    pub refresh: bool,
}

/// What the parsed flags actually mean. Commands consume this, never the flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionsIntent {
    Local,
    Remote,
    Download(String),
}

impl VersionsRequest {
    pub fn intent(&self) -> VersionsIntent {
        match (&self.download, self.remote) {
            (Some(version), _) => VersionsIntent::Download(version.clone()),
            (None, true) => VersionsIntent::Remote,
            (None, false) => VersionsIntent::Local,
        }
    }
}

/// Flags accepted by `standards init`.
///
/// With a terminal attached the missing answers are asked interactively; with
/// `--non-interactive` every decision must come from a flag.
#[derive(Debug, clap::Args)]
pub struct InitRequest {
    /// Repository to initialize.
    #[arg(long, value_name = "DIR", default_value = ".")]
    pub path: std::path::PathBuf,

    /// Ask nothing; take every decision from flags.
    #[arg(long)]
    pub non_interactive: bool,

    /// CODEOWNERS owners, comma separated. Omit to keep the existing file.
    #[arg(long, value_name = "OWNERS", value_delimiter = ',')]
    pub codeowners: Vec<String>,

    /// Never write CODEOWNERS.
    #[arg(long, conflicts_with = "codeowners")]
    pub no_codeowners: bool,

    /// Do not install the policy gate.
    #[arg(long)]
    pub no_policy: bool,

    /// Enable the pull-request status comment, which needs a token secret.
    #[arg(long)]
    pub status_comment: bool,

    /// Login that posts the status comment.
    #[arg(long, value_name = "LOGIN")]
    pub comment_author: Option<String>,

    /// Name of the repository secret holding the comment token.
    #[arg(long, value_name = "SECRET")]
    pub comment_token: Option<String>,

    /// Record that the repository uses Release Please.
    #[arg(long)]
    pub release: bool,

    /// Record that the repository deploys.
    #[arg(long)]
    pub deploy: bool,

    /// Do not copy the organization conventions.
    #[arg(long)]
    pub no_conventions: bool,

    /// Show what would be written without touching anything.
    #[arg(long)]
    pub dry_run: bool,

    /// Overwrite files that differ from the standard.
    #[arg(long)]
    pub force: bool,

    /// Copy the handoff prompt to the clipboard instead of asking.
    ///
    /// The prompt lists the work a literal copy cannot do: where this stack differs,
    /// which owners review, and the release, deployment, and remote-label decisions.
    /// Paste it into an agent to finish the adoption.
    #[arg(long, conflicts_with = "no_handoff")]
    pub clipboard: bool,

    /// Do not offer the handoff prompt at the end of the run.
    #[arg(long)]
    pub no_handoff: bool,
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_REPO, Standards, VersionsIntent, VersionsRequest};
    use crate::version::source::Source;

    #[test]
    fn versions_flags_collapse_into_one_intent() {
        let local = VersionsRequest {
            remote: false,
            download: None,
            refresh: false,
        };
        assert_eq!(local.intent(), VersionsIntent::Local);

        let remote = VersionsRequest {
            remote: true,
            download: None,
            refresh: false,
        };
        assert_eq!(remote.intent(), VersionsIntent::Remote);

        let download = VersionsRequest {
            remote: false,
            download: Some("2".to_string()),
            refresh: false,
        };
        assert_eq!(download.intent(), VersionsIntent::Download("2".to_string()));
    }

    fn standards(repo: Option<&str>, branch: bool, rev: Option<&str>) -> Standards {
        Standards {
            repo: repo.map(str::to_string),
            branch,
            rev: rev.map(str::to_string),
            command: super::Command::List,
        }
    }

    #[test]
    fn the_repository_defaults_to_the_canonical_one() {
        assert_eq!(standards(None, false, None).repo(), DEFAULT_REPO);
        assert_eq!(standards(Some("acme/std"), false, None).repo(), "acme/std");
    }

    #[test]
    fn an_explicit_reference_wins_over_the_pinned_one() {
        let pinned = Some("v1.0.0");

        assert_eq!(
            standards(None, false, None).source_with(pinned),
            Source::Rev("v1.0.0".to_string())
        );
        assert_eq!(
            standards(None, false, Some("v0.9.0")).source_with(pinned),
            Source::Rev("v0.9.0".to_string())
        );
        assert_eq!(
            standards(None, true, None).source_with(pinned),
            Source::Branch
        );
        assert_eq!(
            standards(None, false, None).source_with(None),
            Source::LatestRelease
        );
    }
}
