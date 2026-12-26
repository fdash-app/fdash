//! What the app and the core say to each other as a window and its host: the calls' answers and the news.

use fdash_app_model::Event;
use fdash_contracts::{
    API_VERSION, Contract as _, DesktopClientMessage, DesktopClientMessageEventsOpen,
    DesktopClientMessageEventsSend, DesktopCoreMessage, DesktopLinkClientMessage,
    DesktopLinkClientMessageWindowOpen, Wire as _, WsClientMessage, WsHello, WsServerMessage,
};

use super::worker::{WINDOW, Worker, parse_json};
use crate::direct::Direct;

const EVENTS: &str = "events";

impl<F: FnMut(Event)> Worker<F> {
    /// The core is ready: the app is its one window, and wants to hear the news.
    pub(super) fn open_window(&mut self) -> Result<(), String> {
        let window = DesktopLinkClientMessageWindowOpen {
            window_id: WINDOW.into(),
        };
        self.writer
            .message(&DesktopLinkClientMessage::WindowOpen(window))?;
        let open = DesktopClientMessageEventsOpen { id: EVENTS.into() };
        self.say(DesktopClientMessage::EventsOpen(open).to_json_text())?;
        let hello = WsHello {
            api_version: API_VERSION.into(),
            last_seq: None,
            start_id: None,
        };
        let hello = DesktopClientMessageEventsSend {
            id: EVENTS.into(),
            text: WsClientMessage::Hello(hello).to_json_text().into(),
        };
        self.say(DesktopClientMessage::EventsSend(hello).to_json_text())
    }

    pub(super) fn read_texts(&mut self) -> Result<(), String> {
        while let Some(text) = self.texts.next(&mut self.streams) {
            let message = DesktopCoreMessage::parse(parse_json(&text?)?);
            match message.map_err(|_| "The core sent an unknown message.".to_owned())? {
                DesktopCoreMessage::Reply(reply) if Direct::owns(reply.id) => {
                    self.direct.answered(reply.id, reply.outcome);
                }
                DesktopCoreMessage::Reply(reply) => {
                    match self.exchanges.answered(reply.id, reply.outcome) {
                        Some(Ok(reply)) => self.replied(reply),
                        Some(Err(next)) => self.send(next)?,
                        None => {}
                    }
                }
                DesktopCoreMessage::EventsMessage(message) => {
                    let json = parse_json(&message.text.to_string_lossy())?;
                    // News this app does not know are no reason to stop.
                    match WsServerMessage::parse(json) {
                        Ok(WsServerMessage::Welcome(_)) => self.tell(Event::Connected),
                        Ok(message) => self.tell(Event::Core(Box::new(message))),
                        Err(_) => {}
                    }
                }
                DesktopCoreMessage::EventsClosed(closed) => {
                    return Err(closed.reason.to_string_lossy().into_owned());
                }
            }
        }
        Ok(())
    }
}
