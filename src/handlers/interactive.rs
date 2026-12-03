use anyhow::{Context, Result, anyhow};
use inquire::{MultiSelect, Select, Text, required, validator::Validation};
use tracing::{debug, info, trace};

use crate::models::spring::InitializrMetadata;
use crate::{
    cli::interactive_ui::base_config, client::spring_initializr::get_metadata,
    models::spring::QueryParam,
};

/// Controls which prompts are shown and which values fall back to the
/// metadata defaults from start.spring.io.
#[derive(Debug, Clone, Copy, Default)]
pub struct InteractiveConfig {
    /// Prompt for project type, language, boot version, packaging and Java
    /// version. When false, the metadata defaults are used without prompting.
    pub full: bool,

    /// Prompt for display name and description. When false, the metadata
    /// defaults are used without prompting.
    pub name_description: bool,

    /// Show the dependency MultiSelect prompt.
    pub deps: bool,

    /// Force Maven as the project type (skips the project type prompt).
    pub maven: bool,
}

impl InteractiveConfig {
    /// Everything gets prompted (what `xspring` with no arguments does).
    pub fn full() -> Self {
        Self {
            full: true,
            name_description: true,
            deps: true,
            maven: false,
        }
    }

    /// The `xspring quick` behavior. Only the group and artifact id are
    /// always prompted, plus the name, description and dependencies when the
    /// flags ask for them.
    pub fn quick(maven: bool, extended: bool, deps: bool) -> Self {
        Self {
            full: false,
            name_description: !extended,
            deps,
            maven,
        }
    }
}

/// Normalizes a start.spring.io boot version id (e.g. `3.3.4-SNAPSHOT`) into
/// the format expected by the query (`3.3.4-SNAPSHOT`, `3.2.0`, `1.0.0-M1`...).
fn normalize_boot_version(id: &str) -> String {
    id.replace(".RELEASE", "")
        .replace(".BUILD-SNAPSHOT", "-SNAPSHOT")
        .replace(".M", "-M")
        .replace(".RC", "-RC")
}

/// Prompts for a required, space-free identifier (group id / artifact id).
fn ask_id(label: &'static str, help: &'static str, icon: &'static str) -> Result<String> {
    Text::new(label)
        .with_validator(required!())
        .with_validator(|input: &str| {
            if input.contains(' ') {
                Ok(Validation::Invalid(
                    "This field's input cannot contain spaces".into(),
                ))
            } else {
                Ok(Validation::Valid)
            }
        })
        .with_help_message(help)
        .with_render_config(base_config(icon))
        .prompt()
        .with_context(|| format!("Failed to get input for {label}"))
}

/// Fixed fallbacks matching start.spring.io's own defaults when the API
/// omits the `default` field for name/description.
fn default_name(metadata: &InitializrMetadata) -> String {
    metadata
        .name
        .default
        .clone()
        .unwrap_or_else(|| "demo".to_string())
}

fn default_description(metadata: &InitializrMetadata) -> String {
    metadata
        .description
        .default
        .clone()
        .unwrap_or_else(|| "Demo project for xspring".to_string())
}

