use crate::cursor::Cursor;
use std::path::PathBuf;

pub const CURSORS: bool = cfg!(windows);

pub struct Dropped {
    pub files: Vec<PathBuf>,
    pub at: [f32; 2],
}

pub fn attach() {
    system::attach();
}

pub fn poll() -> Option<Dropped> {
    system::poll()
}

pub fn show(cursor: Option<Cursor>) {
    #[cfg(windows)]
    system::show(cursor);
    #[cfg(not(windows))]
    let _ = cursor;
}

pub fn letter(key: char) -> char {
    #[cfg(windows)]
    let key = system::letter(key);
    key
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod system {
    use super::{Cursor, Dropped};
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use std::ptr::null_mut;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicIsize, Ordering};

    type Handle = *mut c_void;
    type Hook = unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize;

    const DROP: u32 = 0x0233;
    const ALL: u32 = u32::MAX;
    const DRESS: u32 = 0x0020;
    const INSIDE: isize = 1;
    const COPY: usize = 3;
    const KEY_OF_SCAN: u32 = 1;
    const SCANS: [u8; 26] = [
        0x1e, 0x30, 0x2e, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10,
        0x13, 0x1f, 0x14, 0x16, 0x2f, 0x11, 0x2d, 0x15, 0x2c,
    ];

    static WINDOW: AtomicIsize = AtomicIsize::new(0);
    static CURSOR: AtomicIsize = AtomicIsize::new(0);

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    static WAITING: Mutex<Vec<Dropped>> = Mutex::new(Vec::new());

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumThreadWindows(
            thread: u32,
            each: unsafe extern "system" fn(Handle, isize) -> i32,
            data: isize,
        ) -> i32;
        fn IsWindowVisible(window: Handle) -> i32;
        fn LoadCursorW(program: Handle, name: usize) -> Handle;
        fn SetCursor(cursor: Handle) -> Handle;
        fn GetCapture() -> Handle;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn WindowFromPoint(point: Point) -> Handle;
        fn GetKeyboardLayout(thread: u32) -> Handle;
        fn MapVirtualKeyExW(code: u32, kind: u32, layout: Handle) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetModuleHandleW(name: *const u16) -> Handle;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn RevokeDragDrop(window: Handle) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn DragAcceptFiles(window: Handle, accept: i32);
        fn DragQueryFileW(drop: Handle, index: u32, name: *mut u16, room: u32) -> u32;
        fn DragQueryPoint(drop: Handle, point: *mut [i32; 2]) -> i32;
        fn DragFinish(drop: Handle);
    }

    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(window: Handle, hook: Hook, id: usize, data: usize) -> i32;
        fn DefSubclassProc(window: Handle, message: u32, first: usize, second: isize) -> isize;
    }

    unsafe extern "system" fn hook(
        window: Handle,
        message: u32,
        first: usize,
        second: isize,
        _id: usize,
        _data: usize,
    ) -> isize {
        let cursor = CURSOR.load(Ordering::Relaxed);
        if message == DRESS && second & 0xffff == INSIDE && cursor != 0 {
            unsafe { SetCursor(cursor as Handle) };
            return 1;
        }
        if message != DROP {
            return unsafe { DefSubclassProc(window, message, first, second) };
        }
        let drop = first as Handle;
        let mut point = [0; 2];
        let mut files = Vec::new();
        unsafe {
            DragQueryPoint(drop, &raw mut point);
            for index in 0..DragQueryFileW(drop, ALL, null_mut(), 0) {
                let length = DragQueryFileW(drop, index, null_mut(), 0);
                let mut name = vec![0; length as usize + 1];
                DragQueryFileW(drop, index, name.as_mut_ptr(), length + 1);
                files.push(PathBuf::from(OsString::from_wide(&name[..length as usize])));
            }
            DragFinish(drop);
        }
        if let Ok(mut waiting) = WAITING.lock() {
            waiting.push(Dropped {
                files,
                at: point.map(|side| side as f32),
            });
        }
        0
    }

    unsafe extern "system" fn each(window: Handle, _data: isize) -> i32 {
        unsafe {
            if IsWindowVisible(window) != 0 {
                listen(window);
            }
        }
        1
    }

    unsafe fn listen(window: Handle) {
        unsafe {
            RevokeDragDrop(window);
            DragAcceptFiles(window, 1);
            WINDOW.store(window as isize, Ordering::Relaxed);
            SetWindowSubclass(window, hook, 1, 0);
        }
    }

    fn load(cursor: Cursor) -> Handle {
        let name = match cursor {
            Cursor::Arrow => 32512,
            Cursor::Text => 32513,
            Cursor::Wide => 32644,
            Cursor::High => 32645,
            Cursor::Move => 32646,
            Cursor::Hand => 32649,
            Cursor::Plus => {
                let library: Vec<u16> = "ole32.dll\0".encode_utf16().collect();
                return unsafe { LoadCursorW(GetModuleHandleW(library.as_ptr()), COPY) };
            }
        };
        unsafe { LoadCursorW(null_mut(), name) }
    }

    fn is_under_mouse() -> bool {
        let window = WINDOW.load(Ordering::Relaxed) as Handle;
        let mut point = Point::default();
        unsafe {
            GetCursorPos(&raw mut point);
            !window.is_null() && (GetCapture() == window || WindowFromPoint(point) == window)
        }
    }

    pub fn show(cursor: Option<Cursor>) {
        let own = cursor.filter(|cursor| *cursor != Cursor::Arrow).map(load);
        let own = own.unwrap_or(null_mut());
        let before = CURSOR.swap(own as isize, Ordering::Relaxed);
        if let Some(cursor) = cursor
            && before != own as isize
            && is_under_mouse()
        {
            unsafe { SetCursor(load(cursor)) };
        }
    }

    fn letter_in(key: char, layout: Handle) -> char {
        let index = (key as usize).wrapping_sub('a' as usize);
        let Some(scan) = SCANS.get(index) else { return key };
        let code = unsafe { MapVirtualKeyExW(u32::from(*scan), KEY_OF_SCAN, layout) };
        let own = char::from_u32(code).filter(char::is_ascii_uppercase);
        own.map_or(key, |own| own.to_ascii_lowercase())
    }

    pub fn letter(key: char) -> char {
        letter_in(key, unsafe { GetKeyboardLayout(0) })
    }

    pub fn attach() {
        unsafe { EnumThreadWindows(GetCurrentThreadId(), each, 0) };
    }

    pub fn poll() -> Option<Dropped> {
        WAITING.lock().ok()?.pop()
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::path::Path;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn CreateWindowExW(
                more: u32,
                class: *const u16,
                name: *const u16,
                style: u32,
                x: i32,
                y: i32,
                wide: i32,
                high: i32,
                above: Handle,
                menu: Handle,
                program: Handle,
                data: Handle,
            ) -> Handle;
            fn SendMessageW(window: Handle, message: u32, first: usize, second: isize) -> isize;
            fn DestroyWindow(window: Handle) -> i32;
            fn GetCursor() -> Handle;
            fn GetKeyboardLayoutList(room: i32, layouts: *mut Handle) -> i32;
        }

        #[test]
        fn a_shortcut_follows_the_letter_printed_on_the_key() {
            const GERMAN: usize = 0x07;
            const ENGLISH: usize = 0x09;
            const RUSSIAN: usize = 0x19;
            let mut layouts = [null_mut(); 16];
            let count = unsafe { GetKeyboardLayoutList(16, layouts.as_mut_ptr()) };
            for layout in &layouts[..count as usize] {
                let own = "zyc".chars().map(|key| letter_in(key, *layout));
                let own: String = own.collect();
                match (*layout as usize >> 16) & 0x3ff {
                    GERMAN => assert_eq!(own, "yzc"),
                    ENGLISH | RUSSIAN => assert_eq!(own, "zyc"),
                    _ => {}
                }
            }
        }

        #[test]
        fn every_cursor_is_there() {
            for cursor in [
                Cursor::Arrow,
                Cursor::Hand,
                Cursor::Text,
                Cursor::Wide,
                Cursor::High,
                Cursor::Move,
                Cursor::Plus,
            ] {
                assert!(!load(cursor).is_null(), "{cursor:?}");
            }
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GlobalAlloc(flags: u32, size: usize) -> Handle;
        }

        #[test]
        fn files_dropped_on_a_window_arrive_with_their_place() {
            const HEAD: usize = 20;
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let names: Vec<u16> = "C:\\a b\\лампа.glb\0C:\\c.png\0\0".encode_utf16().collect();
            let zero = null_mut();
            unsafe {
                let window = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    null_mut(),
                    0,
                    0,
                    0,
                    400,
                    300,
                    zero,
                    zero,
                    zero,
                    zero,
                );
                assert!(!window.is_null());
                listen(window);
                let drop = GlobalAlloc(0x40, HEAD + names.len() * 2);
                drop.cast::<[u32; 5]>()
                    .write_unaligned([HEAD as u32, 30, 40, 0, 1]);
                let place = drop.cast::<u8>().add(HEAD).cast::<u16>();
                names.as_ptr().copy_to_nonoverlapping(place, names.len());
                SendMessageW(window, DROP, drop as usize, 0);
                show(Some(Cursor::Plus));
                assert_eq!(SendMessageW(window, DRESS, 0, INSIDE), 1);
                assert_eq!(GetCursor(), load(Cursor::Plus));
                show(Some(Cursor::Arrow));
                SendMessageW(window, DRESS, 0, INSIDE);
                assert_ne!(GetCursor(), load(Cursor::Plus));
                DestroyWindow(window);
            }
            let dropped = poll().unwrap();
            assert_eq!(
                dropped.files,
                [Path::new("C:\\a b\\лампа.glb"), Path::new("C:\\c.png")]
            );
            assert_eq!(dropped.at, [30.0, 40.0]);
            assert!(poll().is_none());
        }
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod system {
    use super::Dropped;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, NSObject, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSString, ns_string};
    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};

    type Take = unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> Bool;

    static WAITING: Mutex<Vec<Dropped>> = Mutex::new(Vec::new());
    static FORMER: OnceLock<Imp> = OnceLock::new();

    unsafe fn read(drag: &AnyObject) -> Option<Dropped> {
        unsafe {
            let board: Retained<NSObject> = msg_send![drag, draggingPasteboard];
            let kind = ns_string!("NSFilenamesPboardType");
            let names: Option<Retained<NSArray<NSString>>> = msg_send![&*board, propertyListForType: kind];
            let files = names?
                .iter()
                .map(|name| PathBuf::from(name.to_string()))
                .collect();
            let window: Option<Retained<NSObject>> = msg_send![drag, draggingDestinationWindow];
            let window = window?;
            let view: Option<Retained<NSObject>> = msg_send![&*window, contentView];
            let view = view?;
            let place: NSPoint = msg_send![drag, draggingLocation];
            let none: Option<&NSObject> = None;
            let place: NSPoint = msg_send![&*view, convertPoint: place, fromView: none];
            let bounds: NSRect = msg_send![&*view, bounds];
            let from_top: Bool = msg_send![&*view, isFlipped];
            let scale: f64 = msg_send![&*window, backingScaleFactor];
            let down = if from_top.as_bool() {
                place.y
            } else {
                bounds.size.height - place.y
            };
            let at = [place.x, down].map(|side| (side * scale) as f32);
            Some(Dropped { files, at })
        }
    }

    unsafe extern "C-unwind" fn take(owner: &AnyObject, name: Sel, drag: &AnyObject) -> Bool {
        if let (Some(dropped), Ok(mut waiting)) = (unsafe { read(drag) }, WAITING.lock()) {
            waiting.push(dropped);
        }
        let Some(former) = FORMER.get() else {
            return Bool::YES;
        };
        unsafe { std::mem::transmute::<Imp, Take>(*former)(owner, name, drag) }
    }

    unsafe fn listen(class: &AnyClass) {
        let Some(method) = class.instance_method(sel!(performDragOperation:)) else {
            return;
        };
        FORMER.get_or_init(|| unsafe { method.set_implementation(std::mem::transmute::<Take, Imp>(take)) });
    }

    pub fn attach() {
        unsafe {
            let app: Retained<NSObject> = msg_send![class!(NSApplication), sharedApplication];
            let windows: Retained<NSArray<NSObject>> = msg_send![&*app, windows];
            for window in windows.iter() {
                let owner: Option<Retained<NSObject>> = msg_send![&*window, delegate];
                if let Some(owner) = owner {
                    listen(owner.class());
                }
            }
        }
    }

    pub fn poll() -> Option<Dropped> {
        WAITING.lock().ok()?.pop()
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    pub fn attach() {}

    pub fn poll() -> Option<super::Dropped> {
        None
    }
}
