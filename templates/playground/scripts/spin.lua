local Spin = part {
    speed = 45,
}

function Spin:update(delta)
    self.direction = self.direction + self.speed * delta
end
