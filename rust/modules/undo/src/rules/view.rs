//! Where everything would be in the middle of an undo, without changing anything on a disk.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::mem;

use fdash_domain::{Entry, RootKey, VfsPath};

use super::names::Names;

/// What has a name at one moment of the undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Place {
    Nothing,
    /// A folder that this undo makes.
    Own,
    /// What stands at this path today, if anything does.
    Today(VfsPath),
}

#[derive(Debug, Default)]
enum Here {
    #[default]
    AsToday,
    Changed(Place),
}

#[derive(Debug, Default)]
struct Node {
    here: Here,
    /// Of a folder of this undo that is where it was made.
    made_at: Option<VfsPath>,
    children: BTreeMap<String, Node>,
}

/// A tree of the names that the undo changed so far. A folder that goes back takes its part of the tree along.
#[derive(Debug, Default)]
pub(super) struct View {
    names: Names,
    roots: HashMap<RootKey, Node>,
}

impl View {
    pub(super) fn new(names: Names) -> Self {
        Self {
            names,
            roots: HashMap::new(),
        }
    }

    pub(super) fn place(&self, path: &VfsPath) -> Place {
        let root = path.root_key();
        let mut node = self.roots.get(root);
        let mut place = Place::Today(path.root_path());
        for name in path.segments() {
            node = node.and_then(|node| node.children.get(&self.names.of_name(root, name)));
            place = match node.map(|node| &node.here) {
                Some(Here::Changed(changed)) => changed.clone(),
                None | Some(Here::AsToday) => match place {
                    Place::Today(folder) => Place::Today(folder.child(name)),
                    Place::Nothing | Place::Own => Place::Nothing,
                },
            };
        }
        place
    }

    /// Whether both are one name to the disk, which then only gets another case.
    pub(super) fn is_one_name(&self, a: &VfsPath, b: &VfsPath) -> bool {
        self.names.of_path(a) == self.names.of_path(b)
    }

    /// A folder of this undo is there from now on.
    pub(super) fn make(&mut self, path: &VfsPath) {
        *self.node(path) = Node {
            here: Here::Changed(Place::Own),
            made_at: Some(path.clone()),
            children: BTreeMap::new(),
        };
    }

    pub(super) fn remove(&mut self, path: &VfsPath) {
        *self.node(path) = Node {
            here: Here::Changed(Place::Nothing),
            made_at: None,
            children: BTreeMap::new(),
        };
    }

    /// Takes an item with all in it to another name, also to another case of its own.
    pub(super) fn carry(&mut self, from: &VfsPath, to: &VfsPath) {
        let place = self.place(from);
        let node = mem::take(self.node(from));
        self.remove(from);
        *self.node(to) = Node {
            here: Here::Changed(place),
            made_at: None,
            children: node.children,
        };
    }

    /// Whether nothing is in the folder, of which `today` lists what is there now.
    pub(super) fn is_empty(&self, folder: &VfsPath, today: &[Entry]) -> bool {
        let root = folder.root_key();
        let node = self.find(folder);
        let mut gone = HashSet::new();
        for (name, child) in node.iter().flat_map(|node| &node.children) {
            match &child.here {
                Here::Changed(Place::Nothing) => {
                    gone.insert(name.as_str());
                }
                Here::Changed(_) => return false,
                Here::AsToday => {}
            }
        }
        let mut names = today.iter().filter_map(|entry| entry.path.name());
        names.all(|name| gone.contains(self.names.of_name(root, name).as_str()))
    }

    /// The folder and all in it, when that is nothing but folders this undo made there, and nothing else was ever in them.
    pub(super) fn fresh_folders(&self, folder: &VfsPath) -> Option<Vec<VfsPath>> {
        let mut open = vec![self.find(folder)?];
        let mut fresh = Vec::new();
        while let Some(node) = open.pop() {
            fresh.push(node.made_at.clone()?);
            open.extend(node.children.values());
        }
        Some(fresh)
    }

    fn find(&self, path: &VfsPath) -> Option<&Node> {
        let root = path.root_key();
        let mut node = self.roots.get(root)?;
        for name in path.segments() {
            node = node.children.get(&self.names.of_name(root, name))?;
        }
        Some(node)
    }

    fn node(&mut self, path: &VfsPath) -> &mut Node {
        let root = path.root_key();
        let mut node = self.roots.entry(root.clone()).or_default();
        for name in path.segments() {
            let key = self.names.of_name(root, name);
            node = node.children.entry(key).or_default();
        }
        node
    }
}
