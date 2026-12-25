local @KIND@ = part {
    speed = 1,
}

function @KIND@:update(delta)
    self.y = self.y + self.speed * delta
end
