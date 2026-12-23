//! The files of a repository as a tree. Pure, and quick enough for the 100,000 entries GitHub sends
//! at most.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use gpui::SharedString;
use sdi_client::models::RepoTree;

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub path: SharedString,
    pub name: SharedString,
    pub is_dir: bool,
    pub size: i64,
    /// How many folders it is in.
    pub depth: usize,
    /// Places in [`Tree::nodes`], folders first.
    pub children: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub roots: Vec<usize>,
    by_path: HashMap<SharedString, usize>,
    /// The commit the last scan read.
    pub commit: SharedString,
    /// GitHub left entries out: a path that is not here may still exist.
    pub truncated: bool,
}

pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// Every folder over a path, the outermost first: `a/b/c` is in `a` and `a/b`.
pub fn folders_over(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(ix, _)| &path[..ix])
}

impl Tree {
    pub fn of(repo: &RepoTree) -> Self {
        let mut tree = Self {
            commit: repo.commit_sha.clone().into(),
            truncated: repo.truncated,
            ..Self::default()
        };
        for entry in &repo.entries {
            // A cut tree can miss the folder of a file that it has.
            for folder in folders_over(&entry.path) {
                tree.add(folder, true, 0);
            }
            tree.add(&entry.path, entry.is_dir, entry.size);
        }
        for ix in 0..tree.nodes.len() {
            match tree.by_path.get(parent(&tree.nodes[ix].path)).copied() {
                Some(folder) => tree.nodes[folder].children.push(ix),
                None => tree.roots.push(ix),
            }
        }
        let keys: Vec<(bool, String)> = tree.nodes.iter().map(|n| (!n.is_dir, n.name.to_lowercase())).collect();
        let order = |a: &usize, b: &usize| {
            keys[*a]
                .0
                .cmp(&keys[*b].0)
                .then_with(|| natural(&keys[*a].1, &keys[*b].1))
        };
        tree.roots.sort_by(order);
        for node in &mut tree.nodes {
            node.children.sort_by(order);
        }
        tree
    }

    fn add(&mut self, path: &str, is_dir: bool, size: i64) {
        if path.is_empty() || self.by_path.contains_key(path) {
            return;
        }
        let path = SharedString::from(path.to_owned());
        self.by_path.insert(path.clone(), self.nodes.len());
        self.nodes.push(Node {
            name: path.rsplit('/').next().unwrap_or_default().to_owned().into(),
            is_dir,
            size,
            depth: path.matches('/').count(),
            children: Vec::new(),
            path,
        });
    }

    pub fn get(&self, path: &str) -> Option<&Node> {
        self.by_path.get(path).map(|ix| &self.nodes[*ix])
    }

    /// What is in a folder; an empty path is the root. `None` when it is no folder.
    pub fn inside(&self, path: &str) -> Option<Vec<&Node>> {
        let places = if path.is_empty() {
            &self.roots
        } else {
            &self.get(path).filter(|node| node.is_dir)?.children
        };
        Some(places.iter().map(|ix| &self.nodes[*ix]).collect())
    }

    /// The README of a folder.
    pub fn readme(&self, folder: &str) -> Option<SharedString> {
        let is_readme = |name: &str| matches!(name.to_lowercase().as_str(), "readme.md" | "readme.markdown");
        let found = self
            .inside(folder)?
            .into_iter()
            .find(|n| !n.is_dir && is_readme(&n.name))?;
        Some(found.path.clone())
    }

