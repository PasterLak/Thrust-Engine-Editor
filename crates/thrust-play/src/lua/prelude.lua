local base = _G
local vector, methods, getters, setters = {}, {}, {}, {}
local files, current = {}, nil
local call = function()
    return "this works only while the game runs"
end

base.load, base.loadfile, base.dofile, base.collectgarbage = nil, nil, nil, nil

local function ask(name, ...)
    local bad, a, b, c = call(name, ...)
    if bad then
        error(bad, 2)
    end
    return a, b, c
end

function base.vec(x, y, z, w)
    return setmetatable({ x = x or 0, y = y or 0, z = z, w = w }, vector)
end

local function side(from, key)
    if type(from) == "number" then
        return from
    end
    return from[key]
end

local function blend(one, two, work)
    for _, own in ipairs({ one or false, two or false }) do
        if type(own) ~= "number" and getmetatable(own) ~= vector then
            error("a vector goes only with a vector or a number", 2)
        end
    end
    local more = {}
    for _, key in ipairs({ "z", "w" }) do
        local a, b = side(one, key), side(two, key)
        more[key] = a and b and work(a, b)
    end
    return base.vec(work(side(one, "x"), side(two, "x")), work(side(one, "y"), side(two, "y")), more.z, more.w)
end

local signs = {
    __add = function(a, b) return a + b end,
    __sub = function(a, b) return a - b end,
    __mul = function(a, b) return a * b end,
    __div = function(a, b) return a / b end,
}
for name, work in pairs(signs) do
    vector[name] = function(one, two)
        return blend(one, two, work)
    end
end
vector.__index = vector
vector.__unm = function(own)
    return blend(own, -1, signs.__mul)
end
vector.__eq = function(one, two)
    return one.x == two.x and one.y == two.y and one.z == two.z and one.w == two.w
