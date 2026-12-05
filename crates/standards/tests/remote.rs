use clap::Parser;
use standards::commands::inputs::scope::{RefArgs, ScopeArgs};
use standards::commands::versions::VersionsInput;

#[derive(Parser, Debug)]
struct ScopeWrap {
    #[command(flatten)]
    scope: ScopeArgs,
}

#[derive(Parser, Debug)]
struct VersionsWrap {
    #[command(flatten)]
    input: VersionsInput,
}

fn parse_scope(args: &[&str]) -> ScopeArgs {
    let mut argv = vec!["standards".to_string()];
    argv.extend(args.iter().map(|s| s.to_string()));
    ScopeWrap::parse_from(argv).scope
}

#[test]
fn the_repository_defaults_to_the_canonical_one() {
    let scope = parse_scope(&[]);
    assert_eq!(scope.repo(), "ailuracollective/standards");
    assert_eq!(scope.repo, None, "an unset flag must stay unset");
}

#[test]
fn the_repository_can_be_overridden() {
    let scope = parse_scope(&["--repo", "acme/std"]);
    assert_eq!(scope.repo(), "acme/std");
}

#[test]
fn the_default_version_is_the_latest_release() {
    let scope = parse_scope(&[]);
    assert_eq!(
        scope.source(),
        ailura_standard::domain::source::Source::LatestRelease
    );
}

#[test]
fn the_branch_can_be_read_instead() {
    let scope = parse_scope(&["--branch"]);
    assert_eq!(
        scope.source(),
        ailura_standard::domain::source::Source::Branch
    );
}

#[test]
fn an_explicit_reference_can_be_read() {
    let scope = parse_scope(&["--rev", "v0.4.0"]);
    assert_eq!(
        scope.source(),
        ailura_standard::domain::source::Source::Rev("v0.4.0".to_string())
    );
}

#[test]
fn branch_and_explicit_reference_conflict() {
    let err = ScopeWrap::try_parse_from(["standards", "--branch", "--rev", "v0.4.0"])
        .expect_err("must conflict");
    assert!(
        err.to_string().contains("cannot be used with"),
        "error: {err}"
    );
}

#[test]
fn versions_command_parses_local_remote_download() {
    let local = VersionsWrap::parse_from(["v"]).input;
    assert!(!local.remote);
    assert!(local.download.is_none());

    let remote = VersionsWrap::parse_from(["v", "--remote"]).input;
    assert!(remote.remote);
    assert!(remote.download.is_none());

    let download = VersionsWrap::parse_from(["v", "--download=2"]).input;
    assert_eq!(download.download.as_deref(), Some("2"));
}

#[test]
fn remote_and_download_conflict() {
    let err =
        VersionsWrap::try_parse_from(["v", "--remote", "--download=1"]).expect_err("must conflict");
    assert!(
        err.to_string().contains("cannot be used with"),
        "error: {err}"
    );
}

#[test]
fn an_invalid_repository_is_rejected_by_the_client() {
    let err =
        match standards::infrastructure::github::sources::GitHubSource::new("ailuracollective") {
            Ok(_) => panic!("a repository without owner/name must be rejected"),
            Err(err) => err,
        };
    assert!(
        err.to_string().contains("expected owner/name"),
        "error: {err}"
    );
}
