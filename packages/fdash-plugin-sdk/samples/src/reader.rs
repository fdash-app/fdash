//! A text of its own with everything a view can do: how it looks is remembered, it is searched, and gone to by buttons.
use fdash_plugin_sdk::screen::{
    Area, Cx, Result, Screen, State, TextSearch, TextView, Work, text_view,
};
use fdash_plugin_sdk::{OwnText, Text, open_text};
use serde::{Deserialize, Serialize};

const NOTES: &str = "Milk and tea\nCall the dentist\nTea for two\n";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Look {
    wrap: State<bool>,
    line_numbers: State<bool>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            wrap: State::new(true),
            line_numbers: State::default(),
        }
    }
}

pub struct Reader {
    look: Look,
    text: Text<OwnText>,
    view: TextView,
    find: State<String>,
    match_case: State<bool>,
    is_searching: bool,
    is_hidden: bool,
    said: String,
}

impl Screen for Reader {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let text = open_text(NOTES);
        let view = text_view(&text);
        // It is gone to once the first view is drawn.
        view.go_to(13).await?;
        Ok(Self {
            look: cx.remembered(),
            text,
            view,
            find: State::default(),
            match_case: State::default(),
            is_searching: false,
            is_hidden: false,
            said: String::new(),
        })
    }

    fn remember(&self) -> impl Serialize {
        &self.look
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.bar(|bar| {
            bar.checkbox("Wrap").bind(&self.look.wrap);
            bar.checkbox("Numbers").bind(&self.look.line_numbers);
            bar.button("Find").on_press(Self::toggle_find);
            bar.button("Line 3").on_press(Self::go);
            bar.button("End").on_press(|this| this.view.go_to_end());
            bar.button("First word")
                .on_press(|this| this.view.select(0..4));
            bar.button("Nothing")
                .on_press(|this| this.view.select(None));
            bar.button("Match 0")
                .on_press(|this| this.view.find_match(0));
            bar.button("Shorter")
                .on_press(|this| this.text.set("Tea\n"));
            bar.button("Hide")
                .on_press(|this| this.is_hidden = !this.is_hidden);
        });
        if self.is_searching {
            ui.bar(|bar| {
                bar.key("find")
                    .text_field("Find")
                    .bind(&self.find)
                    .on_submit(|this| this.view.find_next());
                bar.checkbox("Match case").bind(&self.match_case);
                bar.button("Next").on_press(|this| this.view.find_next());
                bar.button("Previous")
                    .on_press(|this| this.view.find_previous());
                bar.button("Second")
                    .on_press(|this| this.view.find_match(2));
                bar.button("Stop").on_press(|this| this.view.stop_search());
            });
        }
        if !self.is_hidden {
            ui.key("notes")
                .text_view("Notes", &self.view)
                .wrap(&self.look.wrap)
                .line_numbers(&self.look.line_numbers)
                .search(self.is_searching.then_some(&self.find))
                .match_case(&self.match_case);
        }
        ui.line(|line| {
            line.text_place(&self.view);
            line.text(self.said.clone());
            line.text(self.place());
            line.text(self.search());
            line.text(format!("{} bytes", self.text.size().unwrap_or_default()));
        });
    }
}

impl Reader {
    fn toggle_find(&mut self) -> Work<Self> {
        self.is_searching = !self.is_searching;
        Self::focus(if self.is_searching { "find" } else { "notes" })
    }

    fn go(&mut self) -> Work<Self> {
        let view = self.view.clone();
        Self::work(async move |cx| {
            let there = view.go_to_line(3).await?;
            let lines = there
                .lines
                .map_or("?".to_owned(), |lines| lines.to_string());
            cx.update(|this| this.said = format!("Line {} of {lines}", there.line));
            Ok(())
        })
    }

    fn place(&self) -> String {
        let place = self.view.place().map(|place| place.to_string());
        let line = self.view.line().map(|line| format!("line {line}"));
        let selected = self.view.selection();
        let selected = selected.map(|range| format!("{}-{}", range.start, range.end));
        let all = [place, line, selected].into_iter().flatten();
        all.collect::<Vec<_>>().join(", ")
    }

    fn search(&self) -> String {
        if let Some(problem) = self.view.problem() {
            return problem;
        }
        let known =
            |number: Option<u64>| number.map_or("?".to_owned(), |number| number.to_string());
        match self.view.search() {
            None => String::new(),
            Some(TextSearch::Found { number, count, .. }) => {
                format!("{} of {}", known(number), known(count))
            }
            Some(TextSearch::Searching { percent }) => format!("{} %", percent.unwrap_or_default()),
            Some(TextSearch::Failed { reason }) => reason,
            Some(TextSearch::Waiting) => "waiting".to_owned(),
            Some(TextSearch::NotFound) => "notFound".to_owned(),
            Some(TextSearch::Stopped) => "stopped".to_owned(),
        }
    }
}
