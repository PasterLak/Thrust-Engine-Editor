local tools, pcall = ..., pcall
local base, methods, vector, ask = tools.base, tools.methods, tools.vector, tools.ask
local text = base.blocks.text
local kit, thing, deeds = {}, {}, {}
local axes, near = tools.axes, tools.short
local mine, on = nil, function()
    return "this works only while the game runs"
end
base.kit = kit
kit.common = tools.common

function tools.hands(work, row)
    on, mine = work, row
end

function base.__calm()
    tools.calm()
end

local function is_thing(value)
    return getmetatable(value) == thing
end

function base.__thing(id)
    return setmetatable({ id = id }, thing)
end

local function deed(name)
    local own = deeds[name]
    if not own then
        own = function(other, ...)
            local bad, found, self = on(other.id, name, ...)
            if bad then
                error(bad, 2)
            elseif self then
                return methods[name](mine, ...)
            end
            return found
        end
        deeds[name] = own
    end
    return own
end

local side = {}

local function part_of(other, key)
    local paths = rawget(other, key)
    if not paths then
        paths = setmetatable({ id = rawget(other, "id"), part = key .. "." }, side)
        rawset(other, key, paths)
    end
    return paths
end

side.__index = function(own, key)
    local path = rawget(own, "part") .. key
    local bad, found, self = on(rawget(own, "id"), "=own", path)
    if bad then
        error(bad, 2)
    elseif self then
        return mine[found]
    end
    return type(found) == "string" and kit.unpacked(found, own, key) or found
end

side.__newindex = function(own, key, value)
    if is_thing(value) then
        value = tostring(value)
    end
    value = kit.packed(value) or value
    local path = rawget(own, "part") .. key
    local bad, found, self = on(rawget(own, "id"), "=put", path, value)
    if bad then
        error(bad, 2)
    elseif self then
        mine[found] = value
    end
end

thing.__index = function(other, key)
    local axis = axes[key] and near.see(rawget(other, "id"), axes[key])
    if axis then
        return axis
    end
    if methods[key] then
        return deed(key)
    elseif type(key) == "string" and key:find("^%u") then
        return part_of(other, key)
    end
    local bad, found, self = on(rawget(other, "id"), "=get", key)
    if bad then
        error(bad, 2)
    elseif self then
        found = mine[key]
    end
    return type(found) == "string" and kit.unpacked(found, other, key) or found
end

thing.__newindex = function(other, key, value)
    if axes[key] and near.lay(rawget(other, "id"), axes[key], value) then
        return
    end
    if is_thing(value) then
        value = tostring(value)
    end
    --watch kit.foreign(key, value)
    value = kit.packed(value) or value
    local bad, _, self = on(rawget(other, "id"), "=set", key, value)
    if bad then
        error(bad, 2)
    elseif self then
        mine[key] = value
    end
end

thing.__eq = function(one, two)
    return rawget(one, "id") == rawget(two, "id")
end

thing.__tostring = function(other)
    local bad, found, self = on(rawget(other, "id"), "=get", "name")
    return bad and "nothing" or self and mine.name or found
end

function kit.text(value)
    if value == nil then
        return "nothing"
    elseif type(value) == "boolean" then
        return value and "true" or "false"
    elseif type(value) == "table" and not getmetatable(value) then
        local words = {}
        for place, item in ipairs(value) do
            words[place] = kit.text(item)
        end
        return table.concat(words, ", ")
    end
    return text(value)
end

function kit.held(value)
    if type(value) == "number" then
        return math.type(value) == "integer" and tostring(value) or ("%.7g"):format(value)
    end
    return kit.packed(value) or value
end

local function opened(value, list, place)
    if type(value) == "string" then
        local number = tonumber(value)
        if number and kit.held(number) == value then
            return number
        end
        return kit.unpacked(value, list, place)
    end
    return value
end
kit.opened, kit.is_thing = opened, is_thing

local function called(own, name)
    own = tostring(own)
    return own == name or own:match("^(.*) %d+$") == name
