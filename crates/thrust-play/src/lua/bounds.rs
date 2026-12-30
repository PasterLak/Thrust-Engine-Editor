use mlua::{Function, HookTriggers, Lua, Result, VmState};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

const PIECE: u32 = 100_000;
const MEGABYTE: usize = 1 << 20;
const MOST: usize = 512;
const WRAP: &str = "local plain, guarded, ended = pcall, xpcall, ...
local function on(...)
    ended(false)
    return ...
end
function pcall(...)
    return on(plain(...))
end
function xpcall(work, tell, ...)
    return on(guarded(work, function(...)
        if ended(true) then
            return (...)
        end
        return tell(...)
    end, ...))
end";

pub fn watch(lua: &Lua, most: u32) -> Result<Arc<AtomicU32>> {
    let pieces = Arc::new(AtomicU32::new(0));
    let place = Arc::new(Mutex::new(String::new()));
    let (count, told) = (pieces.clone(), place.clone());
    let often = HookTriggers::new().every_nth_instruction(PIECE);
    lua.set_hook(often, move |_, spot| {
        let past = count.fetch_add(1, Ordering::Relaxed);
        if past < most {
            return Ok(VmState::Continue);
        }
        let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
        if past == most {
            let name = spot.source().short_src.unwrap_or_default().into_owned();
            let line = spot.current_line().unwrap_or(1);
            *told = format!("{name}:{line}: this never ends");
        }
        Err(mlua::Error::runtime(told.clone()))
    })?;
    let count = pieces.clone();
    let ended: Function = lua.create_function(move |_, asks: bool| {
        let is_past = count.load(Ordering::Relaxed) > most;
        if asks || !is_past {
            return Ok(is_past);
        }
        let place = place.lock().unwrap_or_else(PoisonError::into_inner);
        Err(mlua::Error::runtime(place.clone()))
    })?;
    lua.load(WRAP).set_name("=thrust").call::<()>(ended)?;
    lua.set_memory_limit(MOST * MEGABYTE)?;
    Ok(pieces)
}

pub fn too_much() -> String {
    format!("the scripts need more than {MOST} MB of memory: a list or a text never stops growing")
}
