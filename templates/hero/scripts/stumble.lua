local Stumble = part {
    over = "Bar",
    force = 4.5,
    up = 2,
}

function Stumble:touch(other)
    if other == self.over and not self:get("Person.fallen") then
        local way = self:position() - self:get(other .. ".Place.position")
        way.y = 0
        way = way:unit() * self.force
        self:fall_over(way.x, self.up, way.z)
    end
end