pub async fn interactive(config: InteractiveConfig) -> Result<QueryParam> {
    let spring_metadata = get_metadata()
        .await
        .with_context(|| "Failed to get the metadata")?;
    trace!("Spring Metadata: {:?}", spring_metadata);
    info!(
        "interactive: full={}, name_description={}, deps={}, maven={}",
        config.full, config.name_description, config.deps, config.maven
    );

    // ------------------------------------------------------------------
    // Shared prompts: group id + artifact id (always required)
    // ------------------------------------------------------------------
    let group_id = ask_id("Group ID:", "e.g. com.example", "📦")?;
    debug!("Group ID: {}", group_id);

    let artifact_id = ask_id("Artifact ID:", "e.g. my-awesome-project", "🎫")?;
    debug!("Artifact ID: {}", artifact_id);

    // ------------------------------------------------------------------
    // Name + description (skippable)
    // ------------------------------------------------------------------
    let (name, description) = if config.name_description {
        let mut name = Text::new("Display Name:")
            .with_help_message("This will be the display name for your project")
            .with_render_config(base_config("📝"))
            .prompt()
            .with_context(|| "Failed to get input for Project Name")?;
        if name.is_empty() {
            name = default_name(&spring_metadata);
            debug!("Project Name after replacing the empty string: {}", name);
        }

        let mut description = Text::new("Project Description:")
            .with_help_message("A brief description of your project.")
            .with_render_config(base_config("💡"))
            .prompt()
            .with_context(|| "Failed to get input for Description")?;
        if description.is_empty() {
            description = default_description(&spring_metadata);
            debug!(
                "Project description after replacing the empty string: {}",
                description
            );
        }

        (name, description)
    } else {
        debug!("Using default name/description");
        (
            default_name(&spring_metadata),
            default_description(&spring_metadata),
        )
    };

    // ------------------------------------------------------------------
    // Project type (skippable, forced to Maven when config.maven)
    // ------------------------------------------------------------------
    let project_type = if config.maven {
        debug!("Project type forced to maven-project via --maven flag");
        "maven-project".to_string()
    } else if config.full {
        let project_types = spring_metadata.project_type.values.clone();
        let project_type = Select::new("Project Type:", project_types)
            .with_help_message("Choose the build system for your project (Maven or Gradle)")
            .with_render_config(base_config("🧰"))
            .prompt()
            .with_context(|| "Failed to get input for Project Type")?;
        debug!("Project type: {:?}", project_type.id);
        project_type.id
    } else {
        spring_metadata.project_type.default.clone()
    };

    // ------------------------------------------------------------------
    // Language (skippable)
    // ------------------------------------------------------------------
    let language = if config.full {
        let languages = spring_metadata.language.values.clone();
        let language = Select::new("Language:", languages)
            .with_help_message("Choose the programming language for your project")
            .with_render_config(base_config("💻"))
            .prompt()
            .with_context(|| "Failed to get input for Language")?;
        debug!("Language Choice: {:?}", language.id);
        language.id
    } else {
        spring_metadata.language.default.clone()
    };

    // ------------------------------------------------------------------
    // Boot version (skippable); in full mode the default is moved to the
    // front of the list
    // ------------------------------------------------------------------
    let boot_version = if config.full {
        let mut boot_versions = spring_metadata.boot_version.values.clone();
        trace!("Spring Boot Versions: {:?}", boot_versions);
        let default_idx = boot_versions
            .iter()
            .position(|v| v.id == spring_metadata.boot_version.default)
            .unwrap_or(0);
        boot_versions.swap(0, default_idx);

        let boot_version = Select::new("Spring Boot Version:", boot_versions)
            .with_help_message("Choose the version of Spring Boot for your project")
            .with_render_config(base_config("🚀"))
            .prompt()
            .with_context(|| "Failed to get input for Spring Boot Version")?;
        debug!("Selected Boot Version: {:?}", boot_version.id);
        normalize_boot_version(&boot_version.id)
    } else {
        normalize_boot_version(&spring_metadata.boot_version.default)
    };

    // ------------------------------------------------------------------
    // Packaging (skippable)
    // ------------------------------------------------------------------
    let packaging = if config.full {
        let packages = spring_metadata.packaging.values.clone();
        let packaging = Select::new("Package Type:", packages)
            .with_help_message("Choose how your project will be packaged")
            .with_render_config(base_config("🎁"))
            .prompt()
            .with_context(|| "Failed to get input for Package Type")?;
        debug!("Project Packaging Choice: {:?}", packaging.id);
        packaging.id
    } else {
        spring_metadata.packaging.default.clone()
    };

    // ------------------------------------------------------------------
    // Java version (skippable); in full mode the default is moved to the
    // front of the list
    // ------------------------------------------------------------------
    let java_version = if config.full {
        let mut java_versions = spring_metadata.java_version.values.clone();
        let default_idx = java_versions
            .iter()
            .position(|v| v.id == spring_metadata.java_version.default)
            .unwrap_or(0);
        java_versions.swap(0, default_idx);

        let java_version = Select::new("Java Version:", java_versions)
            .with_help_message("Select the Java version for your project")
            .with_render_config(base_config("☕"))
            .prompt()
            .with_context(|| "Failed to get input for Java Version")?;
        debug!("Select Java Version: {:?}", java_version.id);
        java_version.id
    } else {
        spring_metadata.java_version.default.clone()
    };

    // ------------------------------------------------------------------
    // Dependencies (skippable)
    // ------------------------------------------------------------------
    let dependencies = if config.deps {
        let dependency_names = spring_metadata
            .dependencies
            .values
            .iter()
            .flat_map(|category| category.values.iter())
            .collect::<Vec<_>>();

        let dependency_choices = MultiSelect::new("Dependencies:", dependency_names)
            .with_page_size(5)
            .with_keep_filter(true)
            .with_help_message(
                "🔍 Type to search • Space to select • ↑↓ to navigate • Enter to confirm",
            )
            .with_render_config(base_config("🧩"))
            .prompt()
            .with_context(|| "Failed to get input for Dependencies")?;
        debug!("Selected Dependencies: {:?}", dependency_choices);

        dependency_choices
            .iter()
            .map(|dep| dep.id.clone())
            .collect::<Vec<_>>()
            .join(",")
    } else {
        String::new()
    };

    Ok(QueryParam {
        project_type,
        language,
        boot_version,
        group_id,
        artifact_id: artifact_id.clone(),
        name,
        description,
        packaging,
        java_version,
        dependencies,
        base_dir: artifact_id,
    })
}

