use clap::{ArgAction, ArgGroup, Subcommand};

#[derive(Subcommand, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum Commands {
    Quick {
        #[arg(short = 'm', long, action = ArgAction::SetTrue)]
        maven: bool,

        #[arg(short = 'e', long, action = ArgAction::SetTrue)]
        extended: bool,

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

    Add {
        #[arg(short = 'd', long, value_delimiter = ',')]
        deps: Option<Vec<String>>,
    },

    #[command(group(
        ArgGroup::new("list_item")
            .required(true)
            .multiple(false)
            .args(["java", "boot", "project_type", "language", "deps"]),
    ))]
    List {
        #[arg(short = 'j', long, action = ArgAction::SetTrue)]
        java: bool,

        #[arg(short = 'b', long, action = ArgAction::SetTrue)]
        boot: bool,

        #[arg(short = 't', long = "type", action = ArgAction::SetTrue)]
        project_type: bool,

        #[arg(short = 'l', long, action = ArgAction::SetTrue)]
        language: bool,

        #[arg(short = 'd', long, action = ArgAction::SetTrue)]
        deps: bool,

        /// Only show dependencies whose id or name contains this text.
        #[arg(short = 's', long, requires = "deps")]
        search: Option<String>,
    },
}
