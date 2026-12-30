local tools, pcall = ..., pcall
local vector, methods = tools.vector, tools.methods
local base, kit, record = tools.base, tools.base.kit, {}
local read, count = {}, 0
local MOST, DEEPEST = 1000, 20
local array, homes = {}, setmetatable({}, { __mode = "k" })

local function is_record(value)
    return getmetatable(value) == record
end

local signs = { ['"'] = '\\"', ["\\"] = "\\\\", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t" }
local plain = { n = "\n", r = "\r", t = "\t", b = "\b", f = "\f" }

local function quoted(text)
    return '"' .. text:gsub('[%c"\\]', function(sign)
        return signs[sign] or ("\\u%04x"):format(sign:byte())
    end) .. '"'
end

local function packed(value, level)
    local kind = type(value)
    if level > DEEPEST then
        error("records lie too deep inside each other", 0)
    elseif kind == "number" then
        return value ~= value and "0" or kit.held(value)
    elseif kind == "string" then
        return quoted(value)
    elseif kind == "boolean" then
        return value and "true" or "false"
    elseif kind == "table" and getmetatable(value) == vector then
        local words = {}
        for place, axis in ipairs({ value.x, value.y, value.z, value.w }) do
            words[place] = kit.held(axis)
        end
        return '{"vec":[' .. table.concat(words, ",") .. "]}"
    elseif kind ~= "table" or (getmetatable(value) or array) ~= array then
        error("a record holds numbers, texts, true, false, vectors, lists and records", 0)
    end
    local words = {}
    if getmetatable(value) == array then
        for place, item in ipairs(value) do
            words[place] = packed(item, level + 1)
        end
        return "[" .. table.concat(words, ",") .. "]"
    end
    local names = {}
    for name in pairs(value) do
        names[#names + 1] = name
    end
    table.sort(names)
    for place, name in ipairs(names) do
        words[place] = quoted(name) .. ":" .. packed(value[name], level + 1)
    end
    return "{" .. table.concat(words, ",") .. "}"
end

local value_at

local function gap(text, at)
    return text:match("^%s*()", at)
end

local function text_at(text, at)
    local words, from = {}, at + 1
    while true do
        local stop = text:find('["\\]', from)
        if not stop then
            error("open", 0)
        end
        words[#words + 1] = text:sub(from, stop - 1)
        if text:sub(stop, stop) == '"' then
            return table.concat(words), stop + 1
        end
        local sign = text:sub(stop + 1, stop + 1)
        if sign == "u" then
            words[#words + 1] = utf8.char(tonumber(text:sub(stop + 2, stop + 5), 16) or 63)
            from = stop + 6
        else
            words[#words + 1], from = plain[sign] or sign, stop + 2
        end
    end
end

local function many_at(text, at, close, level, one)
    at = gap(text, at + 1)
    if text:sub(at, at) == close then
        return at + 1
    end
    while true do
        at = gap(text, one(at, level + 1))
        local sign = text:sub(at, at)
        if sign == close then
            return at + 1
        elseif sign ~= "," then
            error("comma", 0)
        end
        at = gap(text, at + 1)
    end
end

function value_at(text, at, level)
    at = gap(text, at)
    local sign = text:sub(at, at)
    if level > DEEPEST then
        error("deep", 0)
    elseif sign == '"' then
        return text_at(text, at)
    elseif sign == "{" then
        local found = {}
        at = many_at(text, at, "}", level, function(from, deep)
            local name, value
            name, from = text_at(text, from)
            from = gap(text, from)
            if text:sub(from, from) ~= ":" then
                error("colon", 0)
            end
            value, from = value_at(text, from + 1, deep)
            found[name] = value
            return from
        end)
        local axes = found.vec
        local alone = next(found) == "vec" and next(found, "vec") == nil
        if alone and getmetatable(axes) == array and type(axes[1]) == "number" then
            return base.vec(table.unpack(axes)), at
        end
        return found, at
    elseif sign == "[" then
        local found = setmetatable({}, array)
        at = many_at(text, at, "]", level, function(from, deep)
            found[#found + 1], from = value_at(text, from, deep)
            return from
        end)
        return found, at
    end
    for word, value in pairs({ ["true"] = true, ["false"] = false }) do
        if text:sub(at, at + #word - 1) == word then
            return value, at + #word
        end
    end
    if text:sub(at, at + 3) == "null" then
        return nil, at + 4
    end
    local number, stop = text:match("^(-?%d+%.?%d*[eE]?[-+]?%d*)()", at)
    return tonumber(number) or error("value", 0), stop
end

local function unpacked(text)
    local known = read[text]
    if known ~= nil then
        return known
    end
    local good, found, stop = pcall(value_at, text, 1, 0)
    known = good and gap(text, stop) > #text and found or false
    if count >= MOST then
        read, count = {}, 0
    end
    read[text], count = known, count + 1
    return known
end

local function copied(value)
    if type(value) ~= "table" then
        return value
    end
    local copy = {}
    for key, own in pairs(value) do
        copy[key] = copied(own)
    end
    return setmetatable(copy, getmetatable(value))
end

local function bare(value)
    if is_record(value) then
        return copied(rawget(value, "=data"))
    elseif type(value) == "table" and base.kit.is_thing(value) then
        return tostring(value)
    elseif type(value) == "table" and not getmetatable(value) then
        local copy = {}
        if #value > 0 or next(value) == nil then
            for place, own in ipairs(value) do
                own = kit.opened(own)
                if type(own) == "table" and not getmetatable(own) then
                    error("a list in a record holds no other list, put a record around it", 3)
                end
                copy[place] = bare(own)
            end
            return setmetatable(copy, array)
        end
        for key, own in pairs(value) do
            copy[key] = bare(kit.opened(own))
        end
        return copy
    end
    return value
end

local function made(data, at, key, text)
    if getmetatable(data) == vector then
        return copied(data)
    end
    return setmetatable({ ["=data"] = data, ["=at"] = at, ["=key"] = key, ["=text"] = text }, record)
end

function kit.changed(list)
    local home = homes[list]
    if home then
        home[1][home[2]] = list
    end
    return list
end

local function told(own)
    local at, key = rawget(own, "=at"), rawget(own, "=key")
    if is_record(at) then
        at[key] = own
        return
    end
    local old = rawget(own, "=text")
    local text = packed(rawget(own, "=data"), 0)
    rawset(own, "=text", text)
    if at and at[key] == old then
        at[key] = text
        kit.changed(at)
    end
end

local function listed(data, own, key)
    local list = {}
    for place, item in ipairs(data) do
        list[place] = type(item) == "table" and packed(item, 0) or kit.held(item)
    end
    homes[list] = own and { own, key }
    return list
end

record.__index = function(own, key)
    local found = rawget(own, "=data")[key]
    if getmetatable(found) == array then
        return listed(found, own, key)
    elseif getmetatable(found) == vector then
        return copied(found)
    elseif type(found) == "table" then
        return made(found, own, key, packed(found, 0))
    end
    return found
end

record.__newindex = function(own, key, value)
    local data = copied(rawget(own, "=data"))
    data[key] = bare(value)
    rawset(own, "=data", data)
    told(own)
end

record.__eq = function(one, two)
    return rawget(one, "=text") == rawget(two, "=text")
end

record.__tostring = function(own)
    local names, words = {}, {}
    for name in pairs(rawget(own, "=data")) do
        names[#names + 1] = name
    end
    table.sort(names)
    for place, name in ipairs(names) do
        words[place] = name .. ": " .. kit.text(own[name])
    end
    return table.concat(words, ", ")
end

function kit.record(fields)
    local data = {}
    for key, value in pairs(fields) do
        data[key] = bare(value)
    end
    return made(data, nil, nil, packed(data, 0))
end

function kit.packed(value)
    return is_record(value) and rawget(value, "=text") or nil
end

function kit.unpacked(text, at, key)
    local data = text:byte() == 123 and unpacked(text)
    return data and made(data, at, key, text) or text
end

function kit.own(at, key)
    return kit.unpacked(at[key], at, key)
end

local shown = { string = "a text", number = "a number", boolean = "true or false", table = "a list or a record" }

function kit.extend(part)
    tools.ask("extend", part)
end

function kit.given(own, ...)
    local data = methods.scene_data(own)
    for _, name in ipairs({ ... }) do
        local value, old = data[name], own[name]
        if type(value) == "string" and type(old) == "number" then
            value = tonumber(value) or value
        elseif type(value) == "number" and type(old) == "string" then
            value = kit.held(value)
        end
        value = kit.packed(value) or value
        if value ~= nil and type(value) ~= type(old) then
            local text = "given %s should be %s, but the scene before sent %s"
            error(text:format(name, shown[type(old)], shown[type(value)]), 0)
        elseif value ~= nil then
            own[name] = value
        end
    end
end

function base.record(fields)
    return kit.record(fields)
end

function base.__record(text)
    return kit.unpacked(text)
end

function base.blocks.to_json(value)
    return packed(bare(kit.opened(value)), 0)
end

function base.blocks.from_json(text)
    local good, found, stop = pcall(value_at, text, 1, 0)
    if not good or gap(text, stop) <= #text then
        return nil
    elseif getmetatable(found) == array then
        return listed(found)
    end
    return type(found) == "table" and made(found, nil, nil, packed(found, 0)) or found
end
