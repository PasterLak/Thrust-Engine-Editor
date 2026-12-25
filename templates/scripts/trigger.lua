local @KIND@ = part {
    count = 0,
}

function @KIND@:touch(other, speed)
    self.count = self.count + 1
end
