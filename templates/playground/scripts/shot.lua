local Shot = part {
    pace = 32,
    seconds = 12,
    left = 0,
}

function Shot:copied()
    self.left = self.seconds
    self:put("Eyes")
    self:set("Place.rotation", self:get("Eyes.Place.rotation"))
    local way = self:from_own(0, 0, -1) - self:position()
    self:move(way * 0.9)
    self:set("Body.motion", "Free")
    self:set("Body.velocity", way * self.pace)
end

function Shot:update(delta)
    if self.left > 0 then
        self.left = self.left - delta
        if self.left <= 0 then
            self:remove()
        end
    end
end
