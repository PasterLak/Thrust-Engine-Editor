local Beacon = part {
    power = 60,
    lit = false,
    reached = false,
}

shared { sparks = 0, needed = 6 }

function Beacon:update(delta)
    if not self.lit and shared.sparks >= shared.needed then
        self.lit = true
        self:send("lit")
    end
    local wanted = self.lit and self.power * (1 + 0.15 * math.sin(self.time * 5)) or 0
    local power = self:get("Lamp.power")
    self:set("Lamp.power", power + (wanted - power) * math.min(1, delta * 2))
    if self.lit and not self.reached then
        local way = self:get("Player.Place.position") - self:position()
        way.y = 0
        if way:length() <= 5 then
            self.reached = true
            self:send("home")
        end
    end
end
