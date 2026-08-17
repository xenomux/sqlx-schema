use anyhow::{Context, Result};
use clap::Parser;
use rusqlite::Connection;
use sqlformat::{format, FormatOptions, Indent, QueryParams};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Input SQLite database file
    db_file: PathBuf,

    /// Output file path for the formatted schema
    out_file: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let conn = Connection::open(&args.db_file)
        .with_context(|| format!("Failed to open database: {:?}", args.db_file))?;

    let mut stmt = conn.prepare(
        "SELECT sql FROM sqlite_schema 
         WHERE type IN ('table', 'index', 'trigger', 'view') 
         AND name != '_sqlx_migrations' 
         AND sql IS NOT NULL 
         ORDER BY 
            CASE type 
                WHEN 'table' THEN 0 
                WHEN 'view' THEN 1 
                WHEN 'trigger' THEN 2 
                WHEN 'index' THEN 3 
                ELSE 4 
            END ASC, 
            name ASC",
    )?;

    let schema_sqls: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let mut final_output = String::new();

    for raw_sql in schema_sqls {
        let formatted = format_statement(&raw_sql);
        final_output.push_str(&formatted);
        final_output.push_str("\n\n");
    }

    let mut out = File::create(&args.out_file)
        .with_context(|| format!("Failed to create output file: {:?}", args.out_file))?;
    out.write_all(final_output.trim_end().as_bytes())?;
    out.write_all(b"\n")?;

    Ok(())
}

fn format_statement(sql: &str) -> String {
    let options = FormatOptions {
        indent: Indent::Spaces(4),
        uppercase: Some(false),
        lines_between_queries: 1,
        ..Default::default()
    };

    let formatted = format(sql, &QueryParams::None, &options);
    let type_aligned = if formatted.to_lowercase().starts_with("create table") {
        align_column_types(&formatted)
    } else {
        formatted
    };
    align_comments(&type_aligned)
}

fn align_column_types(sql: &str) -> String {
    let lines: Vec<&str> = sql.lines().collect();
    let mut line_parts = Vec::new();
    let mut max_name_len = 0;

    for line in &lines {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let first_word = trimmed
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_table_constraint = matches!(
            first_word.as_str(),
            "check" | "constraint" | "foreign" | "primary" | "unique"
        );

        // Only align columns at the first indentation level. Nested expressions in
        // table constraints should retain the indentation produced by sqlformat.
        if indent == 4
            && !trimmed.starts_with("--")
            && !trimmed.starts_with(')')
            && !is_table_constraint
        {
            let code_part = line.split("--").next().unwrap_or("");
            let parts: Vec<&str> = code_part.split_whitespace().collect();
            if parts.len() >= 2 {
                let name = parts[0];
                if name.len() > max_name_len {
                    max_name_len = name.len();
                }
                line_parts.push(Some(parts));
                continue;
            }
        }
        line_parts.push(None);
    }

    if max_name_len == 0 {
        return sql.to_string();
    }

    let mut result = String::new();
    for (i, parts) in line_parts.into_iter().enumerate() {
        if let Some(p) = parts {
            let name = p[0];
            let rest = p[1..].join(" ");
            let padding = " ".repeat(max_name_len - name.len() + 1);
            result.push_str("    ");
            result.push_str(name);
            result.push_str(&padding);
            result.push_str(&rest);
            
            // Re-attach original comment if any (align_comments will handle its alignment later)
            if let Some(pos) = lines[i].find("--") {
                result.push_str(" ");
                result.push_str(&lines[i][pos..]);
            }
        } else {
            result.push_str(lines[i]);
        }
        result.push('\n');
    }
    result.trim_end().to_string()
}

