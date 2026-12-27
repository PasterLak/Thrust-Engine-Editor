local Runner = part {
    speed = 6,
    jump = 9,
}

function Runner:update()
    local way = self:steer().x
    self:set_velocity(way * self.speed, self:velocity().y)
    if way ~= 0 then
        self:mirror(way < 0)
    end
    if self:grounded() and (self:pressed("space") or self:pressed("up")) then
        self:jump_up(self.jump)
    end
end
