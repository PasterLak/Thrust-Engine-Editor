local Runner = part {
    speed = 5,
    jump = 6,
}

function Runner:update(delta)
    local hurry = self:holds("shift") and 2 or 1
    local way = self:steer() * self.speed * hurry
    self:set_velocity(way.x, self:velocity().y, way.z)
    if self:grounded() and self:pressed("space") then
        self:jump_up(self.jump)
        self:play_sound()
    end
end
