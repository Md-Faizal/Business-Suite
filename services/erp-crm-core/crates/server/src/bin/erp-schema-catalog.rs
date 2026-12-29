#![allow(dead_code)]

#[path = "../db.rs"]
mod db;

use rusqlite::Connection;
use serde::Serialize;
use std::error::Error;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Column {
    name: String,
    #[serde(rename = "type")]
    column_type: String,
    not_null: bool,
    default_value: Option<String>,
    primary_key_order: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForeignKey {
    column: String,
    referenced_table: String,
    referenced_column: Option<String>,
    on_update: String,
    on_delete: String,
}

#[derive(Serialize)]
struct Index {
    name: String,
    unique: bool,
    origin: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Table {
    name: String,
    columns: Vec<Column>,
    foreign_keys: Vec<ForeignKey>,
    indexes: Vec<Index>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    db::init_schema(&conn)?;

    let names = {
        let mut statement = conn.prepare(
            "SELECT name FROM sqlite_master
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
             ORDER BY name",
        )?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let tables = names
        .into_iter()
        .map(|name| {
            let escaped_name = name.replace('"', "\"\"");
            let columns = {
                let mut statement =
                    conn.prepare(&format!("PRAGMA table_info(\"{escaped_name}\")"))?;
                let rows = statement
                    .query_map([], |row| {
                        Ok(Column {
                            name: row.get(1)?,
                            column_type: row.get(2)?,
                            not_null: row.get::<_, i64>(3)? != 0,
                            default_value: row.get(4)?,
                            primary_key_order: row.get(5)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            };
            let foreign_keys = {
                let mut statement =
                    conn.prepare(&format!("PRAGMA foreign_key_list(\"{escaped_name}\")"))?;
                let rows = statement
                    .query_map([], |row| {
                        Ok(ForeignKey {
                            column: row.get(3)?,
                            referenced_table: row.get(2)?,
                            referenced_column: row.get(4)?,
                            on_update: row.get(5)?,
                            on_delete: row.get(6)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            };
            let indexes = {
                let mut statement =
                    conn.prepare(&format!("PRAGMA index_list(\"{escaped_name}\")"))?;
                let rows = statement
                    .query_map([], |row| {
                        Ok(Index {
                            name: row.get(1)?,
                            unique: row.get::<_, i64>(2)? != 0,
                            origin: row.get(3)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            };

            Ok(Table {
                name,
                columns,
                foreign_keys,
                indexes,
            })
        })
        .collect::<rusqlite::Result<Vec<_>>>()?;

    println!("{}", serde_json::to_string(&tables)?);
    Ok(())
}