fn align_comments(sql: &str) -> String {
    let lines: Vec<&str> = sql.lines().collect();
    let mut comment_info = Vec::new();
    let mut max_width = 0;

    for line in &lines {
        if let Some(pos) = line.find("--") {
            let prefix = &line[..pos];
            if !prefix.trim().is_empty() {
                // Inline comment
                let code_part = prefix.trim_end().to_lowercase();
                let width = code_part.len();
                if width > max_width {
                    max_width = width;
                }
                comment_info.push(Some((code_part, line[pos..].to_string())));
            } else {
                // Comment-only line
                comment_info.push(None);
            }
        } else {
            // Code-only line
            comment_info.push(Some((line.to_lowercase(), String::new())));
        }
    }

    if max_width == 0 {
        let mut result = String::new();
        for line in lines {
            if line.trim().starts_with("--") {
                result.push_str(line);
            } else {
                result.push_str(&line.to_lowercase());
            }
            result.push('\n');
        }
        return result.trim_end().to_string();
    }

    let mut result = String::new();
    for (i, info) in comment_info.into_iter().enumerate() {
        if let Some((code, comment)) = info {
            if !comment.is_empty() {
                let padding = " ".repeat(max_width - code.len() + 1);
                result.push_str(&code);
                result.push_str(&padding);
                result.push_str(&comment);
            } else {
                result.push_str(&code);
            }
        } else {
            result.push_str(lines[i]);
        }
        result.push('\n');
    }

    result.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::fs;

    #[test]
    fn preserves_check_constraint_indentation() {
        let sql = "CREATE TABLE metrics (
            pipeline_id INTEGER,
            transform_position INTEGER,
            CHECK (
                (
                    pipeline_id IS NULL
                    AND transform_position IS NULL
                )
                OR (
                    pipeline_id IS NOT NULL
                    AND transform_position IS NOT NULL
                    AND transform_position >= 0
                )
            )
        )";

        let formatted = format_statement(sql);

        assert!(formatted.contains(
            r#"    check (
        (
            pipeline_id is null
            and transform_position is null
        )
        or (
            pipeline_id is not null
            and transform_position is not null
            and transform_position >= 0
        )
    )"#
        ));
    }

    #[test]
    fn test_schema_formatting() -> Result<(), Box<dyn std::error::Error>> {
        let db_path = "test_internal.db";
        let out_path = "output_internal.sql";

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
            "CREATE INDEX idx_users_username ON users(username)",
            [],
        )?;
        
        conn.execute(
            "CREATE TRIGGER trg_users_updated AFTER UPDATE ON users FOR EACH ROW BEGIN UPDATE users SET username = 'updated' WHERE id = NEW.id; END",
            [],
        )?;

        // Manually run main logic logic to check multiple objects ordering
        let mut stmt = conn.prepare(
            "SELECT sql FROM sqlite_schema 
             WHERE type IN ('table', 'index', 'trigger', 'view') 
             AND name != '_sqlx_migrations' 
             AND sql IS NOT NULL 
             ORDER BY 
                CASE type 
                    WHEN 'table' THEN 0 
                    WHEN 'view' THEN 1 
                    WHEN 'trigger' THEN 2 
                    WHEN 'index' THEN 3 
                    ELSE 4 
                END ASC, 
                name ASC",
        )?;
        let schema_sqls: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        
        let mut final_output = String::new();
        for raw_sql in schema_sqls {
            let formatted = format_statement(&raw_sql);
            final_output.push_str(&formatted);
            final_output.push_str("\n\n");
        }
        let output = final_output.trim_end().to_string();
        println!("Output SQL:\n{}", output);

        assert!(output.contains("create table"), "Keywords should be lowercase");
        
        // Check order
        let lines: Vec<&str> = output.lines().collect();
        let table_pos = output.find("create table users").unwrap();
        let trigger_pos = output.find("create trigger trg_users_updated").unwrap();
        let index_pos = output.find("create index idx_users_username").unwrap();
        
        assert!(table_pos < trigger_pos, "Table should be before trigger");
        assert!(trigger_pos < index_pos, "Trigger should be before index (indices last)");
        
        // Check alignment
        let id_line = lines.iter().find(|l| l.contains("id")).unwrap();
        let username_line = lines.iter().find(|l| l.contains("username")).unwrap();
        
        let id_type_pos = id_line.find("integer").unwrap();
        let username_type_pos = username_line.find("text").unwrap();
        assert_eq!(id_type_pos, username_type_pos, "Types should start at same column");
        
        let _ = fs::remove_file(db_path);
        let _ = fs::remove_file(out_path);
        Ok(())
    }
}
