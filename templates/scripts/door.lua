local @KIND@ = part {
    height = 3,
    seconds = 4,
    time = 0,
}

function @KIND@:update(delta)
    local function wave(time)
        return (1 - math.cos(time / self.seconds * math.pi * 2)) / 2 * self.height
    end
    self.y = self.y + wave(self.time + delta) - wave(self.time)
    self.time = self.time + delta
end
