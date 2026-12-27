local Player = part {
    slow = 1.5,
    fast = 4.2,
    jump = 4.6,
    sense = 0.12,
}

function Player:update()
    self:set("Person.walk", self.slow)
    self:set("Person.run", self.fast)
    self:set("Person.jump", self.jump)

    self:set("Person.way", self:steer())
    self:set("Person.hurry", self:holds("shift"))
    self:set("Person.leap", self:pressed("space"))
    self:set("Person.view", self:get("Controls.look") * -self.sense)
end
