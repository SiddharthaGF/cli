use crate::Error;
use crate::standard::config::Config;

pub const DEFAULT_COMMENT_AUTHOR: &str = "AiluraKitty";
pub const DEFAULT_COMMENT_TOKEN: &str = "AILURA_PR_COMPLIANCE_TOKEN";

/// How `init` treats `.github/CODEOWNERS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeownersMode {
    /// Leave whatever the repository already has.
    Keep,
    /// Never write the file.
    Skip,
    /// Generate the standard's pattern structure with these owners.
    Owners(Vec<String>),
}

impl CodeownersMode {
    fn from_record(config: &Config) -> Self {
        match config.text(Some("codeowners"), "mode") {
            Some("skip") => Self::Skip,
            Some("owners") => Self::Owners(config.strings("codeowners", "owners")),
            _ => Self::Keep,
        }
    }

    fn write(&self, config: &mut Config) {
        match self {
            Self::Keep => {
                config.set_in("codeowners", "mode", "keep");
                config.remove_in("codeowners", "owners");
            }
            Self::Skip => {
                config.set_in("codeowners", "mode", "skip");
                config.remove_in("codeowners", "owners");
            }
            Self::Owners(owners) => {
                config.set_in("codeowners", "mode", "owners");
                config.set_strings("codeowners", "owners", owners);
            }
        }
    }
}

/// One repository's adoption of the standard: the only model of that decision.
///
/// Prompts, flags, the repository record and the installer all read and write
/// this type, so the schema of the record is understood in exactly one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adoption {
    pub version: String,
    pub repo: String,
    pub codeowners: CodeownersMode,
    pub policy: bool,
    pub status_comment: bool,
    pub comment_author: String,
    pub comment_token: String,
    pub release: String,
    pub deploy: bool,
    pub conventions: bool,
}

impl Adoption {
    /// The record supplies every answer; an absent record yields the documented
    /// defaults, which is what makes re-running `init` non-destructive.
    pub fn from_config(config: &Config, repo: &str) -> Self {
        Self {
            version: config.text(None, "version").unwrap_or_default().to_string(),
            repo: repo.to_string(),
            codeowners: CodeownersMode::from_record(config),
            policy: config.boolean("policy", "enabled").unwrap_or(true),
            status_comment: config.boolean("policy", "status_comment").unwrap_or(false),
            comment_author: config
                .text(Some("policy"), "comment_author")
                .unwrap_or(DEFAULT_COMMENT_AUTHOR)
                .to_string(),
            comment_token: config
                .text(Some("policy"), "comment_token")
                .unwrap_or(DEFAULT_COMMENT_TOKEN)
                .to_string(),
            release: config
                .text(Some("release"), "tool")
                .unwrap_or("none")
                .to_string(),
            deploy: config.boolean("deploy", "enabled").unwrap_or(false),
            conventions: config
                .boolean("conventions", "organization")
                .unwrap_or(true),
        }
    }

    /// Writes the adoption into the record, then saves it.
    pub fn store(&self, config: &mut Config) -> Result<(), Error> {
        config.set("version", &self.version);
        config.set("repo", &self.repo);
        config.set_bool("policy", "enabled", self.policy);
        config.set_bool("policy", "status_comment", self.status_comment);
        if self.status_comment {
            config.set_in("policy", "comment_author", &self.comment_author);
            config.set_in("policy", "comment_token", &self.comment_token);
        }
        self.codeowners.write(config);
        config.set_in("release", "tool", &self.release);
        config.set_bool("deploy", "enabled", self.deploy);
        config.set_bool("conventions", "organization", self.conventions);
        config.save()
    }

    /// The version recorded in the repository, if any.
    pub fn pinned_version(&self) -> Option<&str> {
        (!self.version.is_empty()).then_some(self.version.as_str())
    }

    pub fn uses_release_please(&self) -> bool {
        self.release == "release-please"
    }
}

