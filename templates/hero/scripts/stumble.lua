local Stumble = part {
    over = "Bar",
    force = 4.5,
    up = 2,
    seconds = 1.6,
}

function Stumble:touch(other)
    if other == self.over and self:get("Player.dazed") == 0 then
        local way = self:position() - self:get(other .. ".Place.position")
        way.y = 0
        way = way:unit() * self.force
        self:push(way.x, self.up, way.z)
        self:set("Player.dazed", self.seconds)
        self:act_once("Tumble")
    end
end
