local Grab = part {
    reach = 0.25,
    fastest = 12,
    held = 0,
    apart = vec(0, 0, 0),
    last = vec(0, 0, 0),
    closed = false,
}

function Grab:update(delta)
    local closed = self:get("Tracked.squeeze") > 0.5 or self:get("Tracked.trigger") > 0.5
    local fresh = closed and not self.closed
    local speed = (self:position() - self.last) / math.max(delta, 0.001)
    self.closed, self.last = closed, self:position()

    if fresh then
        self.held = self:nearest_body(self.reach, "Player")
        if self.held ~= 0 then
            self.apart = self:into_own(self:body_position(self.held))
            self:set("Tracked.shake", 0.6)
        end
    end
    if self.held == 0 then
        return
    end
    if not closed then
        self:throw_body(self.held, speed:unit() * math.min(speed:length(), self.fastest))
        self.held = 0
    elseif not self:pull_body(self.held, self:from_own(self.apart), 30) then
        self.held = 0
    end
end
