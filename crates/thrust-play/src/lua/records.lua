local tools = ...
local base, kit, record = tools.base, tools.base.kit, {}
local read, count = {}, 0
local MOST, DEEPEST = 1000, 20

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
    elseif kind ~= "table" or getmetatable(value) then
        error("a record holds numbers, texts, true, false and records", 0)
    end
    local words = {}
    if #value > 0 then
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
        return found, at
    elseif sign == "[" then
        local found = {}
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
    return copy
end

local function bare(value)
    if is_record(value) then
        return copied(rawget(value, "data"))
    elseif type(value) == "table" and base.kit.is_thing(value) then
        return tostring(value)
    elseif type(value) == "table" and not getmetatable(value) then
        if #value > 0 or next(value) == nil then
            error("a record holds numbers, texts, true, false and records, a list stays outside", 3)
        end
        local copy = {}
        for key, own in pairs(value) do
            copy[key] = bare(kit.opened(own))
        end
        return copy
    end
    return value
end

local function made(data, at, key, text)
    return setmetatable({ data = data, at = at, key = key, text = text }, record)
end

local function told(own)
    local at, key = rawget(own, "at"), rawget(own, "key")
    if is_record(at) then
        at[key] = own
        return
    end
    local old = rawget(own, "text")
    local text = packed(rawget(own, "data"), 0)
    rawset(own, "text", text)
    if at and at[key] == old then
        at[key] = text
    end
end

record.__index = function(own, key)
    local found = rawget(own, "data")[key]
    if type(found) == "table" and (next(found) == nil or #found == 0) then
        return made(found, own, key, packed(found, 0))
    elseif type(found) == "table" then
        return setmetatable(copied(found), nil)
    end
    return found
end

record.__newindex = function(own, key, value)
    local data = copied(rawget(own, "data"))
    data[key] = bare(value)
    rawset(own, "data", data)
    told(own)
end

record.__eq = function(one, two)
    return rawget(one, "text") == rawget(two, "text")
end

record.__tostring = function(own)
    local names, words = {}, {}
    for name in pairs(rawget(own, "data")) do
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
    return is_record(value) and rawget(value, "text") or nil
end

function kit.unpacked(text, at, key)
    local data = text:byte() == 123 and unpacked(text)
    return data and made(data, at, key, text) or text
end

function kit.own(at, key)
    return kit.unpacked(at[key], at, key)
end

function base.record(fields)
    return kit.record(fields)
end

function base.__record(text)
    return kit.unpacked(text)
end
