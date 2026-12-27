//! The app: its state, what each event changes in it, and what the world outside shall do then. A drawing sends the
//! events and draws what [`crate::view`] says; a link to the core carries out the calls.

mod dialogs;
mod event;
mod files;
mod folders;
mod images;
mod jobs;
mod keys;
mod menus;
mod page_acts;
mod page_answers;
mod page_calls;
mod page_commands;
mod page_focus;
mod page_plans;
mod pages;
mod pointer;
mod replies;
mod run;
mod session;
mod tabs;
mod texts;
mod viewer_choice;

use std::collections::{HashMap, HashSet};

use fdash_json::Json;
use jiff::tz::TimeZone;

use crate::catalogue::Catalogue;
use crate::core_call::CoreCall;
use crate::dialog::{Dialog, DialogPart};
use crate::folder::{RowName, ViewOptions};
use crate::folder_view::FolderView;
use crate::format::{DateStyle, Formats};
use crate::image::{ImageViewer, SizeLevel};
use crate::jobs::Jobs;
use crate::listing::{Entry, NameOrder};
use crate::panel::Panel;
use crate::place::Place;
use crate::sides::Sides;
use crate::tab::{Tab, TabId};
use crate::text::TextViewer;
use crate::texts::Texts;
use crate::workspace::{Side, Workspace};

pub use event::{Effect, Event};
pub use menus::OpenMenu;
pub use page_acts::PageAct;
pub use pointer::{PointerButton, RowPress};

/// Both panels are as wide.
pub const HALF: f32 = 0.5;

