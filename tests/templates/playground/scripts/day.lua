local Day = part {
    minutes = 10,
}

function Day:update(delta)
    local step = delta * 24 / (math.max(self.minutes, 0.1) * 60)
    self:set("Weather.hour", (self:get("Weather.hour") + step) % 24)
end
