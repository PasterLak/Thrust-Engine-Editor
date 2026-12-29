local ByLua = part { speed = 0, robot = 0, robots = 0, mixed = 0, news = "", digs = 0, word = "", told = false, place = 0, chosen = "" }

function ByLua:start()
    self.speed = self:get("Legs.speed")
    self:set("Legs.speed", 8)
    self.robot = nearest("Robot").x
    self.robots = #all("Robot")
    self.mixed = common("Tools").mix(self, 1, 2) + common("Helper").twice(self, 4)
end

ByLua:when("start", function(self)
    self:glide(0.5, 3, 4)
end)

ByLua:when("start", function(self)
    self:turn_slowly(90, "y", 0.5)
end)

ByLua:when("start", function(self)
    while not self:tell("Hello", nil, 0.1) do wait() end
    self.told = true
    self:send("done")
    while self.place == 0 do
        self.place = self:ask({ "Ada", "Bruno" }) or 0
        wait()
    end
    self.chosen = ({ "Ada", "Bruno" })[self.place]
end)

function ByLua:message(name)
    self.news = self.news .. name .. " "
end

function ByLua:dig(delta, how, often)
    self.word = how .. often
    self.digs = self.digs + 1
    if self.digs == 3 then return true end
end

function ByLua:rest()
    return false
end
