local Gate = part {
    height = 3.2,
    pace = 2.5,
    raised = 0,
    left = 0,
    open = false,
}

function Gate:update(delta)
    local open = self.left > 0
    if open and not self.open then
        self:play_sound()
    end
    self.open = open
    self.left = math.max(self.left - delta, 0)
    local most = self.pace * delta
    local goal = open and self.height or 0
    local step = math.max(-most, math.min(goal - self.raised, most))
    self.raised = self.raised + step
    self:move(0, step, 0)
end
