local Hands = part {
    reach = 4,
    far = 2.2,
    force = 14,
    held = 0,
}

function Hands:update()
    local used, fired = self:pressed("E"), self:pressed("mouse")
    if self.held ~= 0 then
        local there = self:pull_body(self.held, self:from_own(0, 0, -self.far), 12)
        if fired then
            local way = self:from_own(0, 0, -1) - self:position()
            self:throw_body(self.held, way * self.force)
        end
        if used or fired or not there then
            self.held = 0
        end
    elseif used then
        self.held = self:body_ahead(self.reach, "Player")
    elseif fired then
        self:copy("Shot")
    end
end