end

function kit.same(one, two)
    if one == two then
        return true
    elseif is_thing(one) then
        return type(two) == "string" and called(one, two)
    elseif is_thing(two) then
        return type(one) == "string" and called(two, one)
    elseif type(one) == "number" and type(two) == "string" then
        return kit.held(one) == two
    elseif type(one) == "string" and type(two) == "number" then
        return kit.held(two) == one
    elseif kit.packed(one) or kit.packed(two) then
        return (kit.packed(one) or one) == (kit.packed(two) or two)
    end
    return false
end

local function listed(list, level)
    if type(list) ~= "table" or getmetatable(list) then
        error(("a list is expected here, not %s"):format(kit.text(list)), (level or 2) + 1)
    end
    return list
end

function kit.has(list, wanted)
    for _, item in ipairs(listed(list)) do
        if kit.same(item, wanted) then
            return true
        end
    end
    return false
end

local function spot(list, place, more)
    listed(list, 3)
    place = type(place) == "number" and math.floor(place + 0.5) or 0
    if place < 1 or place > #list + (more or 0) then
        local count = #list == 1 and "1 item" or ("%d items"):format(#list)
        error(("the list has %s, there is no item %s"):format(count, kit.text(place)), 3)
    end
    return place
end

function kit.item(list, place)
    place = spot(list, place)
    return opened(list[place], list, place)
end

function kit.put(list, place, value)
    list[spot(list, place, 1)] = kit.held(value)
    kit.changed(list)
end

