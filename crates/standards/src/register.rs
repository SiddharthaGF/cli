use clap::{ArgMatches, Args, FromArgMatches};
use cli_core::{
    CommandContext, CommandError, CommandMetadata, Group, OutputFormat, RegistrationError, Registry,
};

use crate::RunContext;
use crate::cli::{Command, RefArgs, ScopeArgs, Standards};

/// Registers the Standards command group. Single exported registration function (S1/#24).
pub fn register(registry: &mut Registry) -> Result<(), RegistrationError> {
    let mut group = Group::new(
        "standards",
        "Inspect the GitHub standard used across ailuracollective repositories.",
    )
    .with_aliases(&["s"]);
    for arg in ScopeArgs::group_args() {
        group = group.arg(arg);
    }

    group.register(crate::commands::list::List)?;
    group.register(crate::commands::show::Show)?;
    group.register(crate::commands::versions::Versions)?;
    group.register_planned(crate::commands::init::Init::new())?;
    group.register_planned(crate::commands::update::Update::new())?;

    // TEMPORARY (#24, removal owner #12): raw adapters for lock/sync.
    register_legacy(&mut group)?;

    registry.register_group(group)?;
    Ok(())
}

fn register_legacy(group: &mut Group) -> Result<(), RegistrationError> {
    #[derive(clap::Args)]
    struct LockInput {
        #[command(flatten)]
        scope: ScopeArgs,
        #[command(flatten)]
        request: crate::LockRequest,
    }
    #[derive(clap::Args)]
    struct SyncInput {
        #[command(flatten)]
        refs: RefArgs,
        #[command(flatten)]
        request: crate::SyncRequest,
    }

    fn run_standards(
        scope: ScopeArgs,
        command: Command,
        ctx: &mut CommandContext<'_>,
    ) -> Result<(), CommandError> {
        let group = Standards { scope, command };
        let mut run_ctx = RunContext {
            stdout: ctx.stdout,
            stderr: ctx.stderr,
            format: ctx.format,
            verbose: ctx.verbose,
        };
        crate::execute(&group, &mut run_ctx).map_err(|e| e.to_command_error())
    }

    group.register_raw(
        CommandMetadata::new("lock", "Finalize the adoption record after implementation and required adaptations are completed.").with_aliases(&["l"]),
        LockInput::augment_args(clap::Command::new("lock")),
        &[OutputFormat::Human, OutputFormat::Json],
        |matches: &ArgMatches, ctx: &mut CommandContext<'_>| {
            let input = LockInput::from_arg_matches(matches).map_err(|e| CommandError::invalid_usage(e.to_string()))?;
            run_standards(input.scope, Command::Lock(input.request), ctx)
        },
    )?;
    group.register_raw(
        CommandMetadata::new(
            "sync",
            "Sync standard labels from the repository's final .github/labels.yml.",
        )
        .with_aliases(&["sy"]),
        SyncInput::augment_args(clap::Command::new("sync")),
        &[OutputFormat::Human, OutputFormat::Json],
        |matches: &ArgMatches, ctx: &mut CommandContext<'_>| {
            let input = SyncInput::from_arg_matches(matches)
                .map_err(|e| CommandError::invalid_usage(e.to_string()))?;
            run_standards(input.refs.into(), Command::Sync(input.request), ctx)
        },
    )?;
    Ok(())
}
