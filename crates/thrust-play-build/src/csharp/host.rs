#[allow(dead_code, unsafe_code)]
mod sharp_host {
    use ::std::ffi::{CString, OsStr, c_void};
    use ::std::path::{Path, PathBuf};
    use ::std::sync::OnceLock;
    use ::thrust_play::core::{Error, Result};
    use ::thrust_play::ecs::World;

    #[cfg(windows)]
    type Letter = u16;
    #[cfg(not(windows))]
    type Letter = u8;
    type Pointer = *mut c_void;
    type Get = unsafe extern "C" fn(Pointer, u32, u64, Pointer) -> i32;
    type Run = unsafe extern "C" fn(*mut Call);

    #[repr(C)]
    pub struct Call {
        columns: *const Pointer,
        counts: *const usize,
        seed: u64,
        world: Pointer,
        get: Get,
        orders: *const u8,
        orders_length: usize,
        error: *const u8,
        error_length: usize,
    }

    #[repr(C)]
    struct Options {
        size: usize,
        host: *const Letter,
        root: *const Letter,
    }

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct Words {
        start: *const u8,
        length: usize,
    }

    impl Words {
        pub fn of(text: &str) -> Self {
            Self {
                start: text.as_ptr(),
                length: text.len(),
            }
        }

        pub fn give(&self, text: &mut String) {
            if self.length == 0 {
                text.clear();
            } else if *self != Self::of(text) {
                let bytes = unsafe { ::std::slice::from_raw_parts(self.start, self.length) };
                *text = String::from_utf8_lossy(bytes).into_owned();
            }
        }
    }