function kit.add(list, value)
    listed(list)
    list[#list + 1] = kit.held(value)
    kit.changed(list)
end

function kit.remove(list, wanted)
    if is_thing(list) then
        return list:remove()
    end
    for place, item in ipairs(listed(list)) do
        if kit.same(item, wanted) then
            local found = table.remove(list, place)
            kit.changed(list)
            return found
        end
    end
end

function kit.remove_at(list, place)
    table.remove(list, spot(list, place))
    kit.changed(list)
end

function kit.clear(list)
    listed(list)
    for place = #list, 1, -1 do
        list[place] = nil
    end
    kit.changed(list)
end

function kit.count(value)
    if type(value) == "table" and not getmetatable(value) then
        return #value
    end
    return value.count
end

function kit.length(value)
    if type(value) == "string" then
        return utf8.len(value) or #value
    elseif getmetatable(value) == vector then
        return value:length()
    end
    return #listed(value)
end

function kit.all_of(list)
    local copy = {}
    for place, item in ipairs(listed(list)) do
        copy[place] = opened(item, list, place)
    end
    return copy
end

function kit.where(list, test)
    local found = {}
    for _, item in ipairs(kit.all_of(list)) do
        if test(item) then
            found[#found + 1] = item
        end
    end
    return found
end

function kit.number(value)
    local found = type(value) == "boolean" and (value and 1 or 0) or tonumber(value)
    if not found then
        error(("`%s` is not a number"):format(kit.text(value)), 2)
    end
    return found
end

function base.blocks.limit(value, low, high)
    return math.max(low, math.min(high, value))
end

function base.blocks.mix(one, other, share)
    return one + (other - one) * share
end

function base.blocks.closer(now, goal, step)
    step = math.abs(step)
    return math.abs(goal - now) <= step and goal or now + (goal > now and step or -step)
end

function base.blocks.pick(list)
    local count = #listed(list)
    if count == 0 then
        error("the list to pick from is empty", 2)
    end
    local place = math.random(count)
    return opened(list[place], list, place)
end

function kit.round(value)
    return math.floor(value + 0.5)
end

function kit.sqrt(value)
    return math.max(value, 0) ^ 0.5
end

function kit.sin(degrees)
    return math.sin(math.rad(degrees))
end

function kit.cos(degrees)
    return math.cos(math.rad(degrees))
end

function kit.asin(share)
    return math.deg(math.asin(math.max(-1, math.min(share, 1))))
end

function kit.atan2(up, along)
    return math.deg(math.atan2(up, along))
end

function kit.print(value)
    base.print(kit.text(value))
end

tools.told = {}

local function broken(from, text)
    local _, at = pcall(error, "", 4 + from)
    if at == "" or at:find("^thrust:") then
        _, at = pcall(error, "", 4)
    end
    local key = at .. text:match("^`[^`]*` %a+")
    local time, last = tools.time(), tools.told[key]
    if not last or time >= last + 1 then
        tools.told[key] = time
        ask("=broken", at .. text)
    end
end

function kit.guard(text, from, test, ...)
    local good, found = pcall(test)
    if good and found then
        return
    end
    local now, given = {}, table.pack(...)
    for place = 1, given.n, 2 do
        now[#now + 1] = ("%s is %s"):format(given[place], kit.text(given[place + 1]))
    end
    broken(from, #now > 0 and ("%s, but %s"):format(text, table.concat(now, ", ")) or text)
end

function kit.within(name, value, low, high)
    if type(value) == "number" and (value < low or value > high) then
        broken(0, ("`%s` goes from %s to %s, but it became %s"):format(name, low, high, kit.text(value)))
    end
end

function kit.bound(name, low, high)
    tools.bound(name, low, high)
end

function kit.foreign(key, value)
    local low, high = tools.bounds_of(key)
    if low then
        kit.within(key:match("[^.]*$"), value, low, high)
    end
end

local gave

function kit.give(value)
    gave = value
end

function kit.gave()
    local value = gave
    gave = nil
    return value
end

function kit.ask(own, list)
    local place = methods.ask(own, listed(list))
    if place then
        return place > 0 and opened(list[place]) or ""
    end
end

function kit.pick(own, list, fits)
    local shown, places = {}, {}
    for place, item in ipairs(list) do
        if fits[place] then
            shown[#shown + 1], places[#places + 1] = item, place
        end
    end
    local place = methods.ask(own, shown)
    return place and (places[place] or 0)
end

function kit.who(value)
    if is_thing(value) then
        return ("\1%d"):format(rawget(value, "id"))
    elseif value == nil then
        error("this thing is nothing: there is no such thing", 2)
    end
    return tostring(value)
end

function kit.word(value)
    return ask("fact_word", kit.text(value))
end

local function made(id)
    return id and base.__thing(id)
end

function kit.me()
    return made(near.see(0, 5))
end

function kit.nearest(name)
    if type(name) == "table" and not is_thing(name) then
        local best, least
        for _, one in ipairs(name) do
            local far = ask("distance_to", kit.who(one))
            if far and (not least or far < least) then
                best, least = one, far
            end
        end
        return best
    end
    return made(near.seek(kit.who(name)))
end

kit.beside = setmetatable({}, {
    __index = function(_, key)
        local bad, found = near.get(key)
        if not bad then
            return type(found) == "string" and kit.unpacked(found, kit.beside, key) or found
        end
        bad, found = on(ask("own_id"), "=own", key)
        if bad then
            error(bad, 2)
        end
        return type(found) == "string" and kit.unpacked(found, kit.beside, key) or found
    end,
    __newindex = function(_, key, value)
        --watch kit.foreign(key, value)
        if is_thing(value) then
            value = tostring(value)
        end
        value = kit.packed(value) or value
        if not near.set(key, value) then
            return
        end
        local bad = on(ask("own_id"), "=put", key, value)
        if bad then
            error(bad, 2)
        end
    end,
})

function kit.thing(name)
    local found = made(near.seek(kit.who(name)))
    if not found then
        error(("there is no `%s` in the scene"):format(kit.text(name)), 2)
    end
    return found
end

function kit.all(name)
    local list = ask("all_ids", kit.who(name))
    for place, id in ipairs(list) do
        list[place] = made(id)
    end
    return list
end

base.thing, base.nearest, base.all = kit.thing, kit.nearest, kit.all
