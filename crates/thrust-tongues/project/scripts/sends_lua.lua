local SendsLua = part {}

function SendsLua:start()
    self:send("hit", { power = 5, words = 'a "б"' })
    self:send("hit", { power = 2.5, words = 'a "б"' }, "One")
end

return SendsLua