    #[cfg(windows)]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> Pointer;
        fn GetProcAddress(library: Pointer, name: *const i8) -> Pointer;
    }

    #[cfg(not(windows))]
    unsafe extern "C" {
        fn dlopen(name: *const i8, flags: i32) -> Pointer;
        fn dlsym(library: Pointer, name: *const i8) -> Pointer;
    }

    fn letters(text: &OsStr) -> Vec<Letter> {
        #[cfg(windows)]
        let own = ::std::os::windows::ffi::OsStrExt::encode_wide(text);
        #[cfg(not(windows))]
        let own = ::std::os::unix::ffi::OsStrExt::as_bytes(text).iter().copied();
        own.chain([0]).collect()
    }

    fn failed(text: impl ::std::fmt::Display) -> Error {
        Error::new("script.runtime", format!("C#: {text}"))
    }

    fn open(path: &Path) -> Pointer {
        let name = letters(path.as_os_str());
        #[cfg(windows)]
        return unsafe { LoadLibraryW(name.as_ptr()) };
        #[cfg(not(windows))]
        return unsafe { dlopen(name.as_ptr().cast(), 2) };
    }

    fn find(library: Pointer, name: &str) -> Result<Pointer> {
        let text = CString::new(name).map_err(failed)?;
        #[cfg(windows)]
        let found = unsafe { GetProcAddress(library, text.as_ptr().cast()) };
        #[cfg(not(windows))]
        let found = unsafe { dlsym(library, text.as_ptr().cast()) };
        if found.is_null() { Err(failed(name)) } else { Ok(found) }
    }

    fn version(name: &OsStr) -> Vec<u32> {
        let name = name.to_string_lossy();
        name.split('.').filter_map(|part| part.parse().ok()).collect()
    }

    fn library(root: &Path) -> Option<PathBuf> {
        let name = if cfg!(windows) {
            "hostfxr.dll"
        } else if cfg!(target_os = "macos") {
            "libhostfxr.dylib"
        } else {
            "libhostfxr.so"
        };
        let entries = ::std::fs::read_dir(root.join("host/fxr")).ok()?.flatten();
        let newest = entries.max_by_key(|entry| version(&entry.file_name()))?;
        Some(newest.path().join(name)).filter(|path| path.is_file())
    }

    fn place() -> Result<(PathBuf, PathBuf)> {
        let program = ::std::env::current_exe().map_err(failed)?;
        let own = program.parent().unwrap_or(Path::new("")).join("dotnet");
        let config = own.join("game.runtimeconfig.json");
        if config.is_file() {
            return Ok((own, config));
        }
        #[cfg(debug_assertions)]
        return Ok((PathBuf::from(super::SHARP_ROOT), PathBuf::from(super::SHARP_CONFIG)));
        #[cfg(not(debug_assertions))]
        Err(failed("the folder `dotnet` is missing beside the game"))
    }

    fn begin() -> Result<Vec<usize>> {
        let (root, config) = place()?;
        let library = library(&root).ok_or_else(|| failed(format!("no .NET in {}", root.display())))?;
        let library = open(&library);
        if library.is_null() {
            return Err(failed("the .NET host does not load"));
        }
        let good = |code: i32, what: &str| match code {
            0..=2 => Ok(()),
            code => Err(failed(format!("{what} failed with {code:#x}"))),
        };
        let table = unsafe {
            type Start = unsafe extern "C" fn(*const Letter, *const Options, *mut Pointer) -> i32;
            type Delegate = unsafe extern "C" fn(Pointer, i32, *mut Pointer) -> i32;
            type Close = unsafe extern "C" fn(Pointer) -> i32;
            type Load = unsafe extern "system" fn(*const u8, usize, *const u8, usize, Pointer, Pointer) -> i32;
            type Function = unsafe extern "system" fn(
                *const Letter,
                *const Letter,
                *const Letter,
                Pointer,
                Pointer,
                *mut Pointer,
            ) -> i32;
            let start: Start = ::std::mem::transmute(find(library, "hostfxr_initialize_for_runtime_config")?);
            let delegate: Delegate = ::std::mem::transmute(find(library, "hostfxr_get_runtime_delegate")?);
            let close: Close = ::std::mem::transmute(find(library, "hostfxr_close")?);
            let (config, folder) = (letters(config.as_os_str()), letters(root.as_os_str()));
            let options = Options {
                size: size_of::<Options>(),
                host: ::std::ptr::null(),
                root: folder.as_ptr(),
            };
            let mut handle = ::std::ptr::null_mut();
            good(start(config.as_ptr(), &options, &mut handle), "the start of .NET")?;
            let (mut load, mut function) = (::std::ptr::null_mut(), ::std::ptr::null_mut());
            let codes = [delegate(handle, 8, &mut load), delegate(handle, 6, &mut function)];
            close(handle);
            for code in codes {
                good(code, "the entry of .NET")?;
            }
            let load: Load = ::std::mem::transmute(load);
            let function: Function = ::std::mem::transmute(function);
            let (none, bytes) = (::std::ptr::null_mut(), super::SHARP_CODE);
            let code = load(bytes.as_ptr(), bytes.len(), ::std::ptr::null(), 0, none, none);
            good(code, "loading the scripts")?;
            let kind = letters(OsStr::new(&format!("Thrust.Bridge, {}", super::SHARP_NAME)));
            let method = letters(OsStr::new("Table"));
            let mut entry = ::std::ptr::null_mut();
            let direct = usize::MAX as *const Letter;
            let code = function(kind.as_ptr(), method.as_ptr(), direct, none, none, &mut entry);
            good(code, "the entry of the scripts")?;
            let entry: unsafe extern "C" fn(*mut usize) = ::std::mem::transmute(entry);
            let mut table = vec![0; super::SHARP_RUNS];
            entry(table.as_mut_ptr());
            table
        };
        Ok(table)
    }

    pub fn call(
        index: usize,
        world: &mut World,
        columns: &[Pointer],
        counts: &[usize],
        get: Get,
        write: impl FnOnce(&mut World),
    ) -> Result<()> {
        static TABLE: OnceLock<::std::result::Result<Vec<usize>, String>> = OnceLock::new();
        let table = TABLE.get_or_init(|| begin().map_err(|error| error.to_string()));
        let table = table.as_ref().map_err(|text| Error::new("script.runtime", text.clone()))?;
        let step = world.resource::<::thrust_play::Clock>().map_or(0, |clock| clock.step);
        let mut call = Call {
            columns: columns.as_ptr(),
            counts: counts.as_ptr(),
            seed: (u64::from(step) << 16 | index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            world: ::std::ptr::from_mut(world).cast(),
            get,
            orders: ::std::ptr::null(),
            orders_length: 0,
            error: ::std::ptr::null(),
            error_length: 0,
        };
        let run: Run = unsafe { ::std::mem::transmute(table[index]) };
        let ran = &mut call;
        ::thrust_play::blocks::indexed(world, |world| {
            ran.world = ::std::ptr::from_mut(world).cast();
            unsafe { run(ran) }
        });
        if call.error_length > 0 {
            let text = unsafe { ::std::slice::from_raw_parts(call.error, call.error_length) };
            return Err(Error::new("script.error", String::from_utf8_lossy(text)));
        }
        write(world);
        if call.orders_length > 0 {
            let orders = unsafe { ::std::slice::from_raw_parts(call.orders, call.orders_length) };
            super::sharp_orders(world, orders)?;
        }
        Ok(())
    }

    pub struct Order<'a> {
        pub order: u32,
        pub part: u32,
        pub entity: u64,
        pub data: &'a [u8],
    }

    pub fn next<'a>(orders: &mut &'a [u8]) -> Option<Order<'a>> {
        let (head, rest) = orders.split_at_checked(24)?;
        let number = |from: usize| u64::from_le_bytes(::std::array::from_fn(|index| head[from + index]));
        let size = number(16) as usize;
        let data = rest.get(..size)?;
        *orders = rest.get(size.next_multiple_of(8)..)?;
        Some(Order {
            order: number(0) as u32,
            part: (number(0) >> 32) as u32,
            entity: number(8),
            data,
        })
    }

    pub fn row<T>(data: &[u8]) -> Result<T> {
        if data.len() != size_of::<T>() {
            return Err(failed("a part came with a wrong size"));
        }
        Ok(unsafe { data.as_ptr().cast::<T>().read_unaligned() })
    }

    pub fn world<'a>(world: Pointer) -> &'a World {
        unsafe { &*world.cast::<World>() }
    }

    #[repr(C)]
    struct Question {
        text: *const u8,
        length: usize,
        answer: *mut u8,
        room: usize,
        used: usize,
    }

    pub fn asked(
        world: Pointer,
        question: Pointer,
        work: impl FnOnce(&mut World, &str) -> Result<String>,
    ) -> i32 {
        let (world, question) = unsafe { (&mut *world.cast::<World>(), &mut *question.cast::<Question>()) };
        let text = unsafe { ::std::slice::from_raw_parts(question.text, question.length) };
        let (good, answer) = match work(world, &String::from_utf8_lossy(text)) {
            Ok(answer) => (1, answer),
            Err(error) => (0, error.message.to_string()),
        };
        question.used = answer.len();
        if answer.len() <= question.room {
            unsafe { ::std::ptr::copy_nonoverlapping(answer.as_ptr(), question.answer, answer.len()) };
        }
        good
    }

    #[repr(C)]
    struct Brief {
        name: *const u8,
        text: *const u8,
        name_length: u32,
        text_length: u32,
        numbers: [f32; 4],
        count: u32,
    }

    pub fn brief(world: Pointer, entity: u64, out: Pointer) -> i32 {
        let (world, brief) = unsafe { (&mut *world.cast::<World>(), &mut *out.cast::<Brief>()) };
        let words = |start: *const u8, length: u32| {
            let bytes = unsafe { ::std::slice::from_raw_parts(start, length as usize) };
            ::std::str::from_utf8(bytes).ok()
        };
        let Some(entity) = ::thrust_play::ecs::Entity::from_bits(entity) else {
            return 0;
        };
        let numbers = brief.numbers;
        let numbers = &numbers[..numbers.len().min(brief.count as usize)];
        let (name, text) = (words(brief.name, brief.name_length), words(brief.text, brief.text_length));
        let (Some(name), Some(text)) = (name, text) else {
            return 0;
        };
        match ::thrust_play::blocks::brief(world, entity, name, text, numbers) {
            Some(found) => {
                brief.numbers[..3].copy_from_slice(&found);
                1
            }
            None => 0,
        }
    }

    pub fn put<T>(row: T, out: Pointer) -> i32 {
        unsafe { out.cast::<T>().write(row) };
        1
    }
}
