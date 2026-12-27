local Runner = part {
    speed = 6,
    jump = 9,
}

function Runner:update()
    self:run_and_jump(self.speed, self.jump)
end
