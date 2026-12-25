local Spark = part {
    lift = 0.2,
    home = 0,
}

shared { sparks = 0, needed = 6, lives = 3 }

function Spark:start()
    self.home = self.y
end

function Spark:update(delta)
    self.y = self.home + 0.8 + math.sin(self.time * 2 + self.x) * self.lift
    self:turn(90 * delta)
    if self:distance_to("Player") < 1.5 then
        shared.sparks = shared.sparks + 1
        self:play_sound("sounds/hop.wav")
        self:send("spark")
        self:remove()
    end
end