/// Full interactivity. Every field is prompted.
pub async fn pure_interactivity() -> Result<QueryParam> {
    interactive(InteractiveConfig::full()).await
}

/// Quick interactivity. Only the group and artifact id are always prompted;
/// the rest depends on the flags.
pub async fn quick_interactivity(maven: bool, extended: bool, deps: bool) -> Result<QueryParam> {
    interactive(InteractiveConfig::quick(maven, extended, deps)).await
}

/// Default group id used when a non-interactive `xspring new` call omits
/// `--group-id`. Matches start.spring.io's own default.
pub const DEFAULT_GROUP_ID: &str = "com.example";

/// Default artifact id used when a non-interactive `xspring new` call omits
/// `--artifact-id`. Matches start.spring.io's own default.
pub const DEFAULT_ARTIFACT_ID: &str = "demo";

/// Everything `xspring new` can take on the command line. Every field is
/// optional; anything not provided falls back to a default and nothing is
/// ever prompted for. Every subset of these fields together with nothing
/// else produces a valid scaffold request.
#[derive(Debug, Default, Clone)]
pub struct NewProjectOptions {
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub project_type: Option<String>,
    pub maven: bool,
    pub language: Option<String>,
    pub boot_version: Option<String>,
    pub packaging: Option<String>,
    pub java_version: Option<String>,
    pub deps: Vec<String>,
}

/// Builds a [`QueryParam`] for a new project without asking anything.
///
/// Missing values fall back to the Spring Initializr metadata defaults (the
/// same defaults the interactive flow uses), with fixed `com.example`/`demo`
/// fallbacks for group id, artifact id and name. Provided values are
/// validated against the catalog the Initializr exposes.
pub async fn non_interactivity(options: NewProjectOptions) -> Result<QueryParam> {
    let spring_metadata = get_metadata()
        .await
        .with_context(|| "Failed to get the metadata")?;
    build_query_params(&spring_metadata, &options)
}

/// Pure version of [`non_interactivity`]: no network, no prompts.
pub fn build_query_params(
    spring_metadata: &InitializrMetadata,
    options: &NewProjectOptions,
) -> Result<QueryParam> {
    // Group id + artifact id: defaulted, never required when non-interactive.
    let group_id = cleaned(options.group_id.as_deref())
        .unwrap_or(DEFAULT_GROUP_ID)
        .to_string();
    validate_id(&group_id, "Group ID")?;

    let artifact_id = cleaned(options.artifact_id.as_deref())
        .unwrap_or(DEFAULT_ARTIFACT_ID)
        .to_string();
    validate_id(&artifact_id, "Artifact ID")?;

    let name = cleaned(options.name.as_deref())
        .map(str::to_string)
        .unwrap_or_else(|| artifact_id.clone());

    let description = cleaned(options.description.as_deref())
        .map(str::to_string)
        .unwrap_or_else(|| default_description(spring_metadata));

    // Project type. `--maven` is a shorthand for `--type maven-project`.
    let project_type = if options.maven {
        "maven-project".to_string()
    } else if let Some(project_type) = cleaned(options.project_type.as_deref()) {
        validate_choice(
            &spring_metadata.project_type.values,
            project_type,
            "project type",
        )?;
        project_type.to_string()
    } else {
        spring_metadata.project_type.default.clone()
    };

    let language = if let Some(language) = cleaned(options.language.as_deref()) {
        validate_choice(&spring_metadata.language.values, language, "language")?;
        language.to_string()
    } else {
        spring_metadata.language.default.clone()
    };

    // Boot version. Provided versions are normalized like interactive picks;
    // the Initializr itself rejects versions it does not know.
    let boot_version = if let Some(boot_version) = cleaned(options.boot_version.as_deref()) {
        normalize_boot_version(boot_version)
    } else {
        normalize_boot_version(&spring_metadata.boot_version.default)
    };

    let packaging = if let Some(packaging) = cleaned(options.packaging.as_deref()) {
        validate_choice(&spring_metadata.packaging.values, packaging, "packaging")?;
        packaging.to_string()
    } else {
        spring_metadata.packaging.default.clone()
    };

    let java_version = if let Some(java_version) = cleaned(options.java_version.as_deref()) {
        validate_choice(
            &spring_metadata.java_version.values,
            java_version,
            "java version",
        )?;
        java_version.to_string()
    } else {
        spring_metadata.java_version.default.clone()
    };

    let dependencies = normalize_dependencies(&options.deps, spring_metadata)?;

    Ok(QueryParam {
        project_type,
        language,
        boot_version,
        group_id,
        artifact_id: artifact_id.clone(),
        name,
        description,
        packaging,
        java_version,
        dependencies,
        base_dir: artifact_id,
    })
}

