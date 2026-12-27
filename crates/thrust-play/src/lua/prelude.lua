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
    run_and_jump push set_velocity jump_up fall_over hold_still bounce stay_on_screen paint
    see_through grow hide show set_picture set_figure set_frame next_frame animate mirror
    set_layer set_sparks burst write say play_sound act act_once act_over act_over_once has_acted start_track stop_track
    stop_sounds start_film stop_film film_time set_volume send random go_to_scene restart copy remove camera_height touches
    distance_to count_of mouse_at clicked holds pressed released rotate look_at turn_towards heard grounded velocity position open_menu
    close_menu tune save_game load_game has_save remember recall quit
    nearest_body body_ahead body_position pull_body throw_body from_own into_own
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
    end
end

local function check(name, value, plain)
    if type(name) ~= "string" then
        error("every value needs a name: speed = 1", 3)
    elseif methods[name] then
        error(("`%s` is something a thing can do, choose another name"):format(name), 3)
    end
    local kind = kind_of(value)
    if not kind or (plain and kind:find("vec")) then
        local more = plain and "" or " or vec(x, y, z)"
        error(("`%s` can be a number, a text, true, false%s"):format(name, more), 3)
    end
    return kind
end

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
    current.fields, current.own = fields, {}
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

local tools = { bring = bring, shared = base.shared }

function tools.bind(work)
    call = work
end

function tools.place(name)
    local held, file = {}, { name = name, shared = {} }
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
