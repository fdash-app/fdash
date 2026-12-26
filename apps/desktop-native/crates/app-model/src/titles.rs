//! The titles of tabs. Tabs of one name that lead elsewhere show enough of their paths to be told apart.

/// A title in the parts a strip draws: only the middle is shortened when the room runs out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabTitle {
    pub name: String,
    /// The root with its separators (`/media/`), or nothing.
    pub start: String,
    /// The folders between the root and the name, `…/` where some are left out.
    pub middle: String,
    /// The accessible name: the name, or the whole path.
    pub title: String,
}

/// The titles of tabs, each given by the names from its root to what it shows.
pub fn tab_titles(chains: &[Vec<String>]) -> Vec<TabTitle> {
    let title = |chain: &Vec<String>| {
        let name = chain.last().cloned().unwrap_or_default();
        let is_rival = |other: &&Vec<String>| other.last() == chain.last() && *other != chain;
        let rivals: Vec<_> = chains.iter().filter(is_rival).collect();
        if rivals.is_empty() {
            return TabTitle {
                title: name.clone(),
                name,
                start: String::new(),
                middle: String::new(),
            };
        }
        let is_unique = |kept: &usize| {
            let text = long_form(chain, *kept).text(&name);
            rivals
                .iter()
                .all(|rival| long_form(rival, *kept).text(&name) != text)
        };
        let kept = (1..chain.len().saturating_sub(1)).find(is_unique);
        let shown = long_form(chain, kept.unwrap_or(chain.len()));
        TabTitle {
            title: long_form(chain, chain.len()).text(&name),
            name,
            start: shown.start,
            middle: shown.middle,
        }
    };
    chains.iter().map(title).collect()
}

struct LongForm {
    start: String,
    middle: String,
}

impl LongForm {
    fn text(&self, name: &str) -> String {
        format!("{}{}{name}", self.start, self.middle)
    }
}

/// The path with its root and the last `kept` names.
fn long_form(chain: &[String], kept: usize) -> LongForm {
    let Some((root, folders)) = chain.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return LongForm {
            start: "/".to_owned(),
            middle: String::new(),
        };
    };
    let above = folders.split_last().map_or(&[][..], |(_, above)| above);
    let left_out = folders.len().saturating_sub(kept);
    let mut middle = if left_out > 0 {
        "…/".to_owned()
    } else {
        String::new()
    };
    for name in above.iter().skip(left_out) {
        middle.push_str(name);
        middle.push('/');
    }
    LongForm {
        start: format!("/{root}/"),
        middle,
    }
}
