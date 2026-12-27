local Player = part {
    speed = 5,
    jump = 5.5,
    sense = 0.12,
    eyes = 0.7,
    lowest = -15,
    yaw = 0,
    pitch = 0,
    home = vec(0, 0, 0),
}

function Player:start()
    self.home = self:position()
end

function Player:update(delta)
    if self.y < self.lowest then
        self:put(self.home)
        self:set_velocity(0, 0, 0)
    end
    local look = self:get("Controls.look")
    self.yaw = self.yaw - look.x * self.sense
    self.pitch = math.max(-88, math.min(self.pitch - look.y * self.sense, 88))

    local way = self:steer() * self.speed * (self:holds("shift") and 1.8 or 1)
    local sin, cos = math.sin(math.rad(self.yaw)), math.cos(math.rad(self.yaw))
    local wanted = vec(way.x * cos + way.z * sin, 0, way.z * cos - way.x * sin)
    local share = 1 - math.exp(-(self:grounded() and 14 or 4) * delta)
    local now = self:velocity()
    now.x = now.x + (wanted.x - now.x) * share
    now.z = now.z + (wanted.z - now.z) * share
    if self:grounded() and self:pressed("space") then
        now.y = self.jump
    end
    self:set_velocity(now.x, now.y, now.z)

    self:set("Eyes.Place.position", self:position() + now * delta + vec(0, self.eyes, 0))
    self:set("Eyes.Place.rotation", vec(self.pitch, self.yaw, 0))
end
