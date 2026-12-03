use std::fs;
use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item, Table, Value, value};

use crate::Error;

/// Accepted names for the per-repository record, first match wins.
pub const FILE_NAMES: [&str; 2] = [".alu.standards.toml", "ailura.standards.toml"];

/// The record that pins the standard version a repository follows.
///
/// Mechanism only: it knows where the document lives and how to read or write a
/// key. The schema — which keys exist, what they mean, their defaults — lives in
/// [`crate::standard::adoption::Adoption`], so a key is understood in exactly one place.
///
/// The document is kept as TOML rather than a parsed struct so keys this binary
/// does not know about yet, and the comments around them, survive a rewrite.
pub struct Config {
    path: PathBuf,
    document: DocumentMut,
    created: bool,
}

impl Config {
    /// Loads the record from `root`, or prepares an empty one when absent.
    pub fn load(root: &Path) -> Result<Self, Error> {
        for name in FILE_NAMES {
            let path = root.join(name);
            if !path.is_file() {
                continue;
            }

            let text = fs::read_to_string(&path)?;
            let document = text.parse::<DocumentMut>().map_err(|err| Error::Config {
                path: path.display().to_string(),
                reason: err.to_string(),
            })?;

            return Ok(Self {
                path,
                document,
                created: false,
            });
        }

        Ok(Self {
            path: root.join(FILE_NAMES[0]),
            document: DocumentMut::new(),
            created: true,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Text at `[section].key`, or at the top-level `key` when `section` is `None`.
    pub fn text(&self, section: Option<&str>, key: &str) -> Option<&str> {
        self.item(section, key).and_then(Item::as_str)
    }

    /// Boolean at `[section].key`.
    pub fn boolean(&self, section: &str, key: &str) -> Option<bool> {
        self.item(Some(section), key).and_then(Item::as_bool)
    }

    /// String array at `[section].key`, empty when absent or not an array.
    pub fn strings(&self, section: &str, key: &str) -> Vec<String> {
        self.item(Some(section), key)
            .and_then(Item::as_array)
            .map(|array| {
                array
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn set(&mut self, key: &str, text: &str) {
        self.set_item(None, key, value(text));
    }

    pub fn set_in(&mut self, section: &str, key: &str, text: &str) {
        self.set_item(Some(section), key, value(text));
    }

    pub fn set_bool(&mut self, section: &str, key: &str, boolean: bool) {
        self.set_item(Some(section), key, value(boolean));
    }

    pub fn set_strings(&mut self, section: &str, key: &str, items: &[String]) {
        let mut array = toml_edit::Array::new();
        for item in items {
            array.push(item.as_str());
        }
        self.set_item(Some(section), key, Item::Value(Value::Array(array)));
    }

    pub fn remove_in(&mut self, section: &str, key: &str) {
        if let Some(table) = self
            .document
            .get_mut(section)
            .and_then(Item::as_table_like_mut)
        {
            table.remove(key);
        }
    }

    pub fn save(&self) -> Result<(), Error> {
        let body = self.document.to_string();
        let contents = if self.created {
            format!(
                "# Applied by ailura; see `ailura standards init`.\n\
                 # This file records how this repository adopts the GitHub standard.\n{body}"
            )
        } else {
            body
        };

        fs::write(&self.path, contents)?;
        Ok(())
    }

    fn item(&self, section: Option<&str>, key: &str) -> Option<&Item> {
        match section {
            None => self.document.get(key),
            Some(section) => self
                .document
                .get(section)
                .and_then(Item::as_table_like)
                .and_then(|table| table.get(key)),
        }
    }

    fn set_item(&mut self, section: Option<&str>, key: &str, item: Item) {
        let table = match section {
            None => self.document.as_table_mut(),
            Some(section) => ensure_table(self.document.as_table_mut(), section),
        };

        // Replacing the whole entry would drop the key's decor (the comment line
        // above it), so an existing key is updated in place and its value decor
        // is carried over.
        if let Some(existing) = table.get_mut(key) {
            let previous = existing.as_value().map(|item| item.decor().clone());
            let mut replacement = item;
            if let (Some(decor), Some(slot)) = (previous, replacement.as_value_mut()) {
                *slot.decor_mut() = decor;
            }
            *existing = replacement;
            return;
        }

        table.insert(key, item);
    }
}

fn ensure_table<'a>(table: &'a mut Table, key: &str) -> &'a mut Table {
    if !table.get(key).is_some_and(Item::is_table) {
        table.insert(key, Item::Table(Table::new()));
    }

    table
        .get_mut(key)
        .and_then(Item::as_table_mut)
        .expect("just inserted")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Config, FILE_NAMES};
    use crate::test_support::TempDir;

    #[test]
    fn an_absent_record_is_prepared_under_the_preferred_name() {
        let temp = TempDir::new();
        let config = Config::load(temp.path()).expect("load");

        assert_eq!(config.path(), temp.path().join(FILE_NAMES[0]));
        assert_eq!(config.text(None, "version"), None);
        assert!(!config.path().exists(), "loading must not write");
    }

    #[test]
    fn the_preferred_name_wins_when_both_exist() {
        let temp = TempDir::new();
        fs::write(temp.path().join(FILE_NAMES[0]), "version = \"v1.0.0\"\n").expect("write");
        fs::write(temp.path().join(FILE_NAMES[1]), "version = \"v0.0.1\"\n").expect("write");

        let config = Config::load(temp.path()).expect("load");
        assert_eq!(config.text(None, "version"), Some("v1.0.0"));
    }

    #[test]
    fn the_alternative_name_is_accepted() {
        let temp = TempDir::new();
        fs::write(temp.path().join(FILE_NAMES[1]), "version = \"v0.5.0\"\n").expect("write");

        let config = Config::load(temp.path()).expect("load");
        assert_eq!(config.path(), temp.path().join(FILE_NAMES[1]));
        assert_eq!(config.text(None, "version"), Some("v0.5.0"));
    }

    #[test]
    fn reads_text_booleans_and_arrays_by_section() {
        let temp = TempDir::new();
        fs::write(
            temp.path().join(FILE_NAMES[0]),
            "version = \"v1.0.0\"\n\n[policy]\nenabled = false\n\n[codeowners]\nowners = [\"@acme/core\", \"@acme/bots\"]\n",
        )
        .expect("write");

        let config = Config::load(temp.path()).expect("load");

        assert_eq!(config.text(None, "version"), Some("v1.0.0"));
        assert_eq!(config.boolean("policy", "enabled"), Some(false));
        assert_eq!(config.text(Some("policy"), "enabled"), None);
        assert_eq!(config.boolean("policy", "missing"), None);
        assert_eq!(
            config.strings("codeowners", "owners"),
            vec!["@acme/core".to_string(), "@acme/bots".to_string()]
        );
        assert!(config.strings("codeowners", "missing").is_empty());
    }

    #[test]
    fn unknown_keys_and_comments_survive_a_rewrite() {
        let temp = TempDir::new();
        fs::write(
            temp.path().join(FILE_NAMES[0]),
            "# keep this note\nversion = \"v0.1.0\"\nlabels = [\"bug\"]\n\n[future]\nnested = true\n",
        )
        .expect("write");

        let mut config = Config::load(temp.path()).expect("load");
        config.set("version", "v1.0.0");
        config.set("repo", "acme/standards");
        config.set_strings("codeowners", "owners", &["@acme/core".to_string()]);
        config.save().expect("save");

        let text = fs::read_to_string(config.path()).expect("read");
        assert!(text.contains("version = \"v1.0.0\""), "{text}");
        assert!(text.contains("repo = \"acme/standards\""), "{text}");
        assert!(text.contains("# keep this note"), "comment lost: {text}");
        assert!(text.contains("labels = [\"bug\"]"), "{text}");
        assert!(text.contains("[future]"), "{text}");
        assert!(text.contains("[codeowners]"), "{text}");

        let reloaded = Config::load(temp.path()).expect("reload");
        assert_eq!(reloaded.text(None, "version"), Some("v1.0.0"));
        assert_eq!(reloaded.text(None, "repo"), Some("acme/standards"));
        assert_eq!(
            reloaded.strings("codeowners", "owners"),
            vec!["@acme/core".to_string()]
        );
    }

    #[test]
    fn removing_a_key_drops_it_from_the_document() {
        let temp = TempDir::new();
        fs::write(
            temp.path().join(FILE_NAMES[0]),
            "[codeowners]\nmode = \"skip\"\nowners = [\"@acme/core\"]\n",
        )
        .expect("write");

        let mut config = Config::load(temp.path()).expect("load");
        config.remove_in("codeowners", "owners");
        config.save().expect("save");

        let text = fs::read_to_string(config.path()).expect("read");
        assert!(text.contains("mode = \"skip\""), "{text}");
        assert!(
            !text.contains("owners ="),
            "stale owners must not linger: {text}"
        );
    }

    #[test]
    fn an_invalid_record_names_the_file_and_the_problem() {
        let temp = TempDir::new();
        fs::write(temp.path().join(FILE_NAMES[0]), "version = \n").expect("write");

        let err = match Config::load(temp.path()) {
            Ok(_) => panic!("must not parse"),
            Err(err) => err,
        };

        let message = err.to_string();
        assert!(message.contains(FILE_NAMES[0]), "{message}");
    }
}
