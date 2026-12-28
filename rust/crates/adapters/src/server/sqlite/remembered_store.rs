//! What the screens of plugins remember, in SQLite.

use std::sync::Arc;

use async_trait::async_trait;
use fdash_application::ports::{RememberedPlace, RememberedStore};
use fdash_domain::{DeviceKind, DomainError, UserId};
use fdash_json::{Json, JsonObject};
use rusqlite::{Connection, OptionalExtension as _, params_from_iter};

use super::database::{SqliteDatabase, SqliteError};

/// The table `plugin_remembered` (ADR-0060): one row for each screen, user and kind of device, with the values as one
/// JSON object. The server is the only writer (principle 5).
#[derive(Debug)]
pub struct SqliteRememberedStore {
    database: Arc<SqliteDatabase>,
}

/// The `device` of a row for a computer.
const COMPUTER: &str = "computer";

impl SqliteRememberedStore {
    pub fn new(database: Arc<SqliteDatabase>) -> Self {
        Self { database }
    }

    async fn change(
        &self,
        statement: &'static str,
        params: Vec<String>,
    ) -> Result<(), DomainError> {
        let change = self.database.run(move |connection| {
            connection.execute(statement, params_from_iter(params))?;
            Ok(())
        });
        change.await.map_err(unusable)
    }
}

#[async_trait]
impl RememberedStore for SqliteRememberedStore {
    async fn get(&self, place: &RememberedPlace) -> Result<JsonObject, DomainError> {
        let row = row_of(place);
        let read = self
            .database
            .run(move |connection| stored(connection, &row));
        Ok(read_values(read.await.map_err(unusable)?))
    }

    async fn merge(
        &self,
        place: &RememberedPlace,
        changes: JsonObject,
        max_bytes: usize,
    ) -> Result<bool, DomainError> {
        let row = row_of(place);
        // One turn of the thread of the database, so no other change comes between.
        let write = self.database.run(move |connection| {
            let before = stored(connection, &row)?;
            let old = before.as_ref().map_or(0, String::len);
            let values = read_values(before).into_iter().chain(changes);
            let text = Json::Object(values.collect()).to_text();
            if text.len() > max_bytes && text.len() > old {
                return Ok(false);
            }
            let mut insert = connection.prepare_cached(
                "INSERT INTO plugin_remembered (plugin_id, owner_id, screen_id, device, values_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (plugin_id, owner_id, screen_id, device)
                   DO UPDATE SET values_json = excluded.values_json",
            )?;
            insert.execute(params_from_iter(row.iter().chain([&text])))?;
            Ok(true)
        });
        write.await.map_err(unusable)
    }

    async fn forget(&self, place: &RememberedPlace) -> Result<(), DomainError> {
        let statement = "DELETE FROM plugin_remembered
             WHERE plugin_id = ?1 AND owner_id = ?2 AND screen_id = ?3 AND device = ?4";
        self.change(statement, row_of(place).into()).await
    }

    async fn list(
        &self,
        plugin_id: &str,
        owner: &UserId,
    ) -> Result<Vec<RememberedPlace>, DomainError> {
        let of = [plugin_id.to_owned(), owner.to_string()];
        let list = self.database.run(move |connection| {
            let mut select = connection.prepare_cached(
                "SELECT screen_id, device FROM plugin_remembered WHERE plugin_id = ?1 AND owner_id = ?2
                 ORDER BY screen_id, device",
            )?;
            let rows = select.query_map(of, |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<rusqlite::Result<Vec<(String, String)>>>()
        });
        let rows = list.await.map_err(unusable)?.into_iter();
        let places = rows.map(|(screen_id, device)| RememberedPlace {
            plugin_id: plugin_id.to_owned(),
            owner: owner.clone(),
            screen_id,
            device: DeviceKind::from_text(&device),
        });
        Ok(places.collect())
    }

    async fn forget_all(&self, plugin_id: &str, owner: &UserId) -> Result<(), DomainError> {
        let statement = "DELETE FROM plugin_remembered WHERE plugin_id = ?1 AND owner_id = ?2";
        let of = vec![plugin_id.to_owned(), owner.to_string()];
        self.change(statement, of).await
    }

    async fn delete_plugin(&self, plugin_id: &str) -> Result<(), DomainError> {
        let statement = "DELETE FROM plugin_remembered WHERE plugin_id = ?1";
        self.change(statement, vec![plugin_id.to_owned()]).await
    }
}

/// The columns of the primary key.
fn row_of(place: &RememberedPlace) -> [String; 4] {
    let device = place.device.map_or(COMPUTER, DeviceKind::as_str);
    [
        place.plugin_id.clone(),
        place.owner.to_string(),
        place.screen_id.clone(),
        device.to_owned(),
    ]
}

fn stored(connection: &Connection, row: &[String; 4]) -> rusqlite::Result<Option<String>> {
    let mut select = connection.prepare_cached(
        "SELECT values_json FROM plugin_remembered
         WHERE plugin_id = ?1 AND owner_id = ?2 AND screen_id = ?3 AND device = ?4",
    )?;
    let text = select.query_row(params_from_iter(row), |row| row.get(0));
    text.optional()
}

/// A row that cannot be read counts as nothing remembered: a screen opens without it, and the next change replaces it.
fn read_values(text: Option<String>) -> JsonObject {
    match text.map(|text| Json::parse(&text)) {
        Some(Ok(Json::Object(values))) => values,
        _ => JsonObject::default(),
    }
}

fn unusable(error: SqliteError) -> DomainError {
    error.into_domain("What screens remember could not be used")
}
