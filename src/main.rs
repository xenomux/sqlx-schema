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
         ORDER BY name ASC",
    )?;

    let schema_sqls: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let options = FormatOptions {
        indent: Indent::Spaces(4),
        uppercase: Some(false),
        lines_between_queries: 1,
        ..Default::default()
    };

    let mut final_output = String::new();

    for raw_sql in schema_sqls {
        let formatted = format(&raw_sql, &QueryParams::None, &options);
        let aligned = align_comments(&formatted);
        final_output.push_str(&aligned);
        final_output.push_str("\n\n");
    }

    let mut out = File::create(&args.out_file)
        .with_context(|| format!("Failed to create output file: {:?}", args.out_file))?;
    out.write_all(final_output.trim_end().as_bytes())?;
    out.write_all(b"\n")?;

    Ok(())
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
                // Comment-only line (starting with -- or spaces then --)
                comment_info.push(None); // Will push original line
            }
        } else {
            // Code-only line
            comment_info.push(Some((line.to_lowercase(), String::new())));
        }
    }

    if max_width == 0 {
        // Still need to lowercase lines even if no inline comments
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
