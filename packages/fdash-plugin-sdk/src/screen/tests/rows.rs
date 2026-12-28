//! Groups of rows, and rows that the user selects.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::page::{hear, heard};
use crate::screen::testing::{Opened, Options, open_screen};
use crate::screen::{Area, Cx, Group, Result, Rows, Screen, Selection};

#[derive(Serialize, Deserialize)]
pub(super) struct Song {
    pub key: u32,
    pub title: String,
    pub year: Option<u32>,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub is_chosen: bool,
}

pub(super) struct Songs {
    songs: Vec<Song>,
    is_grouped: bool,
    is_folded: bool,
}

impl Screen for Songs {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            songs: cx.kv().get("songs").await?.unwrap(),
            is_grouped: cx.kv().get("grouped").await?.unwrap_or_default(),
            is_folded: cx.kv().get("folded").await?.unwrap_or_default(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let rows = match self.songs.split_at_checked(2) {
            Some((new, old)) if self.is_grouped => Rows::groups([
                Group::new("new", "New", new).info("2"),
                Group::new("old", "Old", old).collapsed(self.is_folded),
            ]),
            _ => Rows::from(&self.songs),
        };
        ui.editable_table("Songs", rows, |song| &song.key, |this| &mut this.songs)
            .columns(|columns| {
                columns
                    .column("Title", |song| &song.title)
                    .on_edit(|song, typed| {
                        if typed == "bad" {
                            return Self::refuse("Not this one");
                        }
                        song.title = typed;
                        Self::nothing()
                    })
                    .editable(|song| !song.is_locked)
                    .sort();
                columns
                    .column("Year", |song| song.year)
                    .on_edit(|song, typed| song.year = typed);
                columns.column("Key", |song| song.key);
            })
            .selection(Selection::Rows)
            .selected(
                |song| (!song.is_locked).then_some(song.is_chosen),
                Self::select,
            )
            .on_collapse(|this, _, is_folded| this.is_folded = is_folded)
            .group_actions(|buttons, key| {
                if key == "old" {
                    buttons
                        .button("Forget")
                        .on_press(|_, key| hear(format!("forget {key}")));
                }
            })
            .on_edited(|_, keys| hear(format!("edited {}", keys.join(" "))));
    }
}

impl Songs {
    fn select(&mut self, keys: Vec<String>, is_selected: bool) {
        let what = if is_selected { "select" } else { "leave" };
        hear(format!("{what} {}", keys.join(" ")));
        for song in &mut self.songs {
            if keys.contains(&song.key.to_string()) {
                song.is_chosen = is_selected;
            }
        }
    }
}

/// `locked`: the key of a song that cannot be selected and whose title cannot be edited.
pub(super) fn songs(grouped: bool, folded: bool, locked: Option<u32>) -> Opened<Songs> {
    heard();
    let song = |(key, title): (u32, &str)| json!({ "key": key, "title": title, "year": 2000 + key, "is_locked": locked == Some(key) });
    let songs: Vec<_> = (0..)
        .zip(["Alpha", "Beta", "Gamma", "Delta"])
        .map(song)
        .collect();
    let options = Options::default().kv("songs", songs);
    open_screen(options.kv("grouped", grouped).kv("folded", folded))
}

pub(super) fn say(screen: &mut Opened<Songs>, mut message: Value) {
    message["id"] = screen.id("table", "Songs").into();
    screen.send([message], 30);
}

fn keys(screen: &mut Opened<Songs>) -> Vec<String> {
    let rows = screen.table("Songs").rows();
    let keys = rows
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_owned());
    keys.collect()
}

#[test]
fn groups_have_a_heading_each_and_folded_ones_no_rows() {
    let mut screen = songs(true, false, None);
    let all = ["group:new", "0", "1", "group:old", "2", "3"];
    assert_eq!(keys(&mut screen), all);
    let heading = screen.table("Songs").row("group:new");
    let cells = json!([{ "text": "New", "info": "2" }]);
    let says = json!({ "key": "group:new", "cells": cells, "heading": true, "selected": false });
    assert_eq!(heading, says);
    screen.table("Songs").collapse("group:old", true);
    assert_eq!(keys(&mut screen), all[..4]);
}

#[test]
fn groups_are_sorted_each_by_itself() {
    let mut screen = songs(true, false, None);
    say(
        &mut screen,
        json!({ "type": "sort", "column": "Title", "descending": true }),
    );
    let all = ["group:new", "1", "0", "group:old", "2", "3"];
    assert_eq!(keys(&mut screen), all);
}

#[test]
fn a_heading_selects_its_rows_and_says_when_only_some_are() {
    let mut screen = songs(true, false, None);
    screen.table("Songs").select("group:old", true);
    assert_eq!(heard(), ["select 2 3"]);
    screen.table("Songs").select("3", false);
    let rows = screen.table("Songs").rows();
    let selected: Vec<_> = rows.iter().map(|row| row["selected"].clone()).collect();
    assert_eq!(
        json!(selected),
        json!([false, false, false, "some", true, false])
    );
}

#[test]
fn a_heading_has_buttons_of_its_own() {
    let mut screen = songs(true, false, None);
    screen.table("Songs").press("group:old", "Forget");
    assert_eq!(heard(), ["forget old"]);
}

#[test]
fn only_what_is_chosen_now_stays_selected() {
    let mut screen = songs(false, false, None);
    for (from, to) in [("0", "1"), ("1", "2")] {
        let message =
            json!({ "type": "select", "row": from, "to": to, "selected": true, "only": true });
        say(&mut screen, message);
    }
    assert_eq!(heard(), ["select 0 1", "leave 0", "select 1 2"]);
}

#[test]
fn all_rows_are_those_that_can_be_selected() {
    let mut screen = songs(true, false, Some(0));
    say(&mut screen, json!({ "type": "select", "selected": true }));
    assert_eq!(heard(), ["select 1 2 3"]);
}

#[test]
fn a_range_over_a_folded_group_takes_its_rows() {
    let mut screen = songs(true, true, None);
    screen.table("Songs").select_to("1", "group:old");
    assert_eq!(heard(), ["select 1 2 3"]);
}

struct Copies;

impl Screen for Copies {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self)
    }

    fn view(&self, ui: &mut Area<Self>) {
        let rows = Rows::groups([
            Group::new("shown", "Shown", &["a", "b"]),
            Group::new("folded", "Folded", &["a", "a"]).collapsed(true),
        ]);
        ui.table("Copies", rows, |key| key).columns(|columns| {
            columns.column("Key", |key| *key);
        });
    }
}

#[test]
fn rows_of_a_folded_group_may_have_the_key_of_another() {
    let mut screen = open_screen::<Copies>(Options::default());
    assert_eq!(screen.table("Copies").rows().len(), 4);
}
