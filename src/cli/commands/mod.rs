use clap::{ArgAction, ArgGroup, Subcommand};

#[derive(Subcommand, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum Commands {
    /// Scaffold a new Spring Boot project with Initializr defaults.
    ///
    /// Always prompts for group id and artifact id. By default also prompts
    /// for display name and description; `-e`/`--extended` skips those.
    /// `-d`/`--deps` adds the dependency picker. `-m`/`--maven` uses Maven
    /// instead of the Initializr project type default. Everything else uses
    /// Initializr metadata defaults.
    Quick {
        /// Use `maven-project`.
        #[arg(short = 'm', long, action = ArgAction::SetTrue)]
        maven: bool,

        /// Skip the display name and description prompts.
        #[arg(short = 'e', long, action = ArgAction::SetTrue)]
        extended: bool,

        /// Add the dependency picker.
        #[arg(short = 'd', long, action = ArgAction::SetTrue)]
        deps: bool,
    },

    /// Scaffold a new Spring Boot project.
    ///
    /// With no `new`-specific scaffolding flag, `new` falls back to pure
    /// interactivity: every field is prompted for. With any scaffolding flag,
    /// nothing is prompted for; fields that are not provided fall back to
    /// sensible defaults (the Spring Initializr metadata defaults, or
    /// `com.example`/`demo`), so partial flag sets are always valid. Safe for
    /// agents and non-interactive workflows. The global `-o`, `--no-git` and
    /// verbosity flags apply in both modes and don't choose one.
    New {
        /// Group id, e.g. com.example. Defaults to "com.example".
        #[arg(short = 'g', long)]
        group_id: Option<String>,

        /// Artifact id, e.g. my-awesome-project. Defaults to "demo".
        #[arg(short = 'a', long)]
        artifact_id: Option<String>,

        /// Display name. Defaults to the artifact id.
        #[arg(short = 'n', long)]
        name: Option<String>,

        /// Project description. Defaults to the Spring Initializr default.
        #[arg(long)]
        description: Option<String>,

        /// Project type, e.g. maven-project, gradle-project,
        /// gradle-project-kotlin. Defaults to the Spring Initializr default.
        /// See `xspring list --type`.
        #[arg(short = 't', long = "type", conflicts_with = "maven")]
        project_type: Option<String>,

        /// Shorthand for `--type maven-project`.
        #[arg(short = 'm', long, action = ArgAction::SetTrue)]
        maven: bool,

        /// Language, e.g. java, kotlin, groovy. Defaults to the Spring
        /// Initializr default. See `xspring list --language`.
        #[arg(short = 'l', long)]
        language: Option<String>,

        /// Spring Boot version, e.g. 4.1.1. Defaults to the Spring Initializr
        /// default. See `xspring list --boot`.
        #[arg(short = 'b', long)]
        boot_version: Option<String>,

        /// Packaging, e.g. jar, war. Defaults to the Spring Initializr
        /// default.
        #[arg(long)]
        packaging: Option<String>,

        /// Java version, e.g. 17, 21, 25. Defaults to the Spring Initializr
        /// default. See `xspring list --java`.
        #[arg(short = 'j', long)]
        java_version: Option<String>,

        /// Comma-separated dependency ids, e.g. web,data-jpa,security.
        /// See `xspring list --deps`.
        #[arg(short = 'd', long, value_delimiter = ',')]
        deps: Option<Vec<String>>,
    },

    /// Add dependencies to an existing Maven or Gradle project.
    ///
    /// Finds the build file in the target directory, checking `pom.xml`
    /// first, then `build.gradle.kts`, then `build.gradle`. Adds to the
    /// dependencies block and leaves everything else in the file alone.
    /// Dependencies already present are skipped. Without `-d`/`--deps`,
    /// pick from the catalog interactively. Unknown ids are rejected before
    /// anything is written.
    Add {
        /// Comma-separated dependency ids, e.g. web,data-jpa. Without this,
        /// pick from the catalog interactively. See `xspring list --deps`.
        #[arg(short = 'd', long, value_delimiter = ',')]
        deps: Option<Vec<String>>,
    },

    #[command(group(
        ArgGroup::new("list_item")
            .required(true)
            .multiple(false)
            .args(["java", "boot", "project_type", "language", "deps"]),
    ))]
    /// Print available values from the Spring Initializr catalog.
    ///
    /// Choose exactly one of `-j`/`--java`, `-b`/`--boot`,
    /// `-t`/`--type`, `-l`/`--language`, `-d`/`--deps`.
    /// `-s`/`--search` filters the dependency list and requires `-d`.
    List {
        /// List available Java versions.
        #[arg(short = 'j', long, action = ArgAction::SetTrue)]
        java: bool,

        /// List available Spring Boot versions.
        #[arg(short = 'b', long, action = ArgAction::SetTrue)]
        boot: bool,

        /// List available project types.
        #[arg(short = 't', long = "type", action = ArgAction::SetTrue)]
        project_type: bool,

        /// List available languages.
        #[arg(short = 'l', long, action = ArgAction::SetTrue)]
        language: bool,

        /// List available dependencies, grouped by category.
        #[arg(short = 'd', long, action = ArgAction::SetTrue)]
        deps: bool,

        /// Only show dependencies whose id or name contains this text.
        #[arg(short = 's', long, requires = "deps")]
        search: Option<String>,
    },
}
