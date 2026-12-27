local Lift = part {
    height = 3,
    seconds = 4,
    passed = 0,
}

function Lift:update(delta)
    local function wave(time)
        return (1 - math.cos(time / self.seconds * 2 * math.pi)) / 2
    end
    local step = wave(self.passed + delta) - wave(self.passed)
    self.passed = self.passed + delta
    self:move(0, self.height * step, 0)
end
