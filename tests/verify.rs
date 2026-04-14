use rusqlite::Connection;
use std::process::Command;
use std::fs;

#[test]
fn test_schema_formatting() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = "test.db";
    let out_path = "output.sql";

    // Clean up
    let _ = fs::remove_file(db_path);
    let _ = fs::remove_file(out_path);

    let conn = Connection::open(db_path)?;
    conn.execute(
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY, -- Primary user ID
            username TEXT NOT NULL, -- The user's handle
            bio TEXT -- A short biography
        )",
        [],
    )?;
    conn.execute(
        "CREATE TABLE posts (
            id INTEGER PRIMARY KEY, -- Post ID
            user_id INTEGER NOT NULL, -- Link to user
            content TEXT -- The post body
        )",
        [],
    )?;
    conn.execute(
        "CREATE TABLE _sqlx_migrations (
            id INTEGER PRIMARY KEY
        )",
        [],
    )?;

    println!("Building and running the formatter...");
    // We need to ensure the binary is built before running it
    let status = Command::new("cargo")
        .args(["run", "--", db_path, out_path])
        .status()?;

    if !status.success() {
        panic!("Formatter failed to run");
    }

    let output = fs::read_to_string(out_path)?;
    println!("Output SQL:\n{}", output);

    // Basic assertions
    assert!(!output.contains("_sqlx_migrations"), "Output should not contain _sqlx_migrations");
    assert!(output.contains("create table"), "Keywords should be lowercase");
    assert!(output.contains("    id"), "Should use 4 space indentation");
    
    // Check comment alignment (crude check)
    let lines: Vec<&str> = output.lines().collect();
    let mut last_comment_pos = None;
    for line in lines {
        if let Some(pos) = line.find("--") {
            if !line.trim().starts_with("--") {
                if let Some(p) = last_comment_pos {
                    assert_eq!(p, pos, "Comments should be aligned at the same position ({}) in line: {}", p, line);
                } else {
                    last_comment_pos = Some(pos);
                }
            }
        } else if line.trim().is_empty() {
            // Reset for next block
            last_comment_pos = None;
        }
    }

    println!("Verification successful!");
    Ok(())
}
