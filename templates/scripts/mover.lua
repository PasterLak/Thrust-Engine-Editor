local @KIND@ = part {
    speed = 5,
}

function @KIND@:update(delta)
    local way = self:steer() * self.speed
    self:set_velocity(way.x, self:velocity().y, way.z)
end
