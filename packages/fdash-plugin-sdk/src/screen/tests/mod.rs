//! The samples are written as a plugin writes them, and answer the shared sessions as those in TypeScript do.
mod areas;
mod details;
mod edits;
mod events;
mod files;
mod harness;
mod held_keys;
mod holders;
mod limits;
mod lines;
mod notes;
mod numbers;
mod page;
mod places;
mod remembered;
mod rows;
mod same_ids;
mod sessions;
mod text_edits;
mod text_steps;
mod texts;
mod viewer;
mod views;
mod who;

#[path = "../../../samples/src"]
mod samples {
    pub mod contacts;
    pub mod draft;
    pub mod duplicates;
    pub mod facts;
    pub mod greeting;
    pub mod hard_cases;
    pub mod health;
    pub mod importer;
    pub mod loose_parts;
    pub mod picture_size;
    pub mod reader;
    pub mod remarks;
    pub mod rename;
    pub mod shelf;
    pub mod shortcuts;
    pub mod tags;
}
