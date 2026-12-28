//! How a screen of a plugin ends.

use std::pin::pin;
use std::sync::Arc;

use fdash_application::ports::{PluginHostPool as _, RunScreen};
use fdash_application::screens::ScreenLink;
use fdash_json::{Json, JsonObject};
use futures_util::future::poll_immediate;

use super::harness::{Hosts, echo, json, object, reason, text, well_behaved};
use crate::fake_process::{FakeProcess, settle};

/// Waits for the messages of its screen and passes on the failure of that, as a plugin without the SDK does.
fn passes_on(host: &Arc<FakeProcess>, message: &JsonObject) {
    const WAITS: u64 = 9_000;
    if text(message, "method") == "screens.run" {
        let call: u64 = json(message, "id").parse().expect("an id");
        let id = WAITS + call;
        host.say(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"screen.next","params":{{"call":{call}}}}}"#
        ));
    } else if message.get("error").is_some() {
        let waited: u64 = json(message, "id").parse().expect("an id");
        let (call, error) = (waited - WAITS, json(message, "error"));
        host.say(&format!(
            r#"{{"jsonrpc":"2.0","id":{call},"error":{error}}}"#
        ));
    } else {
        well_behaved(host, message);
    }
}

fn screen() -> (Arc<ScreenLink>, RunScreen) {
    let link = Arc::new(ScreenLink::new(|_| ()));
    let run = RunScreen {
        screen_id: "echo.screen".to_owned(),
        file: None,
        opening: Json::Null,
        link: Arc::clone(&link),
    };
    (link, run)
}

#[tokio::test(start_paused = true)]
async fn a_closed_screen_is_no_failure_when_the_plugin_hears_of_it_first() {
    let hosts = Hosts::with(passes_on);
    hosts.pool.activate(&echo()).await.expect("it starts");
    // Which of two things that are both there is taken first is drawn by lot, so once would prove nothing.
    for _ in 0..64 {
        let (link, run) = screen();
        let mut running = pin!(hosts.call(run));
        assert_eq!(poll_immediate(running.as_mut()).await, None);
        settle().await;
        link.close();
        // The plugin has heard of it and answered before the call looks again.
        settle().await;
        assert_eq!(running.await, Ok(()));
    }
}

#[tokio::test(start_paused = true)]
async fn a_screen_that_fails_while_it_is_open_is_a_failure() {
    let hosts = Hosts::with(|host, message| {
        if text(message, "method") == "screens.run" {
            let call = json(object(object(message, "params"), "call"), "id");
            host.say(&format!(
                r#"{{"jsonrpc":"2.0","id":{call},"error":{{"code":-32800,"message":"Stopped"}}}}"#
            ));
        } else {
            well_behaved(host, message);
        }
    });
    hosts.pool.activate(&echo()).await.expect("it starts");
    let (_link, run) = screen();
    assert_eq!(reason(hosts.call(run).await), "cancelled");
}
