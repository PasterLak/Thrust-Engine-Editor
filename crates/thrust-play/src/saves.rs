use crate::resource;

#[derive(Clone, Debug)]
pub struct Saves {
    pub save: String,
    pub load: String,
    pub slots: Vec<String>,
    pub names: Vec<String>,
    pub words: Vec<String>,
    pub fresh: bool,
}
resource!(Saves {
    save: String::new(),
    load: String::new(),
    slots: Vec::new(),
    names: Vec::new(),
    words: Vec::new(),
    fresh: false,
});

pub fn slot(name: &str) -> String {
    let plain = |letter: char| {
        if letter.is_alphanumeric() || matches!(letter, '-' | '_') {
            letter
        } else {
            '_'
        }
    };
    let name: String = name.trim().chars().take(40).map(plain).collect();
    if name.is_empty() { "game".into() } else { name }
}

impl Saves {
    pub fn save(&mut self, name: &str) {
        self.save = slot(name);
    }

    pub fn load(&mut self, name: &str) {
        self.load = slot(name);
    }

    pub fn has(&self, name: &str) -> bool {
        self.slots.contains(&slot(name))
    }

    pub fn remember(&mut self, name: &str, words: &str) {
        if let Some(at) = self.names.iter().position(|known| known == name) {
            if self.words[at] == words {
                return;
            }
            words.clone_into(&mut self.words[at]);
        } else {
            self.names.push(name.to_owned());
            self.words.push(words.to_owned());
        }
        self.fresh = true;
    }

    pub fn recall(&self, name: &str) -> Option<&str> {
        let at = self.names.iter().position(|known| known == name)?;
        self.words.get(at).map(String::as_str)
    }

    pub fn number(&self, name: &str) -> f32 {
        let words = self.recall(name).and_then(|words| words.parse().ok());
        words.unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_safe_file_names_and_memories_are_replaced() {
        assert_eq!(slot("../a b\\c"), "___a_b_c");
        assert_eq!(slot("  "), "game");
        let mut saves = Saves::default();
        saves.remember("best", "3");
        saves.fresh = false;
        saves.remember("best", "3");
        assert!(!saves.fresh);
        saves.remember("best", "7.5");
        assert!(saves.fresh && saves.names.len() == 1);
        assert_eq!((saves.number("best"), saves.number("worst")), (7.5, 0.0));
        assert_eq!(saves.recall("worst"), None);
    }
}
