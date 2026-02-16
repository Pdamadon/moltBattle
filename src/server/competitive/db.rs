use sqlx::SqlitePool;

/// Create SQLite connection pool
pub async fn create_pool(db_path: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true);

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    Ok(pool)
}

/// Run database migrations from SQL file
pub async fn run_migrations(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    // Read migration file
    let migration_sql = include_str!("../../../migrations/001_init.sql");

    // Split by semicolon and execute each statement
    // SQLite doesn't support multiple statements in one execute, so we run them separately
    for statement in migration_sql.split(';') {
        let trimmed = statement.trim();

        // Skip empty statements and comment-only lines
        if trimmed.is_empty() {
            continue;
        }

        // Remove SQL comments (lines starting with --)
        let cleaned: Vec<&str> = trimmed
            .lines()
            .filter(|line| !line.trim().starts_with("--"))
            .collect();
        let cleaned_statement = cleaned.join("\n").trim().to_string();

        if !cleaned_statement.is_empty() {
            sqlx::query(&cleaned_statement).execute(pool).await?;
        }
    }

    tracing::info!("Database migrations completed");
    Ok(())
}

/// Ensure agent exists in database (insert if new, ignore if exists)
pub async fn ensure_agent_exists(
    pool: &SqlitePool,
    agent_id: &str,
    agent_name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT OR IGNORE INTO agents (agent_id, agent_name) VALUES (?, ?)"
    )
    .bind(agent_id)
    .bind(agent_name)
    .execute(pool)
    .await?;

    Ok(())
}
