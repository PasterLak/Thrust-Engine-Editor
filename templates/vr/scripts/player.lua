local Player = part {
    speed = 2.5,
    step = 30,
    eyes = 1.65,
    yaw = 0,
    pitch = 0,
    turned = false,
}

function Player:update(delta)
    local facing
    if self:get("Head.Tracked.seen") then
        local stick = 0
        if self:get("Right hand.Tracked.seen") then
            stick = self:get("Right hand.Tracked.stick").x
        end
        local pushed = math.abs(stick) > 0.7
        if pushed and not self.turned then
            self.yaw = self.yaw - (stick > 0 and self.step or -self.step)
        end
        self.turned = pushed
        self.pitch = 0
        facing = math.rad(self:get("Head.Place.rotation").y)
    else
        local look = self:get("Controls.look")
        self.yaw = self.yaw - look.x * 0.12
        self.pitch = math.max(-88, math.min(self.pitch - look.y * 0.12, 88))
        facing = math.rad(self.yaw)
    end

    local way = self:steer() * self.speed
    local sin, cos = math.sin(facing), math.cos(facing)
    local now = vec(way.x * cos + way.z * sin, self:velocity().y, way.z * cos - way.x * sin)
    self:set_velocity(now.x, now.y, now.z)

    local feet = self:position() - vec(0, self:get("Place.scale").y / 2, 0)
    self:set("Eyes.Place.position", feet + now * delta + vec(0, self.eyes, 0))
    self:set("Eyes.Place.rotation", vec(self.pitch, self.yaw, 0))
end
