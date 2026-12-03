//! Tests for the command line surface.

use std::ffi::OsString;

use clap::Parser;
use xspring::cli::root::{Cli, expand_aliases};

/// Parses a command line the way `main` does.
fn parse(args: &[&str]) -> Cli {
    let args = expand_aliases(args.iter().map(OsString::from));
    Cli::parse_from(args)
}

/// Two list kinds at once are rejected instead of silently printing only the
/// first one.
#[test]
fn two_list_kinds_at_once_are_rejected() {
    let result = Cli::try_parse_from(expand_aliases(
        ["xspring", "list", "-j", "-d"].iter().map(OsString::from),
    ));

    assert!(result.is_err());
}

#[test]
fn the_shorthand_turns_off_the_git_repository() {
    let cli = parse(&["xspring", "-ng"]);

    assert!(cli.no_git);
}

#[test]
fn the_long_flag_turns_off_the_git_repository() {
    let cli = parse(&["xspring", "--no-git"]);

    assert!(cli.no_git);
}

#[test]
fn the_git_repository_is_on_by_default() {
    let cli = parse(&["xspring"]);

    assert!(!cli.no_git);
}

#[test]
fn the_shorthand_works_after_a_subcommand() {
    let cli = parse(&["xspring", "quick", "-ng"]);

    assert!(cli.no_git);
    assert!(matches!(
        cli.command,
        Some(xspring::cli::commands::Commands::Quick { .. })
    ));
}

#[test]
fn the_shorthand_does_not_swallow_the_other_flags() {
    let cli = parse(&["xspring", "quick", "-ng", "-m", "-e"]);

    assert!(cli.no_git);

    let Some(xspring::cli::commands::Commands::Quick {
        maven, extended, ..
    }) = cli.command
    else {
        panic!("expected the quick command");
    };

    assert!(maven);
    assert!(extended);
}

/// `xspring new` with no flags parses; it is the interactive entry point.
#[test]
fn new_with_no_flags_parses() {
    let cli = parse(&["xspring", "new"]);

    let Some(xspring::cli::commands::Commands::New {
        group_id,
        artifact_id,
        name,
        description,
        project_type,
        maven,
        language,
        boot_version,
        packaging,
        java_version,
        deps,
    }) = cli.command
    else {
        panic!("expected the new command");
    };

    assert!(group_id.is_none());
    assert!(artifact_id.is_none());
    assert!(name.is_none());
    assert!(description.is_none());
    assert!(project_type.is_none());
    assert!(!maven);
    assert!(language.is_none());
    assert!(boot_version.is_none());
    assert!(packaging.is_none());
    assert!(java_version.is_none());
    assert!(deps.is_none());
}

/// Partial flag sets are valid; missing fields stay unset for the handler
/// to default.
#[test]
fn new_with_only_some_flags_parses() {
    let cli = parse(&["xspring", "new", "--artifact-id", "svc", "-m"]);

    let Some(xspring::cli::commands::Commands::New {
        artifact_id, maven, ..
    }) = cli.command
    else {
        panic!("expected the new command");
    };

    assert_eq!(artifact_id.as_deref(), Some("svc"));
    assert!(maven);
}

/// `--deps` is a comma-separated list.
#[test]
fn new_deps_are_comma_separated() {
    let cli = parse(&["xspring", "new", "-d", "web,data-jpa,,h2"]);

    let Some(xspring::cli::commands::Commands::New { deps, .. }) = cli.command else {
        panic!("expected the new command");
    };

    assert_eq!(
        deps,
        Some(vec![
            "web".to_string(),
            "data-jpa".to_string(),
            "".to_string(),
            "h2".to_string()
        ])
    );
}

/// `--maven` conflicts with an explicit `--type`.
#[test]
fn new_maven_conflicts_with_explicit_type() {
    let result = Cli::try_parse_from(expand_aliases(
        ["xspring", "new", "-m", "--type", "gradle-project"]
            .iter()
            .map(OsString::from),
    ));

    assert!(result.is_err());
}

/// The global `-ng` / `--no-git` shorthand still works on `new`.
#[test]
fn new_supports_the_no_git_shorthand() {
    let cli = parse(&["xspring", "new", "-ng", "-o", "out"]);

    assert!(cli.no_git);
    assert!(cli.output.is_some());
    assert!(matches!(
        cli.command,
        Some(xspring::cli::commands::Commands::New { .. })
    ));
}