end
vector.__tostring = function(own)
    local words = {}
    for _, key in ipairs({ "x", "y", "z", "w" }) do
        words[#words + 1] = own[key] and ("%.6g"):format(own[key])
    end
    return table.concat(words, ", ")
end

function vector:length()
    return (self.x ^ 2 + self.y ^ 2 + (self.z or 0) ^ 2 + (self.w or 0) ^ 2) ^ 0.5
end

function vector:distance(other)
    return (self - other):length()
end

function vector:unit()
    local length = self:length()
    return length > 0 and self / length or self * 1
end

for name in ([[
    get set move put forward turn face follow walk_to stop_walking has_arrived trail walk steer
    run_and_jump push set_velocity jump_up hold_still bounce stay_on_screen paint
    see_through grow hide show set_picture set_figure set_frame next_frame animate mirror
    set_layer set_sparks burst write say play_sound act act_once act_over act_over_once has_acted start_track stop_track
    stop_sounds start_film stop_film film_time set_volume send random go_to_scene restart copy remove camera_height touches
    distance_to count_of mouse_at clicked holds pressed released rotate look_at turn_towards heard grounded velocity position open_menu
    close_menu tune save_game load_game has_save remember recall quit
    nearest_body body_ahead body_position pull_body throw_body from_own into_own
    set_turn turn_all rotation_of way_to spin_body mouse_on keys_way
    know forget change_fact is_true find_fact find_facts count_facts why
    think doing is_doing deed_word deed_done deed_failed grow_map
]]):gmatch("%S+") do
    methods[name] = function(own, ...)
        if type(own) ~= "table" then
            error(("write self:%s(...) with a colon"):format(name), 2)
        end
        return ask(name, ...)
    end
end
for name in ("x y z direction size words value"):gmatch("%S+") do
    getters[name], setters[name] = "get_" .. name, "set_" .. name
end
for name in ("name time delta flat"):gmatch("%S+") do
    getters[name] = "get_" .. name
end

local function kind_of(value)
    local kind = type(value)
    if kind == "number" then
        return "number"
    elseif kind == "string" then
        return "text"
    elseif kind == "boolean" then
        return "flag"
    elseif getmetatable(value) == vector and not value.w then
        return value.z and "vec3" or "vec2"
    elseif kind == "table" and not getmetatable(value) then
        for key, own in pairs(value) do
            if type(key) ~= "number" or type(own) ~= "string" then
                return nil
            end
        end
        return "list"
    end
end

local late = {}
for name in ([[
    set_turn turn_all rotation_of way_to spin_body mouse_on keys_way glide turn_slowly
    know forget change_fact is_true find_fact find_facts count_facts why
    think doing is_doing deed_word deed_done deed_failed grow_map
]]):gmatch("%S+") do
    late[name] = true
end

local function check(name, value, plain)
    if type(name) ~= "string" then
        error("every value needs a name: speed = 1", 3)
    elseif methods[name] and not plain and not late[name] then
        error(("`%s` is something a thing can do, choose another name"):format(name), 3)
    end
    local kind = kind_of(value)
    if not kind or (plain and kind:find("vec")) then
        local more = plain and "" or ", vec(x, y, z)"
        error(("`%s` can be a number, a text, true, false, a list of texts%s"):format(name, more), 3)
    end
    return kind
end

local tools = {}

local function row_of(own)
    return setmetatable({}, {
        __index = function(_, key)
            local found = own[key]
            if found == nil then
                found = methods[key]
            end
            if found ~= nil then
                return found
            elseif getters[key] then
                return ask(getters[key])
            end
            error(("`%s` is not known: add it to part { } of this script"):format(tostring(key)), 2)
        end,
        __newindex = function(_, key, value)
            if setters[key] then
                return ask(setters[key], value)
            end
            error(("`%s` is not known: add it to part { } of this script"):format(tostring(key)), 2)
        end,
    })
end

function base.part(fields)
    if not current then
        error("part { } belongs to the top of a script", 2)
    elseif current.own then
        error("a script makes only one part", 2)
    end
    fields = fields or {}
    if type(fields) ~= "table" then
        error("write part { speed = 1 }", 2)
    end
    for name, value in pairs(fields) do
        check(name, value)
    end
    current.fields, current.own = fields, setmetatable({}, { __index = { when = tools.when } })
    current.row = row_of(current.own)
    return current.own
end

local function unknown(_, key)
    error(("`%s` is not shared: write shared { %s = 0 } at the top"):format(tostring(key), tostring(key)), 2)
end

base.shared = setmetatable({}, {
    __index = unknown,
    __newindex = unknown,
    __call = function(_, values)
        if not current or type(values) ~= "table" then
            error("write shared { coins = 0 } at the top of a script", 2)
        end
        for name, value in pairs(values) do
            check(name, value, true)
            current.shared[name] = value
        end
    end,
})

function base.print(...)
    if not current then
        return ask("log", ...)
    end
end

function math.random(low, high)
    if low == nil then
        return ask("luck")
    elseif high == nil then
        low, high = 1, low
    end
    return ask("random", low, high)
end
math.randomseed = nil

local function bring(name)
    local file = files[name]
    if not file or not file.run then
        error(("there is no script `%s`"):format(tostring(name)), 2)
    elseif file.busy then
        error("scripts ask for each other in a circle", 2)
    elseif not file.ready then
        local before = current
        current, file.busy = file, true
        local good, gives = pcall(file.run)
        current, file.busy = before, false
        if not good then
            error(gives, 0)
        end
        file.ready, file.gives = true, gives
    end
    return file.gives
end

function base.require(name)
    return bring(name)
end

tools.bring, tools.shared = bring, base.shared

local waits = { __call = function()
    error("this function waits: call it on a line of its own in :when(...) or in another function that waits", 2)
end }

function base.__flow(entry, list)
    for place, work in pairs(list) do
        current.works[place] = work
    end
    return setmetatable({ entry = entry }, waits)
end

for _, name in ipairs({ "wait", "stop" }) do
    base[name] = function()
        error(("%s(...) works in Name:when(...) and in functions of the part, on a line of its own"):format(name), 2)
    end
end

for _, name in ipairs({ "glide", "turn_slowly" }) do
    methods[name] = function()
        error(("self:%s(...) waits, it works in Name:when(...)"):format(name), 2)
    end
end

local heads = { start = 0, copied = 0, step = 0, key = 1, mouse = 0, touch = 1, apart = 1, hear = 1 }

function tools.when(_, what, ...)
    local given = { ... }
    local work = table.remove(given)
    if type(what) == "function" then
        what, given = "true", { what }
    end
    if not current then
        error(":when(...) belongs to the top of a script", 2)
    elseif what ~= "true" and (not heads[what] or #given < heads[what]) then
        error("write :when(\"start\"), \"copied\", \"step\", \"key\", \"mouse\", \"touch\", \"apart\", \"hear\" or a function", 2)
    elseif type(work) ~= "table" and type(work) ~= "function" then
        error("the last value of :when(...) has to be function(self) ... end", 2)
    end
    local plain = type(work) == "function"
    current.whens[#current.whens + 1] = {
        what = what, given = given, entry = plain and 0 or work.entry, work = plain and work or nil,
    }
end

local blocks = {}
base.blocks = blocks

function blocks.text(value)
    if type(value) == "number" then
        local near = ("%.3f"):format(value):gsub("0+$", ""):gsub("%.$", "")
        return near == "-0" and "0" or near
    elseif type(value) == "boolean" then
        return value and "yes" or "no"
    end
    return tostring(value)
end

function blocks.number(value)
    if type(value) == "boolean" then
        return value and 1 or 0
    end
    return tonumber(value) or 0
end

function blocks.flag(value)
    return value == "yes" or value == "true" or value == "1"
end

function blocks.list(value)
    local list = {}
    for item in value:gmatch("[^,]+") do
        item = item:match("^%s*(.-)%s*$")
        list[#list + 1] = item ~= "" and item or nil
    end
    return list
end

function blocks.same(one, other)
    return blocks.text(one) == blocks.text(other)
end

function blocks.within(value, low, high)
    return math.min(low, high) <= value and value <= math.max(low, high)
end

function blocks.round(value)
    return value < 0 and math.ceil(value - 0.5) or math.floor(value + 0.5)
end

function blocks.divide(above, below)
    return below == 0 and 0 or above / below
end

function blocks.remainder(above, below)
    return below == 0 and 0 or above % math.abs(below)
end

function blocks.letter(place, text)
    place = blocks.round(place)
    if place < 1 or place > (utf8.len(text) or 0) then
        return ""
    end
    return utf8.char(utf8.codepoint(text, utf8.offset(text, place)))
end

local function spot(list, place)
    place = blocks.round(place)
    return list[place] and place
end

function blocks.item(list, place)
    return list[blocks.round(place)] or ""
end

function blocks.remove(list, place)
    place = spot(list, place)
    if place then
        table.remove(list, place)
    end
end

function blocks.replace(list, place, item)
    place = spot(list, place)
    if place then
        list[place] = item
    end
end

function blocks.has(list, wanted)
    for _, item in ipairs(list) do
        if item == wanted then
            return true
        end
    end
    return false
end

function tools.bind(work)
    call = work
end

function tools.place(name)
    local held, file = {}, { name = name, shared = {}, whens = {}, works = {} }
    files[name] = file
    return setmetatable({}, {
        __index = function(_, key)
            local value = held[key]
            if value == nil then
                value = base[key]
            end
            return value
        end,
        __newindex = function(_, key, value)
            if file.ready then
                local text = "`%s` would be lost when the game is saved or goes back: write `local %s`, "
                    .. "or keep it in part { } or shared { }"
                error(text:format(key, key), 2)
            end
            held[key] = value
        end,
    })
end

function tools.add(name, run)
    files[name].run = run
end

function tools.file(name)
    return files[name]
end

function tools.shape(name)
    local words = {}
    for _, list in ipairs({ "fields", "shared" }) do
        for key, value in pairs(files[name][list] or {}) do
            words[#words + 1] = list .. "." .. key .. " " .. kind_of(value)
        end
    end
    table.sort(words)
    return table.concat(words, ",")
end

return tools
