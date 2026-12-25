local Knock = part {
    quiet = 1,
}

function Knock:touch(other, speed)
    if speed > self.quiet then
        self:set_volume(math.min(speed / 8, 1) * 100)
        self:play_sound()
    end
end
