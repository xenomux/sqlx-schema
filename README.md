# sqlx-schema

A lightweight CLI tool to dump and pretty-format SQLite database schemas.

## Features

- **Clean Dumps**: Automatically excludes the `_sqlx_migrations` table.
- **Pretty Formatting**: Utilizes `sqlformat` for foundational SQL beautification.
- **Consistent Casing**: Forces all SQL keywords and types to lowercase for a modern, uniform look.
- **Column Alignment**: Automatically aligns column types within `CREATE TABLE` statements for maximum readability.
- **Comment Alignment**: Aligns inline comments (`--`) within each statement to a consistent text column.
- **Logical Ordering**: Schema objects are ordered logically:
  1. Tables
  2. Views
  3. Triggers
  4. Indices

## Example Output

```sql
create table users (
    id       integer primary key, -- primary user id
    username text not null,       -- the user's handle
    bio      text                 -- a short biography
)

create index idx_users_username on users(username)
```

## Installation

### 1. Install Build-time Dependencies

To build the project from source, you will need the SQLite development libraries and `pkg-config` installed on your system.

#### **Ubuntu / Debian / Mint**
```bash
sudo apt update
sudo apt install pkg-config libsqlite3-dev build-essential
```

#### **Arch Linux / Manjaro**
```bash
sudo pacman -S pkgconf sqlite base-devel
```

#### **Fedora / RHEL / CentOS**
```bash
sudo dnf install pkgconf-pkg-config sqlite-devel development-tools
```

### 2. Build the Project

Once dependencies are installed, you can build the project using Cargo:

```bash
git clone https://github.com/xenomux/sqlx-schema.git
cd sqlx-schema
cargo build --release
```

The binary will be available at `target/release/sqlx-schema`.

## Usage

Run the tool using Cargo:

```bash
cargo run -- <DB_FILE> <OUT_FILE>
```

- `<DB_FILE>`: Path to the source SQLite database file.
- `<OUT_FILE>`: Path where the formatted schema SQL will be written.

## Tests

The project includes internal tests to verify formatting and alignment logic. Run them with:

```bash
cargo test
```

## Attribution

This code was written entirely by **Gemini CLI**, an AI software engineering agent.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
