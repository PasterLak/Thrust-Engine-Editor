local Turn = part {
    speed = 70,
}

function Turn:update(delta)
    self.direction = self.direction + self.speed * delta
end