/// How long an information stays; an error stays until it is dismissed.
const MESSAGE_MS: u64 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageTone {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub tone: MessageTone,
    until: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

/// What the app gets from outside when it starts.
#[derive(Debug, Clone)]
pub struct Setup {
    /// `shared/commands.json`
    pub commands: Json,
    /// `shared/texts.json`
    pub texts: Json,
    pub zone: TimeZone,
    /// Letters and digits that no other run has, for the keys of changes.
    pub run_id: String,
    /// What [`Effect::SaveSession`] stored last.
    pub session: Option<String>,
}

#[derive(Debug)]
pub struct App {
    pub(crate) texts: Texts,
    pub(crate) catalogue: Catalogue,
    pub(crate) formats: Formats,
    pub(crate) theme: ThemeChoice,
    names: NameOrder,
    run_id: String,
    pub(crate) workspace: Workspace,
    /// The left panel's part of the width.
    split: f32,
    pub(crate) folders: HashMap<TabId, FolderView>,
    texts_shown: HashMap<TabId, TextViewer>,
    text_options: texts::SavedOptions,
    /// Those on screen: an image out of sight costs no memory.
    images_shown: HashMap<TabId, ImageViewer>,
    /// How sharp fitted images are, a setting of the plugin that shows them in the web app.
    image_level: SizeLevel,
    pub(crate) pages: pages::Pages,
    /// The tabs on screen after the last event, to see which came up.
    on_screen: Sides<TabId>,
    pub(crate) roots: Vec<Entry>,
    home: Place,
    defaults: ViewOptions,
    is_connected: bool,
    pub(crate) jobs: Jobs,
    pub(crate) are_jobs_open: bool,
    /// Questions the user put off.
    put_off: HashSet<String>,
    /// Where the cursor goes when a job ends well: on what it made.
    landings: HashMap<String, (TabId, RowName)>,
    pub(crate) dialog: Option<Dialog>,
    pub(crate) menu: Option<OpenMenu>,
    pub(crate) message: Option<Message>,
    /// The text in the path row while it is typed.
    pub(crate) path_edit: Option<String>,
    pub(crate) visible_rows: Sides<usize>,
    /// Grows when the row of the cursor shall be scrolled into view.
    pub(crate) reveals: Sides<u64>,
    /// Where a range of rows began, with Shift.
    range_start: Option<usize>,
    waiting: HashMap<u64, replies::Waiting>,
    last_id: u64,
    effects: Vec<Effect>,
    now: u64,
    saved_session: Option<String>,
}

impl App {
    /// Fails only when the order of names has no data.
    pub fn new(setup: Setup) -> Result<Self, String> {
        let defaults = ViewOptions::default();
        let tab = |id: &str| Panel::new(Tab::of_folder(id.to_owned(), None, defaults, None));
        let mut app = Self {
            texts: Texts::read(&setup.texts),
            catalogue: Catalogue::read(&setup.commands),
            formats: Formats {
                is_binary: true,
                dates: DateStyle::DayFirst,
                zone: setup.zone,
            },
            theme: ThemeChoice::System,
            names: NameOrder::new()?,
            run_id: setup.run_id,
            workspace: Workspace::new(tab("left"), tab("right")),
            split: HALF,
            folders: HashMap::new(),
            texts_shown: HashMap::new(),
            text_options: texts::SavedOptions::default(),
            images_shown: HashMap::new(),
            image_level: SizeLevel::default(),
            pages: pages::Pages::default(),
            on_screen: Sides::default(),
            roots: Vec::new(),
            home: None,
            defaults,
            is_connected: false,
            jobs: Jobs::default(),
            are_jobs_open: false,
            put_off: HashSet::new(),
            landings: HashMap::new(),
            dialog: None,
            menu: None,
            message: None,
            path_edit: None,
            visible_rows: Sides::both(20),
            reveals: Sides::default(),
            range_start: None,
            waiting: HashMap::new(),
            last_id: 0,
            effects: Vec::new(),
            now: 0,
            saved_session: None,
        };
        if let Some(session) = &setup.session {
            app.restore(session);
        }
        app.saved_session = Some(app.session());
        Ok(app)
    }

    /// Takes in what happened at `now` (milliseconds of a clock that never goes back).
    pub fn handle(&mut self, event: Event, now: u64) -> Vec<Effect> {
        self.now = now.max(self.now);
        let is_from_user = event.is_from_user();
        self.take(event);
        self.settle(is_from_user);
        std::mem::take(&mut self.effects)
    }

    fn take(&mut self, event: Event) {
        match event {
            Event::Connected => self.connected(),
            Event::Disconnected { message } => {
                self.is_connected = false;
                self.tell(message, MessageTone::Error);
            }
            Event::Reply { call, result } => self.reply(call, result),
            Event::Progress { call, progress } => self.progressed(call, progress),
            Event::Text { side, act } => self.act_on_text(side, act),
            Event::Image { side, act } => self.act_on_image(side, act),
            Event::Page { page, act } => self.page_acted(page, act),
            Event::PageLook(look) => self.use_page_look(look),
            Event::Core(message) => self.told(*message),
            Event::Tick => {}
            Event::WindowFocused => self.refresh_shown(),
            Event::Key(press) => self.key(&press),
            Event::Run(command) => self.run(&command),
            Event::RunJob { command, job } => self.run_job(&command, &job),
            Event::Row(press) => self.row_pressed(press),
            Event::SortBy(key) => self.sort_by(key),
            Event::PanelPressed(side) => self.focus(side),
            Event::Split(left) => self.set_split(left),
            Event::TabPressed { tab, button } => self.tab_pressed(&tab, button),
            Event::TabClosed(tab) => self.close_tab(&tab),
            Event::NewTab(side) => self.new_tab(side),
            Event::CrumbPressed { side, place } => {
                self.focus(side);
                self.go(place, None);
            }
            Event::PathMenu(side) => self.open_path_menu(side),
            Event::AppMenu => self.open_app_menu(),
            Event::TextEdited(text) => self.text_edited(text),
            Event::MenuPressed(index) => self.menu_pressed(index),
            Event::MenuClosed => self.menu = None,
            Event::DialogPressed(index) => self.dialog_pressed(index),
            Event::DialogChosen(index) => self.dialog_chosen(index),
            Event::DialogToggled => self.dialog_toggled(),
            Event::DialogClosed => self.close_dialog(),
            Event::MessageDismissed => self.message = None,
            Event::RowsSeen { side, count } => *self.visible_rows.get_mut(side) = count.max(1),
            Event::FieldPressed => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.focus = DialogPart::Field;
                }
            }
            Event::Dropped {
                from,
                to,
                row,
                is_move,
            } => self.dropped(from, to, row, is_move),
        }
    }

    /// Brings what follows from the state in line with it, whatever changed it.
    fn settle(&mut self, is_from_user: bool) {
        if self
            .message
            .as_ref()
            .is_some_and(|m| m.until.is_some_and(|until| until <= self.now))
        {
            self.message = None;
        }
        self.settle_folders();
        self.settle_pages();
        self.settle_page_tasks();
        self.settle_questions();
        self.settle_page_focus(is_from_user);
        let session = self.session();
        if self.saved_session.as_ref() != Some(&session) {
            self.saved_session = Some(session.clone());
            self.effects.push(Effect::SaveSession(session));
        }
    }

    /// When a [`Event::Tick`] is due: something on screen ends then by itself.
    pub fn next_wake(&self) -> Option<u64> {
        let message = self.message.as_ref().and_then(|message| message.until);
        let texts = Side::BOTH.into_iter().map(|side| self.text_of(side));
        message
            .into_iter()
            .chain(self.jobs.next_change(self.now))
            .chain(self.page_deadline())
            .chain(texts.flatten().filter_map(TextViewer::next_wake))
            .min()
    }

    /// The left panel's part of the width; how narrow a panel may get is of the drawing.
    pub fn split(&self) -> f32 {
        self.split
    }

    fn set_split(&mut self, left: f32) {
        if (0.0..=1.0).contains(&left) {
            self.split = left;
        }
    }

    pub fn theme(&self) -> ThemeChoice {
        self.theme
    }

    pub fn text(&self, key: &str) -> String {
        self.texts.get(key)
    }

    fn tell(&mut self, text: String, tone: MessageTone) {
        let until = (tone == MessageTone::Info).then_some(self.now + MESSAGE_MS);
        self.message = Some(Message { text, tone, until });
    }

    fn next_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    fn call(&mut self, request: CoreCall, waiting: replies::Waiting) -> u64 {
        let call = self.next_id();
        let key = format!("{}-{call:06}", self.run_id);
        self.waiting.insert(call, waiting);
        self.effects.push(Effect::Call { call, key, request });
        call
    }

    /// Ends the calls whose answers nobody waits for any more.
    fn cancel_calls(&mut self, is_over: impl Fn(&replies::Waiting) -> bool) {
        let effects = &mut self.effects;
        self.waiting.retain(|call, waiting| {
            let is_over = is_over(waiting);
            if is_over {
                effects.push(Effect::Cancel(*call));
            }
            !is_over
        });
    }

    /// The row of the cursor shall be seen.
    fn reveal(&mut self, side: Side) {
        *self.reveals.get_mut(side) += 1;
    }
}
