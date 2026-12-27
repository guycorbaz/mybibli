//! Story 23-14 — what the published `docker-compose.yml` must keep: the
//! database is reachable from the compose network only, and no password has
//! a value known in advance.

use crate::common::repo::read;

#[test]
fn the_database_is_not_published_and_its_passwords_are_required() {
    let text = read("docker-compose.yml");
    let compose: serde_yaml_ng::Value = serde_yaml_ng::from_str(&text).expect("docker-compose.yml is YAML");
    assert!(compose["services"]["db"].is_mapping());
    assert!(compose["services"]["db"].get("ports").is_none(), "the db service publishes a port");

    let mut seen = 0;
    for name in ["MYSQL_PASSWORD", "MYSQL_ROOT_PASSWORD"] {
        for (at, _) in text.match_indices(&format!("${{{name}")) {
            let rest = &text[at + 2 + name.len()..];
            assert!(rest.starts_with(":?"), "{name} is not required: {}", rest.lines().next().unwrap());
            seen += 1;
        }
    }
    assert_eq!(seen, 3, "DATABASE_URL and the two of the db service");
}

#[test]
fn the_example_env_file_leaves_the_passwords_to_choose() {
    let env = read(".env.example");
    for name in ["MYSQL_PASSWORD", "MYSQL_ROOT_PASSWORD"] {
        assert!(env.lines().any(|l| l == format!("{name}=")), "{name} has a value in .env.example");
    }
}

/// The snippet of the Docker Hub page follows the same two rules.
#[test]
fn the_docker_hub_snippet_has_no_known_password_nor_published_database() {
    let page = read("docs/dockerhub-overview.md");
    let snippet = page.split("```yaml").nth(1).and_then(|s| s.split("```").next()).expect("a compose snippet");
    let compose: serde_yaml_ng::Value = serde_yaml_ng::from_str(snippet).expect("the snippet is YAML");
    let db = &compose["services"]["db"];
    assert!(db.is_mapping() && db.get("ports").is_none());
    for value in [
        &db["environment"]["MARIADB_ROOT_PASSWORD"],
        &db["environment"]["MARIADB_PASSWORD"],
        &compose["services"]["mybibli"]["environment"]["DATABASE_URL"],
    ] {
        assert!(value.as_str().is_some_and(|v| v.contains("PASSWORD:?")), "{value:?}");
    }
}

/// The opt-in for private cover hosts belongs to the E2E stack alone.
#[test]
fn only_the_test_stack_accepts_covers_from_private_addresses() {
    let name = mybibli::services::cover_client::ALLOW_PRIVATE_ENV;
    assert!(read("tests/e2e/docker-compose.test.yml").contains(name));
    for file in ["docker-compose.yml", "docker-compose.dev.yml", "Dockerfile", ".env.example"] {
        assert!(!read(file).contains(name), "{file}");
    }
}
