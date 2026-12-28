//! The smallest useful screen: a value of the store in a field, and a button that saves it.
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State, Work};

pub struct Greeting {
    name: State<String>,
}

impl Screen for Greeting {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let name = cx.kv().get("name").await?.unwrap_or_default();
        Ok(Self { name })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Greeting"));
        ui.text_field("Your name").bind(&self.name);
        ui.button("Save").on_press(Self::save).primary();
    }
}

impl Greeting {
    fn save(&mut self) -> Work<Self> {
        let name = self.name.get();
        Self::work(async move |cx| cx.kv().set("name", name).await)
    }
}