/// Precedence for the repository holding the standard: flag, then record, then
/// the canonical repository.
pub fn resolve_repo(flag: Option<&str>, config: &Config) -> String {
    flag.map(str::to_string)
        .or_else(|| config.text(None, "repo").map(str::to_string))
        .unwrap_or_else(|| crate::DEFAULT_REPO.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Adoption, CodeownersMode, DEFAULT_COMMENT_AUTHOR, resolve_repo};
    use crate::standard::config::{Config, FILE_NAMES};
    use crate::test_support::TempDir;

    #[test]
    fn an_empty_record_yields_the_documented_defaults() {
        let temp = TempDir::new();
        let config = Config::load(temp.path()).expect("load");
        let adoption = Adoption::from_config(&config, "acme/standards");

        assert!(adoption.policy, "the gate defaults on");
        assert!(!adoption.status_comment, "no secret is assumed");
        assert!(adoption.conventions);
        assert_eq!(adoption.codeowners, CodeownersMode::Keep);
        assert_eq!(adoption.release, "none");
        assert!(!adoption.deploy);
        assert_eq!(adoption.comment_author, DEFAULT_COMMENT_AUTHOR);
        assert_eq!(adoption.version, "");
        assert_eq!(adoption.pinned_version(), None);
    }

    #[test]
    fn the_record_round_trips_through_the_model() {
        let temp = TempDir::new();
        let mut config = Config::load(temp.path()).expect("load");
        let mut adoption = Adoption::from_config(&config, "acme/standards");
        adoption.version = "v1.0.0".to_string();
        adoption.policy = false;
        adoption.status_comment = true;
        adoption.comment_author = "AcmeBot".to_string();
        adoption.comment_token = "ACME_TOKEN".to_string();
        adoption.codeowners = CodeownersMode::Owners(vec!["@acme/core".to_string()]);
        adoption.release = "release-please".to_string();
        adoption.deploy = true;
        adoption.conventions = false;
        adoption.store(&mut config).expect("store");

        let reloaded = Config::load(temp.path()).expect("reload");
        assert_eq!(Adoption::from_config(&reloaded, "acme/standards"), adoption);
        assert_eq!(adoption.pinned_version(), Some("v1.0.0"));
    }

    #[test]
    fn switching_codeowners_to_skip_drops_the_stale_owners() {
        let temp = TempDir::new();
        let mut config = Config::load(temp.path()).expect("load");
        let mut adoption = Adoption::from_config(&config, "acme/standards");
        adoption.codeowners = CodeownersMode::Owners(vec!["@acme/core".to_string()]);
        adoption.store(&mut config).expect("store");
        adoption.codeowners = CodeownersMode::Skip;
        adoption.store(&mut config).expect("store again");

        let text = fs::read_to_string(config.path()).expect("read");
        assert!(text.contains("mode = \"skip\""), "{text}");
        assert!(
            !text.contains("owners ="),
            "stale owners must not linger: {text}"
        );
        let reloaded = Config::load(temp.path()).expect("reload");
        assert_eq!(
            Adoption::from_config(&reloaded, "acme/standards").codeowners,
            CodeownersMode::Skip
        );
    }

    #[test]
    fn storing_preserves_unrelated_keys() {
        let temp = TempDir::new();
        fs::write(
            temp.path().join(FILE_NAMES[0]),
            "version = \"v0.1.0\"\n\n[future]\nkeep = true\n",
        )
        .expect("write");

        let mut config = Config::load(temp.path()).expect("load");
        let adoption = Adoption::from_config(&config, "acme/standards");
        adoption.store(&mut config).expect("store");

        let text = fs::read_to_string(config.path()).expect("read");
        assert!(text.contains("[future]"), "{text}");
        assert!(text.contains("keep = true"), "{text}");
    }

    #[test]
    fn the_repository_precedence_is_flag_then_record_then_canonical() {
        let temp = TempDir::new();
        let mut config = Config::load(temp.path()).expect("load");

        assert_eq!(resolve_repo(None, &config), crate::DEFAULT_REPO);

        config.set("repo", "acme/recorded");
        assert_eq!(resolve_repo(None, &config), "acme/recorded");
        assert_eq!(resolve_repo(Some("acme/flag"), &config), "acme/flag");
    }

    #[test]
    fn release_please_is_read_from_the_tool_field() {
        let temp = TempDir::new();
        let config = Config::load(temp.path()).expect("load");
        let mut adoption = Adoption::from_config(&config, "acme/standards");
        assert!(!adoption.uses_release_please());
        adoption.release = "release-please".to_string();
        assert!(adoption.uses_release_please());
    }
}
