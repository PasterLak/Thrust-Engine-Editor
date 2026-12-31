#[derive(Default)]
pub struct Clipboard {
    own: String,
    private: bool,
}

impl Clipboard {
    pub fn private() -> Self {
        Self {
            own: String::new(),
            private: true,
        }
    }

    pub fn put(&mut self, text: &str) {
        text.clone_into(&mut self.own);
        if !self.private {
            thrust_platform::set_clipboard(text);
        }
    }

    pub fn get(&self) -> String {
        let shared = if self.private {
            None
        } else {
            thrust_platform::clipboard()
        };
        shared.unwrap_or_else(|| self.own.replace("\r\n", "\n"))
    }
}
