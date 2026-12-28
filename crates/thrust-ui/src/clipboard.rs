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
            system::put(text);
        }
    }

    pub fn get(&self) -> String {
        let shared = if self.private { None } else { system::get() };
        shared.unwrap_or_else(|| self.own.clone()).replace("\r\n", "\n")
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod system {
    use std::ffi::c_void;
    use std::ptr::{copy_nonoverlapping, null_mut};

    const TEXT: u32 = 13;
    const MOVABLE: u32 = 2;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(window: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalFree(memory: *mut c_void) -> *mut c_void;
        fn GlobalLock(memory: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalSize(memory: *mut c_void) -> usize;
    }

    struct Open;

    impl Open {
        fn new() -> Option<Self> {
            let opened = unsafe { OpenClipboard(null_mut()) } != 0;
            opened.then_some(Self)
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    pub fn put(text: &str) {
        let Some(_open) = Open::new() else { return };
        let words: Vec<u16> = text.replace('\n', "\r\n").encode_utf16().chain([0]).collect();
        unsafe {
            EmptyClipboard();
            let memory = GlobalAlloc(MOVABLE, words.len() * 2);
            if memory.is_null() {
                return;
            }
            let place = GlobalLock(memory).cast::<u16>();
            if place.is_null() {
                GlobalFree(memory);
                return;
            }
            copy_nonoverlapping(words.as_ptr(), place, words.len());
            GlobalUnlock(memory);
            if SetClipboardData(TEXT, memory).is_null() {
                GlobalFree(memory);
            }
        }
    }

    pub fn get() -> Option<String> {
        let _open = Open::new()?;
        unsafe {
            let memory = GetClipboardData(TEXT);
            if memory.is_null() {
                return None;
            }
            let place = GlobalLock(memory).cast::<u16>();
            if place.is_null() {
                return None;
            }
            let words = std::slice::from_raw_parts(place, GlobalSize(memory) / 2);
            let end = words.iter().position(|word| *word == 0).unwrap_or(words.len());
            let text = String::from_utf16_lossy(&words[..end]);
            GlobalUnlock(memory);
            Some(text)
        }
    }
}

#[cfg(not(windows))]
mod system {
    use std::io::Write;
    use std::process::{Command, Stdio};

    const LETTERS: Option<(&str, &str)> = if cfg!(target_os = "macos") {
        Some(("LC_CTYPE", "UTF-8"))
    } else {
        None
    };
    const PUT: [&[&str]; 3] = [&["pbcopy"], &["wl-copy"], &["xclip", "-selection", "clipboard"]];
    const GET: [&[&str]; 3] = [
        &["pbpaste"],
        &["wl-paste", "-n"],
        &["xclip", "-selection", "clipboard", "-o"],
    ];

    pub fn put(text: &str) {
        for words in PUT {
            let child = Command::new(words[0])
                .args(&words[1..])
                .envs(LETTERS)
                .stdin(Stdio::piped())
                .spawn();
            if let Ok(mut child) = child {
                if let Some(mut pipe) = child.stdin.take() {
                    let _ = pipe.write_all(text.as_bytes());
                }
                let _ = child.wait();
                return;
            }
        }
    }

    pub fn get() -> Option<String> {
        GET.iter().find_map(|words| {
            let output = Command::new(words[0])
                .args(&words[1..])
                .envs(LETTERS)
                .output()
                .ok()?;
            output
                .status
                .success()
                .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
        })
    }
}
