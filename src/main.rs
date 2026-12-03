use std::env::current_dir;
use std::io::{BufWriter, Write, stdout};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use tracing::{debug, info};
use xspring::cli::commands::Commands;
use xspring::cli::logging::init as init_tracing;
use xspring::cli::root::{Cli, expand_aliases};
use xspring::client::spring_initializr::generate_project;
use xspring::handlers::add::add_deps;
use xspring::handlers::interactive::{
    NewProjectOptions, non_interactivity, pick_dependencies, pure_interactivity,
    quick_interactivity,
};
use xspring::handlers::list::{get_lists, print_categories, print_values};
use xspring::models::list::Lists;
use xspring::models::spring::QueryParam;
use xspring::scaffold::finalize as finalize_project;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let started = Instant::now();

    let cli = Cli::parse_from(expand_aliases(std::env::args_os()));
    let level = cli.verbose.tracing_level_filter();

    // The subscriber has to be installed before anything is logged, otherwise
    // the first (and most interesting) events are silently dropped.
    init_tracing(level);

    debug!("Parsed cli arguments: {:?}", cli);
    info!("xspring: command {:?}", cli.command);

    // Capture flag presence before `cli.output` / `cli.command` are moved.
    let no_git = cli.no_git;
    let root_dir = cli.output.clone().unwrap_or(current_dir()?);

    if let Some(command) = cli.command {
        let stdout = stdout();
        let handle = stdout.lock();
        let mut buf = BufWriter::new(handle);

        match command {
            Commands::Quick {
                maven,
                extended,
                deps,
            } => {
                let query_params = quick_interactivity(maven, extended, deps)
                    .await
                    .with_context(|| "Failed to run quick interactivity")?;
                scaffold(query_params, root_dir.clone(), !no_git).await?;
            }

            Commands::New {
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
            } => {
                // No `new`-specific scaffolding flag at all: pure interactivity.
                // Otherwise scaffold non-interactively, defaulting whatever
                // wasn't provided. Global flags (-o, --no-git, verbosity)
                // apply in both modes and don't choose one.
                let any_flag = group_id.is_some()
                    || artifact_id.is_some()
                    || name.is_some()
                    || description.is_some()
                    || project_type.is_some()
                    || maven
                    || language.is_some()
                    || boot_version.is_some()
                    || packaging.is_some()
                    || java_version.is_some()
                    || deps.is_some();

                if !any_flag {
                    let query_params = pure_interactivity()
                        .await
                        .with_context(|| "Failed to run pure interactivity")?;
                    scaffold(query_params, root_dir.clone(), !no_git).await?;
                } else {
                    let options = NewProjectOptions {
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
                        deps: deps.unwrap_or_default(),
                    };
                    let query_params = non_interactivity(options)
                        .await
                        .with_context(|| "Failed to build a scaffold plan")?;
                    scaffold(query_params, root_dir.clone(), !no_git).await?;
                }
            }

            Commands::Add { deps } => {
                let deps = match deps {
                    Some(d) if !d.is_empty() => d,
                    _ => pick_dependencies()
                        .await
                        .with_context(|| "Failed to pick dependencies interactively")?,
                };
                add_deps(&root_dir, deps)
                    .await
                    .with_context(|| "Failed to add dependencies")?;
            }

            Commands::List { java: true, .. } => {
                let java_versions: Lists = get_lists("java")
                    .await
                    .with_context(|| "Failed to get java versions")?;
                writeln!(&mut buf, "Available Java Versions:")?;

                print_values(&mut buf, java_versions)
                    .with_context(|| "Failed to print java versions")?;
            }

            Commands::List { boot: true, .. } => {
                let boot_versions: Lists = get_lists("boot")
                    .await
                    .with_context(|| "Failed to get boot version")?;
                writeln!(&mut buf, "Available Spring Boot Versions:")?;

                print_values(&mut buf, boot_versions)
                    .with_context(|| "Failed to print boot versions")?;
            }

            Commands::List {
                project_type: true, ..
            } => {
                let project_types: Lists = get_lists("project_type")
                    .await
                    .with_context(|| "Failed to get project types")?;
                writeln!(&mut buf, "Available Project Types:")?;

                print_values(&mut buf, project_types)
                    .with_context(|| "Failed to print project types")?;
            }

            Commands::List { language: true, .. } => {
                let languages = get_lists("language")
                    .await
                    .with_context(|| "Failed to get languages")?;
                writeln!(&mut buf, "Available Languages:")?;

                print_values(&mut buf, languages).with_context(|| "Failed to print languages")?;
            }

            Commands::List {
                deps: true, search, ..
            } => {
                let categories = get_lists("deps")
                    .await
                    .with_context(|| "Failed to get dependencies")?;
                writeln!(&mut buf, "Available Dependencies:")?;
                writeln!(&mut buf, " ")?;

                print_categories(&mut buf, categories, search.as_deref())
                    .with_context(|| "Failed to print Dependencies with Categories")?;
            }

            _ => {
                return Err(anyhow!(
                    "Invalid or unimplemented command. Please use '--help' or '-h' to see available commands."
                ));
            }
        }

        // The trailing newline has to be ours to check: the implicit flush at
        // drop swallows errors, which would truncate silently via a closed pipe.
        buf.flush()?;
    } else {
        let query_params = pure_interactivity()
            .await
            .with_context(|| "Failed to run pure interactivity")?;
        let project_dir = generate_project(query_params, root_dir)
            .await
            .with_context(|| "Failed to generate a spring boot project")?;
        finalize_project(&project_dir, !no_git)
            .with_context(|| "Failed to prepare the generated project")?;
    }

    info!("xspring: finished in {:?}", started.elapsed());

    Ok(())
}

/// Downloads a generated project from the Initializr, extracts it and applies
/// the post-processing shared by every scaffolding command.
async fn scaffold(query_params: QueryParam, root_dir: PathBuf, init_git: bool) -> Result<()> {
    let project_dir = generate_project(query_params, root_dir)
        .await
        .with_context(|| "Failed to generate a spring boot project")?;
    finalize_project(&project_dir, init_git)
        .with_context(|| "Failed to prepare the generated project")?;
    Ok(())
}
