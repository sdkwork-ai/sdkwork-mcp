use std::env;

/// Return the live-test PostgreSQL URL only when it targets the disposable
/// `sdkwork_ai_test` database. These tests provision an isolated MCP schema,
/// so accepting a production URL would leak a test schema into production.
pub fn live_test_postgres_url(env_name: &str) -> Option<String> {
    let value = env::var(env_name).ok()?;
    let value = value.trim().to_owned();
    if value.is_empty() {
        return None;
    }
    let without_query = value.split(['?', '#']).next().unwrap_or(&value);
    let database = without_query.rsplit('/').next().unwrap_or_default();
    assert_eq!(
        database, "sdkwork_ai_test",
        "{env_name} must target the disposable database sdkwork_ai_test; refusing to create a test schema in {database:?}"
    );
    Some(value)
}
