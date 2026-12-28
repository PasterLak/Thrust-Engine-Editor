local @KIND@ = part {
    speed = 6,
    jump_speed = 7,
}

function @KIND@:update(delta)
    local way, now = self:steer().x * self.speed, self:velocity()
    local share = 1 - math.exp(-(self:grounded() and 16 or 6) * delta)
    now.x = now.x + (way - now.x) * share
    if self:grounded() and (self:pressed("space") or self:pressed("up")) then
        now.y = self.jump_speed
    end
    self:set_velocity(now.x, now.y)
    if way ~= 0 then
        self:mirror(way < 0)
    end
end