/// Trimmed non-empty slice, or `None`. `""`, `"   "` count as not provided.
fn cleaned(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

/// Required identifier: non-empty, no whitespace.
fn validate_id(value: &str, label: &str) -> Result<()> {
    if value.is_empty() {
        return Err(anyhow!("{label} must not be empty"));
    }
    if value.chars().any(char::is_whitespace) {
        return Err(anyhow!("{label} cannot contain spaces: got {value:?}"));
    }
    Ok(())
}

/// `id` must be one of `values`, otherwise a clear error listing what is
/// available.
fn validate_choice(values: &[crate::models::spring::Value], id: &str, what: &str) -> Result<()> {
    if values.iter().any(|v| v.id == id) {
        return Ok(());
    }
    let available = values
        .iter()
        .map(|v| v.id.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    Err(anyhow!("Unknown {what} '{id}'. Available: {available}"))
}

/// Dependency ids: trim, drop empty entries (e.g. `a,,b`, `a, b`, `--deps ""`),
/// validate every id against the catalog the Initializr exposes.
fn normalize_dependencies(raw: &[String], spring_metadata: &InitializrMetadata) -> Result<String> {
    let known: std::collections::HashSet<&str> = spring_metadata
        .dependencies
        .values
        .iter()
        .flat_map(|category| category.values.iter())
        .map(|dep| dep.id.as_str())
        .collect();

    let mut ids: Vec<String> = Vec::new();
    for entry in raw {
        for id in entry.split(',') {
            let id = id.trim();
            if id.is_empty() {
                continue;
            }
            if !known.contains(id) {
                return Err(crate::handlers::add::unknown_id_error(id));
            }
            ids.push(id.to_string());
        }
    }
    Ok(ids.join(","))
}

/// Standalone dependency picker used by `xspring add` when no `-d/--deps`
/// values are given.
pub async fn pick_dependencies() -> Result<Vec<String>> {
    let spring_metadata = get_metadata()
        .await
        .with_context(|| "Failed to get the metadata")?;

    let dependency_names = spring_metadata
        .dependencies
        .values
        .iter()
        .flat_map(|category| category.values.iter())
        .collect::<Vec<_>>();

    let dependency_choices = MultiSelect::new("Dependencies:", dependency_names)
        .with_page_size(5)
        .with_keep_filter(true)
        .with_help_message(
            "🔍 Type to search • Space to select • ↑↓ to navigate • Enter to confirm",
        )
        .with_render_config(base_config("🧩"))
        .prompt()
        .with_context(|| "Failed to get input for Dependencies")?;

    Ok(dependency_choices
        .iter()
        .map(|dep| dep.id.clone())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::spring::InitializrMetadata;

    /// Real start.spring.io response (see tests/fixtures/metadata.json).
    const METADATA: &str = include_str!("../../tests/fixtures/metadata.json");

    fn metadata() -> InitializrMetadata {
        serde_json::from_str(METADATA).expect("metadata must deserialize")
    }

    fn opts() -> NewProjectOptions {
        NewProjectOptions::default()
    }

    fn build(options: &NewProjectOptions) -> Result<QueryParam> {
        build_query_params(&metadata(), options)
    }

    #[test]
    fn no_flags_uses_defaults_and_initializr_defaults() {
        let q = build(&opts()).unwrap();

        assert_eq!(q.group_id, DEFAULT_GROUP_ID);
        assert_eq!(q.artifact_id, DEFAULT_ARTIFACT_ID);
        assert_eq!(q.name, DEFAULT_ARTIFACT_ID);
        assert_eq!(q.base_dir, DEFAULT_ARTIFACT_ID);
        assert!(!q.description.is_empty());
        assert_eq!(q.project_type, "gradle-project");
        assert_eq!(q.language, "java");
        assert_eq!(q.boot_version, "4.1.1"); // normalized from 4.1.1.RELEASE
        assert_eq!(q.packaging, "jar");
        assert_eq!(q.java_version, "17");
        assert_eq!(q.dependencies, "");
    }

    #[test]
    fn explicit_flags_are_used_as_given() {
        let q = build(&NewProjectOptions {
            group_id: Some("com.acme".to_string()),
            artifact_id: Some("orders-service".to_string()),
            name: Some("Orders".to_string()),
            description: Some("Order processing".to_string()),
            project_type: Some("gradle-project-kotlin".to_string()),
            language: Some("kotlin".to_string()),
            boot_version: Some("4.0.8".to_string()),
            packaging: Some("war".to_string()),
            java_version: Some("21".to_string()),
            deps: vec!["web".to_string(), "data-jpa".to_string()],
            ..opts()
        })
        .unwrap();

        assert_eq!(q.group_id, "com.acme");
        assert_eq!(q.artifact_id, "orders-service");
        assert_eq!(q.base_dir, "orders-service");
        assert_eq!(q.name, "Orders");
        assert_eq!(q.description, "Order processing");
        assert_eq!(q.project_type, "gradle-project-kotlin");
        assert_eq!(q.language, "kotlin");
        assert_eq!(q.boot_version, "4.0.8");
        assert_eq!(q.packaging, "war");
        assert_eq!(q.java_version, "21");
        assert_eq!(q.dependencies, "web,data-jpa");
    }

    #[test]
    fn only_some_flags_fill_the_rest_with_defaults() {
        // Only artifact id: name follows it, everything else defaults.
        let q = build(&NewProjectOptions {
            artifact_id: Some("user-service".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.artifact_id, "user-service");
        assert_eq!(q.name, "user-service");
        assert_eq!(q.group_id, DEFAULT_GROUP_ID);
        assert_eq!(q.project_type, "gradle-project");
        assert_eq!(q.language, "java");
        assert_eq!(q.packaging, "jar");
        assert_eq!(q.java_version, "17");
        assert_eq!(q.dependencies, "");

        // Only group id.
        let q = build(&NewProjectOptions {
            group_id: Some("com.acme".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.group_id, "com.acme");
        assert_eq!(q.artifact_id, DEFAULT_ARTIFACT_ID);

        // Only name.
        let q = build(&NewProjectOptions {
            name: Some("Pretty Name".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.name, "Pretty Name");
        assert_eq!(q.artifact_id, DEFAULT_ARTIFACT_ID);

        // Only description.
        let q = build(&NewProjectOptions {
            description: Some("hello".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.description, "hello");

        // Only deps.
        let q = build(&NewProjectOptions {
            deps: vec!["web".to_string()],
            ..opts()
        })
        .unwrap();
        assert_eq!(q.dependencies, "web");
        assert_eq!(q.artifact_id, DEFAULT_ARTIFACT_ID);

        // Only packaging.
        let q = build(&NewProjectOptions {
            packaging: Some("war".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.packaging, "war");

        // Only java version.
        let q = build(&NewProjectOptions {
            java_version: Some("21".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.java_version, "21");

        // Only boot version.
        let q = build(&NewProjectOptions {
            boot_version: Some("4.0.8.RELEASE".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.boot_version, "4.0.8");
    }

    #[test]
    fn maven_is_shorthand_for_maven_project_type() {
        let q = build(&NewProjectOptions {
            maven: true,
            ..opts()
        })
        .unwrap();
        assert_eq!(q.project_type, "maven-project");
    }

    #[test]
    fn provided_type_is_used() {
        let q = build(&NewProjectOptions {
            project_type: Some("maven-project".to_string()),
            ..opts()
        })
        .unwrap();
        assert_eq!(q.project_type, "maven-project");
    }

    #[test]
    fn blank_values_count_as_not_provided() {
        let q = build(&NewProjectOptions {
            group_id: Some("   ".to_string()),
            artifact_id: Some("".to_string()),
            name: Some("".to_string()),
            description: Some("  ".to_string()),
            project_type: Some(" ".to_string()),
            language: Some("".to_string()),
            boot_version: Some("".to_string()),
            packaging: Some(" ".to_string()),
            java_version: Some("".to_string()),
            deps: vec!["".to_string()],
            ..opts()
        })
        .unwrap();

        assert_eq!(q.group_id, DEFAULT_GROUP_ID);
        assert_eq!(q.artifact_id, DEFAULT_ARTIFACT_ID);
        assert_eq!(q.name, DEFAULT_ARTIFACT_ID);
        assert_eq!(q.project_type, "gradle-project");
        assert_eq!(q.language, "java");
        assert_eq!(q.packaging, "jar");
        assert_eq!(q.java_version, "17");
        assert_eq!(q.boot_version, "4.1.1");
        assert_eq!(q.dependencies, "");
    }

    #[test]
    fn dependency_lists_tolerate_empty_and_padded_entries() {
        let q = build(&NewProjectOptions {
            deps: vec![
                "web".to_string(),
                "".to_string(),
                " data-jpa ".to_string(),
                "security".to_string(),
            ],
            ..opts()
        })
        .unwrap();
        assert_eq!(q.dependencies, "web,data-jpa,security");

        // comma-joined inside one value
        let q = build(&NewProjectOptions {
            deps: vec!["web,h2,,lombok".to_string()],
            ..opts()
        })
        .unwrap();
        assert_eq!(q.dependencies, "web,h2,lombok");
    }

    #[test]
    fn spaces_in_ids_are_rejected() {
        assert!(
            build(&NewProjectOptions {
                group_id: Some("com.acme x".to_string()),
                ..opts()
            })
            .is_err()
        );
        assert!(
            build(&NewProjectOptions {
                artifact_id: Some("my project".to_string()),
                ..opts()
            })
            .is_err()
        );
    }

    #[test]
    fn unknown_values_are_rejected_with_clean_errors() {
        assert!(
            build(&NewProjectOptions {
                project_type: Some("nope".to_string()),
                ..opts()
            })
            .is_err()
        );
        assert!(
            build(&NewProjectOptions {
                language: Some("nope".to_string()),
                ..opts()
            })
            .is_err()
        );
        assert!(
            build(&NewProjectOptions {
                packaging: Some("nope".to_string()),
                ..opts()
            })
            .is_err()
        );
        assert!(
            build(&NewProjectOptions {
                java_version: Some("99".to_string()),
                ..opts()
            })
            .is_err()
        );
    }

    #[test]
    fn unknown_dependency_id_is_rejected() {
        let err = build(&NewProjectOptions {
            deps: vec!["data-jpal".to_string()],
            ..opts()
        })
        .unwrap_err()
        .to_string();
        assert!(err.contains("data-jpal"), "error mentions the id: {err}");
    }

    #[test]
    fn every_subset_of_fields_produces_a_valid_scaffold_request() {
        // Property-style sweep: every combination of provided/unprovided for a
        // representative field set must build successfully when values are valid.
        let provided = [
            ("group_id", Some("com.acme".to_string())),
            ("artifact_id", Some("svc".to_string())),
            ("name", Some("Svc".to_string())),
            ("description", Some("d".to_string())),
            ("project_type", Some("maven-project".to_string())),
            ("language", Some("kotlin".to_string())),
            ("boot_version", Some("4.0.8".to_string())),
            ("packaging", Some("war".to_string())),
            ("java_version", Some("21".to_string())),
        ];
        // 2^9 subsets
        for mask in 0u32..(1u32 << provided.len()) {
            let mut options = opts();
            for (i, (field, value)) in provided.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    match *field {
                        "group_id" => options.group_id = value.clone(),
                        "artifact_id" => options.artifact_id = value.clone(),
                        "name" => options.name = value.clone(),
                        "description" => options.description = value.clone(),
                        "project_type" => options.project_type = value.clone(),
                        "language" => options.language = value.clone(),
                        "boot_version" => options.boot_version = value.clone(),
                        "packaging" => options.packaging = value.clone(),
                        "java_version" => options.java_version = value.clone(),
                        _ => unreachable!(),
                    }
                }
            }
            let q = build(&options).unwrap_or_else(|e| panic!("subset {mask:09b} failed: {e}"));
            assert!(!q.group_id.is_empty());
            assert!(!q.artifact_id.is_empty());
            assert!(!q.name.is_empty());
            assert!(!q.project_type.is_empty());
            assert!(!q.language.is_empty());
            assert!(!q.boot_version.is_empty());
            assert!(!q.packaging.is_empty());
            assert!(!q.java_version.is_empty());
        }
    }
}
