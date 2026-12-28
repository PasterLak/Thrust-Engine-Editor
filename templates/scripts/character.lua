local @KIND@ = part {
    walk_speed = 1.8,
    run_speed = 4.5,
    jump_speed = 4.6,
    sense = 0.12,
    camera = "@CAMERA@",
    yaw = 0,
    pitch = -12,
}

function @KIND@:look()
    local look = self:get("Controls.look")
    self.yaw = self.yaw - look.x * self.sense
    self.pitch = math.max(-80, math.min(self.pitch - look.y * self.sense, 70))
    self:set(self.camera .. ".Place.rotation", vec(self.pitch, self.yaw, 0))
end

function @KIND@:wish()
    local way = self:steer()
    local sin, cos = math.sin(math.rad(self.yaw)), math.cos(math.rad(self.yaw))
    local speed = self:holds("shift") and self.run_speed or self.walk_speed
    return vec(way.x * cos + way.z * sin, 0, way.z * cos - way.x * sin) * speed
end

function @KIND@:turn_to(way, delta)
    if way:length() < 0.1 then
        return
    end
    local turn = self:get("Place.rotation")
    local off = (math.deg(math.atan(way.x, way.z)) - turn.y + 180) % 360 - 180
    turn.y = turn.y + off * (1 - math.exp(-12 * delta))
    self:set("Place.rotation", turn)
end

function @KIND@:update(delta)
    self:look()
    local way, now = self:wish(), self:velocity()
    local share = 1 - math.exp(-(self:grounded() and 12 or 3) * delta)
    now = now + vec(way.x - now.x, 0, way.z - now.z) * share
    if self:grounded() and self:pressed("space") then
        now.y = self.jump_speed
    end
    self:set_velocity(now.x, now.y, now.z)
    self:turn_to(way, delta)
end