    /// The lines of the tree from top to bottom, as places in [`Tree::nodes`]: what is in the `open`
    /// folders, or everything with `typed` in its path and the folders it is in.
    pub fn lines(&self, open: &HashSet<SharedString>, typed: &str) -> Vec<usize> {
        let typed = typed.trim().to_lowercase();
        let found = (!typed.is_empty()).then(|| {
            let mut found = HashSet::new();
            for (ix, node) in self.nodes.iter().enumerate() {
                if node.path.to_lowercase().contains(&typed) {
                    found.insert(ix);
                    found.extend(folders_over(&node.path).filter_map(|folder| self.by_path.get(folder)));
                }
            }
            found
        });
        let mut lines = Vec::new();
        let mut next: Vec<usize> = self.roots.iter().rev().copied().collect();
        while let Some(ix) = next.pop() {
            let node = &self.nodes[ix];
            let shown = match &found {
                Some(found) => {
                    if !found.contains(&ix) {
                        continue;
                    }
                    true
                }
                None => open.contains(&node.path),
            };
            lines.push(ix);
            if shown {
                next.extend(node.children.iter().rev());
            }
        }
        lines
    }
}

/// Names as people order them: `v2` before `v10`.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (Some(x), Some(y)) = (a.peek().copied(), b.peek().copied()) else {
            return a.peek().is_some().cmp(&b.peek().is_some());
        };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let number = |of: &mut std::iter::Peekable<std::str::Chars>| {
                let mut n = 0_u64;
                while let Some(digit) = of.peek().and_then(|c| c.to_digit(10)) {
                    n = n.saturating_mul(10).saturating_add(digit.into());
                    of.next();
                }
                n
            };
            match number(&mut a).cmp(&number(&mut b)) {
                Ordering::Equal => continue,
                other => return other,
            }
        }
        if x != y {
            return x.cmp(&y);
        }
        a.next();
        b.next();
    }
}

#[cfg(test)]
mod tests {
    use sdi_client::models::RepoTreeEntry;

    use super::*;

    fn tree(paths: &[&str]) -> Tree {
        let entry = |path: &&str| RepoTreeEntry {
            path: path.trim_end_matches('/').to_owned(),
            is_dir: path.ends_with('/'),
            ..Default::default()
        };
        Tree::of(&RepoTree {
            entries: paths.iter().map(entry).collect(),
            ..Default::default()
        })
    }

    fn lines(tree: &Tree, open: &[&str], typed: &str) -> Vec<String> {
        let open = open.iter().map(|path| SharedString::from((*path).to_owned())).collect();
        let lines = tree.lines(&open, typed);
        lines.into_iter().map(|ix| tree.nodes[ix].path.to_string()).collect()
    }

    #[test]
    fn folders_come_first_and_numbers_count() {
        let tree = tree(&["b.rs", "A.rs", "v10.sql", "v2.sql", "src/", "src/main.rs", "docs/"]);
        assert_eq!(
            lines(&tree, &[], ""),
            ["docs", "src", "A.rs", "b.rs", "v2.sql", "v10.sql"]
        );
        assert_eq!(lines(&tree, &["src"], "")[..3], ["docs", "src", "src/main.rs"]);
    }

    #[test]
    fn a_folder_the_answer_left_out_is_there() {
        let tree = tree(&["a/b/c.rs"]);
        assert_eq!(lines(&tree, &["a", "a/b"], ""), ["a", "a/b", "a/b/c.rs"]);
        assert_eq!(tree.get("a/b").map(|n| (n.is_dir, n.depth)), Some((true, 1)));
        assert!(tree.inside("a/b/c.rs").is_none() && tree.inside("").is_some());
    }

    #[test]
    fn a_search_shows_what_it_finds_in_its_folders() {
        let tree = tree(&["src/", "src/api/", "src/api/users.rs", "src/main.rs", "README.md"]);
        assert_eq!(lines(&tree, &[], "USERS"), ["src", "src/api", "src/api/users.rs"]);
        assert!(lines(&tree, &[], "nothing").is_empty());
        assert_eq!(tree.readme("").as_deref(), Some("README.md"));
        assert_eq!(tree.readme("src"), None);
    }

    #[test]
    fn folders_over_a_path_are_named_from_the_outside() {
        assert_eq!(folders_over("a/b/c").collect::<Vec<_>>(), ["a", "a/b"]);
        assert_eq!(folders_over("c").count(), 0);
        assert_eq!((parent("a/b"), parent("a")), ("a", ""));
    }
}
